//! Talks to a deployed llama.cpp server.

use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, StatusCode};
use serde::Serialize;
use serde_json::Value;
use tauri::ipc::Channel;

#[derive(Serialize, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// One server-sent event of the OpenAI-style stream.
    Chunk { data: Value },
    /// The server is asleep or loading; ask again when it is ready.
    NotReady,
    Failed { message: String },
    Done,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Ready,
    Starting,
    Unauthorized,
    NotFound,
}

/// A Modal proxy token, `wk-….ws-…`.
fn authorize(request: RequestBuilder, token: Option<&str>) -> RequestBuilder {
    match token {
        Some(token) => request.bearer_auth(token),
        None => request,
    }
}

fn starting(status: StatusCode) -> bool {
    matches!(status, StatusCode::SERVICE_UNAVAILABLE | StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT)
}

/// Asks the server for its health. On Modal this starts a sleeping server, which costs money: only call it
/// when the user wants the server running.
pub async fn health(client: &Client, url: &str, token: Option<&str>) -> Result<Health, String> {
    let request = authorize(client.get(format!("{url}/health")), token).timeout(Duration::from_secs(30));
    match request.send().await {
        Ok(r) if r.status().is_success() => Ok(Health::Ready),
        Ok(r) if starting(r.status()) => Ok(Health::Starting),
        Ok(r) if matches!(r.status(), StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => Ok(Health::Unauthorized),
        Ok(r) if r.status() == StatusCode::NOT_FOUND => Ok(Health::NotFound),
        Ok(r) => Err(format!("The server answered {}.", r.status())),
        Err(e) if e.is_timeout() => Ok(Health::Starting),
        Err(_) => Err("Can't reach the server. Check the URL and your connection.".into()),
    }
}

/// What a llama.cpp server says about its model. None for other servers.
pub async fn props(client: &Client, url: &str, token: Option<&str>) -> Option<Value> {
    let mut request = client.get(format!("{url}/props")).timeout(Duration::from_secs(5));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    request.send().await.ok()?.json().await.ok()
}

pub async fn stream(client: &Client, url: &str, token: Option<&str>, body: &Value, events: &Channel<Event>) {
    let last = match run(client, url, token, body, events).await {
        Ok(event) => event,
        Err(message) => Event::Failed { message },
    };
    let _ = events.send(last);
}

async fn run(client: &Client, url: &str, token: Option<&str>, body: &Value, events: &Channel<Event>) -> Result<Event, String> {
    let request = authorize(client.post(format!("{url}/v1/chat/completions")), token).json(body);
    let response = request.send().await.map_err(|_| "Can't reach the server. Check your connection.")?;
    let status = response.status();
    if starting(status) {
        return Ok(Event::NotReady);
    }
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        let message = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["error"]["message"].as_str().map(String::from));
        return Err(match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => "The server refused the proxy token. Check it in Settings.".into(),
            _ => message.unwrap_or_else(|| format!("The server answered {status}.")),
        });
    }
    let mut parser = Sse::default();
    let mut bytes = response.bytes_stream();
    while let Some(chunk) = bytes.next().await {
        for data in parser.push(&chunk.map_err(|_| "The connection dropped before the answer was complete.")?) {
            if data == "[DONE]" {
                return Ok(Event::Done);
            }
            let data: Value = serde_json::from_str(&data).map_err(|_| "The server sent something that isn't JSON.")?;
            if let Some(message) = data["error"]["message"].as_str() {
                return Err(message.into());
            }
            if events.send(Event::Chunk { data }).is_err() {
                return Ok(Event::Done);
            }
        }
    }
    Ok(Event::Done)
}

/// Splits a byte stream into the data of server-sent events.
#[derive(Default)]
struct Sse {
    buffer: Vec<u8>,
}

impl Sse {
    fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buffer.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(end) = self.buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buffer.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            // Lines without "data:" are comments, such as keep-alive pings.
            if let Some(data) = line.trim_end().strip_prefix("data:") {
                out.push(data.trim_start().to_string());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_split_anywhere() {
        let text = ": ping\n\ndata: {\"a\":\"é\"}\r\n\r\ndata: [DONE]\n\n".as_bytes();
        for cut in 0..text.len() {
            let mut parser = Sse::default();
            let mut events = parser.push(&text[..cut]);
            events.extend(parser.push(&text[cut..]));
            assert_eq!(events, ["{\"a\":\"é\"}", "[DONE]"]);
        }
    }
}
