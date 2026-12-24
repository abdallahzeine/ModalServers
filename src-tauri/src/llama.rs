//! llama.cpp's official CUDA images, https://github.com/ggml-org/llama.cpp/pkgs/container/llama.cpp.
//! Servers always get the newest one.

use reqwest::{Client, RequestBuilder};
use serde_json::Value;

const REPOSITORY: &str = "ggml-org/llama.cpp";
const MANIFESTS: &str = "application/vnd.oci.image.index.v1+json,application/vnd.oci.image.manifest.v1+json";
const RETRIES: u32 = 3;

/// "server-cuda" is always the newest image, "server-cuda-b13681" always the same one.
fn tag(gpu: &str) -> &'static str {
    // The B300 needs CUDA 13.
    if gpu == "B300" { "server-cuda13" } else { "server-cuda" }
}

/// The image of a release. Modal pulls a tag only once, so with the plain tag it would stay on an old llama.cpp.
pub fn image(release: &str, gpu: &str) -> String {
    format!("ghcr.io/{REPOSITORY}:{}-{release}", tag(gpu))
}

/// A release such as b13681.
fn is_release(text: &str) -> bool {
    text.strip_prefix('b').is_some_and(|n| (4..=7).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

async fn json(request: RequestBuilder) -> Result<Value, reqwest::Error> {
    let mut attempt = 0;
    loop {
        let request = request.try_clone().expect("requests without a body can be cloned");
        let answer = async { request.send().await?.error_for_status()?.json().await }.await;
        if answer.is_ok() || attempt == RETRIES {
            return answer;
        }
        attempt += 1;
        tokio::time::sleep(std::time::Duration::from_millis(400 * attempt as u64)).await;
    }
}

/// The newest release with an image for this GPU.
pub async fn newest(client: &Client, gpu: &str) -> Result<String, String> {
    let read = async {
        // The registry wants a token even for public images; anyone gets one.
        let token = json(client.get(format!("https://ghcr.io/token?scope=repository:{REPOSITORY}:pull"))).await?;
        let get = |path: String| {
            let request = client.get(format!("https://ghcr.io/v2/{REPOSITORY}/{path}")).header("Accept", MANIFESTS);
            json(request.bearer_auth(token["token"].as_str().unwrap_or_default()))
        };
        let mut manifest = get(format!("manifests/{}", tag(gpu))).await?;
        let platforms = manifest["manifests"].as_array().cloned().unwrap_or_default();
        if let Some(amd64) = platforms.iter().find(|m| m["platform"]["architecture"] == "amd64") {
            manifest = get(format!("manifests/{}", amd64["digest"].as_str().unwrap_or_default())).await?;
        }
        get(format!("blobs/{}", manifest["config"]["digest"].as_str().unwrap_or_default())).await
    };
    let details = read.await.map_err(|_: reqwest::Error| {
        "Can't look up the newest llama.cpp. Check your connection and try again."
    })?;
    let release = details["config"]["Labels"]["org.opencontainers.image.version"].as_str().unwrap_or_default();
    if is_release(release) { Ok(release.into()) } else { Err("The newest llama.cpp image doesn't say which release it is.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_names() {
        assert_eq!(image("b13681", "T4"), "ghcr.io/ggml-org/llama.cpp:server-cuda-b13681");
        assert_eq!(image("b13681", "B300"), "ghcr.io/ggml-org/llama.cpp:server-cuda13-b13681");
        assert!(is_release("b13681"));
        for bad in ["", "b", "master", "b13681; rm", "b12"] {
            assert!(!is_release(bad), "{bad}");
        }
    }

    /// Needs the internet: cargo test -- --ignored
    #[tokio::test]
    #[ignore]
    async fn newest_images() {
        for gpu in ["T4", "B300"] {
            let release = newest(&Client::new(), gpu).await.unwrap();
            assert!(is_release(&release), "{gpu}: {release}");
        }
    }
}
