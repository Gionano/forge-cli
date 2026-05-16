# ⚡ Forge CLI v3.0 — Codename: Nexus

```
  ███████╗ ██████╗ ██████╗  ██████╗ ███████╗
  ██╔════╝██╔═══██╗██╔══██╗██╔════╝ ██╔════╝
  █████╗  ██║   ██║██████╔╝██║  ███╗█████╗
  ██╔══╝  ██║   ██║██╔══██╗██║   ██║██╔══╝
  ██║     ╚██████╔╝██║  ██║╚██████╔╝███████╗
  ╚═╝      ╚═════╝ ╚═╝  ╚═╝ ╚═════╝ ╚══════╝
```

**Forge** is an intelligent developer infrastructure assistant that combines:

- 🤖 **AI-Driven Scaffolding** — Generate entire project structures from natural-language prompts via a local Ollama instance.
- 🚀 **VPS Deployment** — Build, transfer, and restart services on remote servers over SSH/SCP in a single command.
- 🌐 **Cloudflare Tunnel Automation** — Instantly expose any local port with a public HTTPS URL.
- 🔌 **WASM Plugin Runtime** — Extend Forge with plugins compiled to WebAssembly from Rust, C, C++, or any language targeting WASM.

---

## Requirements

| Dependency | Version | Purpose |
|---|---|---|
| **Rust toolchain** | 1.75+ | Compilation |
| **Ollama** | Latest | Local AI model serving (`forge init`) |
| **cloudflared** | Latest | Tunnel creation (`forge tunnel`) |
| **SSH key or password** | — | VPS deployment (`forge deploy`) |

### Installing Ollama

```bash
# Linux / macOS
curl -fsSL https://ollama.com/install.sh | sh

# Windows — download from https://ollama.com/download
# Then pull a model:
ollama pull qwen2.5:14b
```

### Installing cloudflared

```bash
# macOS
brew install cloudflare/cloudflare/cloudflared

# Linux (Debian/Ubuntu)
curl -L https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64.deb -o cloudflared.deb
sudo dpkg -i cloudflared.deb

# Windows — download from https://developers.cloudflare.com/cloudflare-one/connections/connect-apps/install-and-setup/
```

---

## Installation

```bash
git clone https://github.com/your-org/forge-cli.git
cd forge-cli
cargo build --release

# The binary is at target/release/forge (or forge.exe on Windows)
```

---

## Usage

### `forge init` — AI Project Scaffolding

```bash
# Generate a full Rust REST API project
forge init my-api --ai "a REST API in Rust using Axum with JWT auth and PostgreSQL"

# Use a different model
forge init my-app --ai "a React + Vite SPA" --model codellama:13b

# Custom Ollama endpoint + longer timeout
forge init big-project \
  --ai "a microservice with gRPC and Redis caching" \
  --ollama-url http://192.168.1.50:11434 \
  --timeout 300
```

### `forge deploy` — VPS Deployment

```bash
# Deploy to a remote server with SSH key
forge deploy --target 192.168.1.100 -k ~/.ssh/id_ed25519

# Deploy with password + custom port + expose via tunnel
forge deploy \
  --target my-vps.example.com \
  --username deploy \
  --password "s3cret" \
  --port 3000 \
  --expose tunnel

# Cross-compile for Linux from Windows/macOS
forge deploy \
  --target 10.0.0.5 \
  --build-target x86_64-unknown-linux-gnu \
  -k ~/.ssh/id_rsa
```

### `forge tunnel` — Cloudflare Tunnel

```bash
# Expose local port 8080
forge tunnel --port 8080

# Use a specific cloudflared binary
forge tunnel --port 3000 --cloudflared-path /opt/bin/cloudflared
```

### `forge plugin` — WASM Plugins

```bash
# Run a WASM plugin
forge plugin ./plugins/hello.wasm

# Pass arguments to the plugin
forge plugin ./plugins/processor.wasm -- --input data.json
```

---

## Project Structure

```
forge-cli/
├── Cargo.toml            # Dependencies & build config
├── README.md
└── src/
    ├── main.rs            # Entry point, tracing init, command dispatch
    ├── cli.rs             # Clap v4 command & argument definitions
    ├── error.rs           # ForgeError enum (thiserror)
    ├── ai_gateway.rs      # Ollama API client + file writer
    ├── deploy_agent.rs    # SSH/SCP deployment pipeline
    ├── tunnel_manager.rs  # cloudflared subprocess manager
    └── plugin_engine.rs   # Wasmtime WASM runtime
```

---

## Development

```bash
# Run in dev mode
cargo run -- --help

# Run with verbose logging
cargo run -- -vv init test-project --ai "hello world in Rust"

# Lint
cargo clippy -- -D warnings

# Format
cargo fmt
```

---

## License

MIT
