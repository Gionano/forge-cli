/// error.rs — Forge CLI v3.0 (Nexus) centralized error types.
///
/// Uses `thiserror` for ergonomic `Display` + `Error` trait derivation.
/// All modules return `anyhow::Result<T>` and use these variants as the
/// concrete error source via `anyhow::Context` or `?` propagation.
use thiserror::Error;

/// The master error enum for Forge CLI.
#[derive(Debug, Error)]
pub enum ForgeError {
    // ─── I/O ──────────────────────────────────────────────────────────────────
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    // ─── HTTP / Ollama ────────────────────────────────────────────────────────
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Ollama returned an unexpected response format: {detail}")]
    AiResponseFormat { detail: String },

    #[error("Failed to parse AI-generated file tree JSON: {detail}")]
    AiParse { detail: String },

    #[error("AI generation timed out after {seconds}s — try increasing --timeout")]
    AiTimeout { seconds: u64 },

    // ─── SSH / SCP ────────────────────────────────────────────────────────────
    #[error("SSH connection to {host}:{port} failed: {detail}")]
    SshConnect {
        host: String,
        port: u16,
        detail: String,
    },

    #[error("SSH authentication failed for user '{user}': {detail}")]
    SshAuth { user: String, detail: String },

    #[error("Remote command execution failed (exit {code}): {stderr}")]
    RemoteCommand { code: i32, stderr: String },

    #[error("SCP transfer failed: {0}")]
    ScpTransfer(String),

    #[error("ssh2 error: {0}")]
    Ssh2(#[from] ssh2::Error),

    // ─── Build ────────────────────────────────────────────────────────────────
    #[error("Local build failed (exit {code}). Check cargo output above.")]
    BuildFailed { code: i32 },

    #[error("Could not locate compiled binary at: {path}")]
    BinaryNotFound { path: String },

    // ─── Cloudflared / Tunnel ─────────────────────────────────────────────────
    #[error("`cloudflared` binary not found. Install it from https://developers.cloudflare.com/cloudflare-one/connections/connect-apps/install-and-setup/")]
    CloudflaredNotFound,

    #[error("Timed out waiting for Cloudflare Tunnel URL (30s). Check cloudflared logs.")]
    TunnelUrlTimeout,

    #[error("Cloudflare Tunnel process exited unexpectedly: {detail}")]
    TunnelProcessDied { detail: String },

    // ─── WASM / Plugin ────────────────────────────────────────────────────────
    #[error("Failed to load WASM plugin from '{path}': {detail}")]
    WasmLoad { path: String, detail: String },

    #[error("WASM plugin does not export a `run` function")]
    WasmMissingRunExport,

    #[error("WASM plugin `run` returned non-zero exit code: {code}")]
    WasmPluginFailed { code: i32 },

    #[error("Wasmtime error: {0}")]
    Wasmtime(#[from] wasmtime::Error),

    // ─── Config / General ─────────────────────────────────────────────────────
    #[error("Project directory '{path}' already exists. Use --force to overwrite.")]
    ProjectExists { path: String },

    #[error("Configuration error: {detail}")]
    Config { detail: String },

    #[error("Feature not yet supported: {feature}")]
    Unsupported { feature: String },
}
