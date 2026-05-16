/// cli.rs — Forge CLI v3.0 (Nexus) command definitions
/// Uses clap v4 with `derive` feature for a clean, type-safe interface.
use clap::{Parser, Subcommand, ValueEnum};

/// Forge CLI v3.0 — Codename: Nexus
/// An intelligent infrastructure assistant for AI-driven scaffolding,
/// homelab/VPS deployment, and automated secure tunneling.
#[derive(Parser, Debug)]
#[command(
    name = "forge",
    version = "3.0.0",
    author = "Forge CLI Team",
    about = "⚡ Forge CLI v3.0 (Nexus) — Developer-first AI scaffolding & deployment toolkit",
    long_about = r#"
  ███████╗ ██████╗ ██████╗  ██████╗ ███████╗
  ██╔════╝██╔═══██╗██╔══██╗██╔════╝ ██╔════╝
  █████╗  ██║   ██║██████╔╝██║  ███╗█████╗  
  ██╔══╝  ██║   ██║██╔══██╗██║   ██║██╔══╝  
  ██║     ╚██████╔╝██║  ██║╚██████╔╝███████╗
  ╚═╝      ╚═════╝ ╚═╝  ╚═╝ ╚═════╝ ╚══════╝
                     CLI v3.0 — Codename: Nexus

Forge is an intelligent infrastructure assistant that uses local AI (Ollama)
to generate project scaffolding, deploy to homelabs/VPS via SSH/SCP, and expose
services through automated Cloudflare Tunnels.
"#,
    propagate_version = true,
    subcommand_required = true,
    arg_required_else_help = true,
)]
pub struct Cli {
    /// Increase verbosity (use -v or -vv for more detail)
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,

    /// Suppress all non-error output
    #[arg(short, long, global = true)]
    pub quiet: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Initialize a new AI-generated project scaffold
    ///
    /// Uses a local Ollama instance to generate a complete project structure
    /// based on a natural language prompt.
    ///
    /// Example:
    ///   forge init my-api --ai "a REST API in Rust using Axum with JWT auth and PostgreSQL"
    Init(InitArgs),

    /// Deploy a project to a homelab server or VPS via SSH/SCP
    ///
    /// Compiles the project for the target architecture, transfers the binary
    /// via SCP, and optionally exposes it via a Cloudflare Tunnel.
    ///
    /// Example:
    ///   forge deploy --target 192.168.1.100 --expose tunnel
    Deploy(DeployArgs),

    /// Load and execute a WebAssembly plugin
    ///
    /// Runs a compiled .wasm module through the embedded Wasmtime runtime.
    /// Plugins can be authored in any language that compiles to WASM.
    ///
    /// Example:
    ///   forge plugin ./plugins/my_plugin.wasm
    Plugin(PluginArgs),

    /// Start a Cloudflare Tunnel for a local port
    ///
    /// Wraps the `cloudflared` binary to create an instant public URL
    /// for a locally running service.
    ///
    /// Example:
    ///   forge tunnel --port 8080
    Tunnel(TunnelArgs),
}

// ─── Init Command ─────────────────────────────────────────────────────────────

#[derive(Parser, Debug)]
pub struct InitArgs {
    /// Name of the project to create (used as the root directory name)
    #[arg(value_name = "PROJECT_NAME")]
    pub project_name: String,

    /// Natural language prompt describing the project to generate
    ///
    /// The AI will interpret this prompt and produce a complete file tree
    /// with production-ready boilerplate code.
    #[arg(long, short = 'a', value_name = "PROMPT", required = true)]
    pub ai: String,

    /// Ollama model to use for generation
    #[arg(long, default_value = "qwen2.5:14b", value_name = "MODEL")]
    pub model: String,

    /// Base URL for the Ollama API endpoint
    #[arg(long, default_value = "http://localhost:11434", value_name = "URL")]
    pub ollama_url: String,

    /// Timeout in seconds for the AI generation request
    #[arg(long, default_value = "120", value_name = "SECONDS")]
    pub timeout: u64,

    /// Output directory (defaults to current directory)
    #[arg(long, short = 'o', default_value = ".", value_name = "DIR")]
    pub output_dir: String,

    /// Overwrite existing files without prompting
    #[arg(long)]
    pub force: bool,
}

// ─── Deploy Command ────────────────────────────────────────────────────────────

#[derive(Parser, Debug)]
pub struct DeployArgs {
    /// Target server IP address or hostname
    #[arg(long, short = 't', value_name = "IP_OR_HOST", required = true)]
    pub target: String,

    /// SSH port on the target server
    #[arg(long, default_value = "22", value_name = "PORT")]
    pub ssh_port: u16,

    /// SSH username
    #[arg(long, short = 'u', default_value = "ubuntu", value_name = "USERNAME")]
    pub username: String,

    /// Path to the SSH private key file
    #[arg(long, short = 'k', value_name = "KEY_PATH")]
    pub key_path: Option<String>,

    /// SSH password (prefer key-based auth)
    #[arg(long, value_name = "PASSWORD", env = "FORGE_SSH_PASSWORD")]
    pub password: Option<String>,

    /// Remote port to run the service on
    #[arg(long, default_value = "8080", value_name = "PORT")]
    pub port: u16,

    /// Remote deployment directory
    #[arg(long, default_value = "/opt/forge-apps", value_name = "DIR")]
    pub remote_dir: String,

    /// Exposure method for the deployed service
    #[arg(long, value_enum)]
    pub expose: Option<ExposeMethod>,

    /// Path to the project to deploy (defaults to current directory)
    #[arg(long, default_value = ".", value_name = "DIR")]
    pub project_dir: String,

    /// Build target triple (e.g., x86_64-unknown-linux-gnu)
    #[arg(long, value_name = "TRIPLE")]
    pub build_target: Option<String>,
}

#[derive(ValueEnum, Debug, Clone)]
pub enum ExposeMethod {
    /// Expose via Cloudflare Tunnel (requires cloudflared on remote)
    Tunnel,
    /// Expose via direct port forwarding (opens firewall rule)
    Direct,
    /// No exposure — internal only
    None,
}

// ─── Plugin Command ────────────────────────────────────────────────────────────

#[derive(Parser, Debug)]
pub struct PluginArgs {
    /// Path to the .wasm plugin file
    #[arg(value_name = "WASM_PATH")]
    pub path: String,

    /// Arguments to pass to the plugin's `run` export
    #[arg(trailing_var_arg = true, value_name = "ARGS")]
    pub plugin_args: Vec<String>,
}

// ─── Tunnel Command ────────────────────────────────────────────────────────────

#[derive(Parser, Debug)]
pub struct TunnelArgs {
    /// Local port to expose via Cloudflare Tunnel
    #[arg(long, short = 'p', default_value = "8080", value_name = "PORT")]
    pub port: u16,

    /// Path to the cloudflared binary (auto-detected if not specified)
    #[arg(long, value_name = "PATH")]
    pub cloudflared_path: Option<String>,
}
