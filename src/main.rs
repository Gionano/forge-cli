/// main.rs — Forge CLI v3.0 (Nexus) entry point.
///
/// Initializes the tracing subscriber, parses CLI arguments via clap,
/// and dispatches to the appropriate async handler for each subcommand.

mod ai_gateway;
mod cli;
mod deploy_agent;
mod error;
mod plugin_engine;
mod tunnel_manager;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use colored::Colorize;
use tracing::Level;

/// ASCII banner shown on startup (unless --quiet is set).
const BANNER: &str = r#"
  ███████╗ ██████╗ ██████╗  ██████╗ ███████╗
  ██╔════╝██╔═══██╗██╔══██╗██╔════╝ ██╔════╝
  █████╗  ██║   ██║██████╔╝██║  ███╗█████╗  
  ██╔══╝  ██║   ██║██╔══██╗██║   ██║██╔══╝  
  ██║     ╚██████╔╝██║  ██║╚██████╔╝███████╗
  ╚═╝      ╚═════╝ ╚═╝  ╚═╝ ╚═════╝ ╚══════╝
                     CLI v3.0 — Codename: Nexus
"#;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // ── Tracing ────────────────────────────────────────────────────────────
    let log_level = match cli.verbose {
        0 => Level::WARN,
        1 => Level::INFO,
        2 => Level::DEBUG,
        _ => Level::TRACE,
    };

    tracing_subscriber::fmt()
        .with_max_level(log_level)
        .with_target(false)
        .with_thread_names(false)
        .init();

    // ── Banner ─────────────────────────────────────────────────────────────
    if !cli.quiet {
        eprintln!("{}", BANNER.bright_cyan());
    }

    // ── Dispatch ───────────────────────────────────────────────────────────
    let result = match cli.command {
        Commands::Init(args) => handle_init(args).await,
        Commands::Deploy(args) => handle_deploy(args).await,
        Commands::Plugin(args) => handle_plugin(args).await,
        Commands::Tunnel(args) => handle_tunnel(args).await,
    };

    // ── Error presentation ─────────────────────────────────────────────────
    if let Err(ref e) = result {
        if !cli.quiet {
            eprintln!("\n{} {:#}", "✖ Error:".bright_red().bold(), e);
        }
        std::process::exit(1);
    }

    Ok(())
}

// ─── Handlers ──────────────────────────────────────────────────────────────────

async fn handle_init(args: cli::InitArgs) -> Result<()> {
    use ai_gateway::AiGateway;
    use std::path::Path;

    let project_dir = Path::new(&args.output_dir).join(&args.project_name);

    if project_dir.exists() && !args.force {
        anyhow::bail!(error::ForgeError::ProjectExists {
            path: project_dir.display().to_string(),
        });
    }

    println!(
        "{} Generating project {} with AI model {}...",
        "⚡".bright_yellow(),
        args.project_name.bright_green().bold(),
        args.model.bright_cyan()
    );

    let gateway = AiGateway::new(
        &args.ollama_url,
        &args.model,
        args.timeout,
        project_dir.to_str().unwrap_or("."),
    );

    let written_files = gateway.generate_project(&args.ai).await?;

    println!(
        "\n{} Scaffolded {} files into {}",
        "✔".bright_green().bold(),
        written_files.len().to_string().bright_white().bold(),
        project_dir.display().to_string().bright_cyan()
    );

    for f in &written_files {
        println!("  {} {}", "→".dimmed(), f.dimmed());
    }

    Ok(())
}

async fn handle_deploy(args: cli::DeployArgs) -> Result<()> {
    use deploy_agent::DeployAgent;

    println!(
        "{} Deploying to {}@{}:{}...",
        "🚀".bright_yellow(),
        args.username.bright_cyan(),
        args.target.bright_green().bold(),
        args.ssh_port.to_string().bright_white()
    );

    let agent = DeployAgent {
        target_ip: args.target,
        ssh_port: args.ssh_port,
        username: args.username,
        key_path: args.key_path.map(std::path::PathBuf::from),
        password: args.password,
    };

    agent
        .deploy_to_vps(
            &args.project_dir,
            &args.remote_dir,
            args.port,
            args.expose,
            args.build_target.as_deref(),
        )
        .await?;

    println!(
        "\n{} Deployment complete.",
        "✔".bright_green().bold()
    );

    Ok(())
}

async fn handle_plugin(args: cli::PluginArgs) -> Result<()> {
    use plugin_engine::PluginEngine;

    println!(
        "{} Loading WASM plugin: {}",
        "🔌".bright_yellow(),
        args.path.bright_cyan()
    );

    let engine = PluginEngine::new()?;
    let exit_code = engine.load_and_run_plugin(&args.path, &args.plugin_args)?;

    if exit_code == 0 {
        println!(
            "{} Plugin exited successfully (code 0).",
            "✔".bright_green().bold()
        );
    } else {
        anyhow::bail!(error::ForgeError::WasmPluginFailed { code: exit_code });
    }

    Ok(())
}

async fn handle_tunnel(args: cli::TunnelArgs) -> Result<()> {
    println!(
        "{} Starting Cloudflare Tunnel on port {}...",
        "🌐".bright_yellow(),
        args.port.to_string().bright_cyan()
    );

    let (mut child, url) =
        tunnel_manager::start_cloudflare_tunnel(args.port, args.cloudflared_path).await?;

    println!(
        "\n{} Tunnel active! Public URL:\n    {}",
        "✔".bright_green().bold(),
        url.bright_cyan().bold().underline()
    );
    println!(
        "\n  {} Press {} to stop the tunnel.",
        "ℹ".bright_blue(),
        "Ctrl+C".bright_white().bold()
    );

    // Wait for Ctrl+C, then tear down the child process.
    tokio::signal::ctrl_c().await?;

    println!("\n{} Shutting down tunnel...", "⏹".bright_yellow());
    let _ = child.kill().await;

    Ok(())
}
