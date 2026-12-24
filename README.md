# MServer

A Windows desktop app that runs GGUF models from Hugging Face with [llama.cpp](https://github.com/ggml-org/llama.cpp) on [Modal](https://modal.com)'s cloud GPUs. Pick a model, see which GPU it fits on, deploy it, then chat with it or use it in a coding agent.

![Run open models on cloud GPUs: the MServer window with every GPU, its memory use and estimated speed](docs/store/1-run-models.png)

## What it does

- **Find a model.** Search Hugging Face and see every quantization with its size, and whether it fits on the GPU you chose.
- **Choose the hardware.** Compare 11 GPU types, from the T4 to the B300, by memory use and estimated tokens per second.
- **Tune llama.cpp.** Context size, cache types, prompt cache, parallel requests, sampling defaults, thinking, vision and any extra argument.
- **Speed it up with drafts.** MTP, EAGLE-3, DFlash, draft models and n-gram guessing. MServer finds the draft files that come with a model.
- **Deploy.** Each deploy uses the newest official llama.cpp image. Servers sleep when idle and wake at the next request.
- **Test it.** The playground shows the speed, the time to the first token, and how much was cached or drafted.
- **Use it in coding agents.** Install Claude Code, Codex, OpenCode or Pi and open them with your model. Your own settings for these programs stay as they are.
- **Connect anything else.** Servers offer OpenAI- and Anthropic-compatible APIs. There are guides for Cline, Continue, Zed, VS Code, Open WebUI and others.

| | |
|---|---|
| ![See which files fit your GPU](docs/store/2-files-that-fit.png) | ![Compare 11 GPUs before you deploy](docs/store/3-compare-gpus.png) |
| ![Stretch the context, watch the memory](docs/store/4-context.png) | ![Turn on MTP with one click](docs/store/5-mtp.png) |
| ![Test it and see the real speed](docs/store/6-playground.png) | ![Put your model inside a coding agent](docs/store/7-agents.png) |

## Install

You need Windows 11 and a [Modal](https://modal.com) account. Windows 10 should work too, but hasn't been tested.

1. Install [Python](https://www.python.org/downloads/) 3.10 to 3.15. If its installer offers **Add python.exe to PATH**, select it.
2. Open a terminal and install Modal's command line tool, which MServer uses:

   ```powershell
   python -m pip install modal
   ```

3. Download the installer, `MServer_1.0.0_x64-setup.exe`, from the [latest release](https://github.com/abdallahzeine/ModalServers/releases/latest) and run it. It doesn't need administrator rights.

The release also has `MServer_1.0.0_x64-portable.exe`, which runs without installing.

The files aren't signed, so Windows may say that it protected your PC. To continue, select **More info**, then **Run anyway**.

## Deploy your first model

1. In **Settings**, sign in to Modal and select **Create one for me** under **Modal proxy token**. MServer needs this token to reach your servers. Gated models also need a Hugging Face token.
2. In **Models**, search for a model and select **Use** next to a quantization.
3. In **Configure**, choose a GPU and select **Deploy to Modal**.
4. In **Playground**, send a message. The first one takes several minutes, because the server has to start and download the model.

## What it costs

![Servers sleep when idle and wake on request](docs/store/8-servers.png)

MServer adds no costs of its own, but Modal bills you for its GPUs:

- You pay while a server is running, including the idle time before it sleeps (5 minutes unless you change it).
- A sleeping server uses no GPU.
- With **Always-on containers** above 0, a server never sleeps and you pay around the clock.
- **Delete** removes a server but keeps the downloaded models in the Modal volume `mserver-models`. To delete the models too, run `modal volume delete mserver-models`.

## Your tokens

- Tokens are saved in Windows Credential Manager, not in a file.
- The proxy token is only sent to Modal addresses over HTTPS.
- Servers need the token for every request unless you turn on **Public server**. Anyone with the address can use a public server at your expense.
- Coding agents get the token when you open them, so they can reach your server. They can read and change files in the folder you choose.

## Development

The app is built with [Tauri 2](https://v2.tauri.app), Rust, [Svelte 5](https://svelte.dev) and [daisyUI 5](https://daisyui.com).

| Path | What it holds |
|---|---|
| `src/` | The interface |
| `src/lib/api.js` | Every call from the interface to Rust |
| `src-tauri/src/lib.rs` | The Rust side of those calls |
| `src-tauri/src/config.rs` | Server settings, memory and speed estimates |
| `src-tauri/src/harness/` | One file per coding agent |
| `src-tauri/templates/modal_server.py` | The Modal script each deploy fills in |

To run MServer from its source code, you need [Node.js](https://nodejs.org) 24 or newer, [Rust](https://rustup.rs), the [Microsoft C++ Build Tools](https://v2.tauri.app/start/prerequisites/#windows), and Python with `modal` as above. Then run this in the repository's folder. The first start takes a few minutes.

```powershell
npm install
npm run app
```

Build the installer with `npm run tauri build`. It ends up in `src-tauri/target/release/bundle/nsis`.

Run the tests with:

```powershell
cd src-tauri
cargo test --lib
```
