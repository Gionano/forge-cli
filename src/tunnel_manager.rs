/// tunnel_manager.rs — Cloudflare Tunnel automation.
use anyhow::{Context, Result};
use regex::Regex;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::time::{timeout, Duration};
use tracing::{debug, info, warn};

use crate::error::ForgeError;

const CLOUDFLARED_SEARCH_PATHS: &[&str] = &[
    "cloudflared",
    "cloudflared.exe",
    "/usr/local/bin/cloudflared",
    "/usr/bin/cloudflared",
];

/// Start a Cloudflare quick-tunnel. Returns `(Child, URL)`.
pub async fn start_cloudflare_tunnel(
    port: u16,
    cloudflared_path: Option<String>,
) -> Result<(Child, String)> {
    let binary = resolve_cloudflared(cloudflared_path).await?;
    info!("Using cloudflared: {}", binary);

    let mut child = Command::new(&binary)
        .args(["tunnel", "--url", &format!("http://localhost:{port}")])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("Failed to spawn cloudflared at '{binary}'"))?;

    let stderr = child.stderr.take().context("No stderr from cloudflared")?;
    let mut reader = BufReader::new(stderr).lines();

    let url_re = Regex::new(r"https://[a-zA-Z0-9\-]+\.trycloudflare\.com").unwrap();

    let url = timeout(Duration::from_secs(30), async {
        while let Ok(Some(line)) = reader.next_line().await {
            debug!("[cloudflared] {}", line);
            if let Some(m) = url_re.find(&line) {
                return Ok::<String, anyhow::Error>(m.as_str().to_string());
            }
        }
        Err(ForgeError::TunnelProcessDied {
            detail: "stderr closed before URL appeared".into(),
        }.into())
    })
    .await
    .map_err(|_| ForgeError::TunnelUrlTimeout)??;

    info!("Tunnel URL: {}", url);
    Ok((child, url))
}

async fn resolve_cloudflared(explicit: Option<String>) -> Result<String> {
    if let Some(p) = explicit {
        if tokio::fs::metadata(&p).await.is_ok() { return Ok(p); }
        warn!("Provided path '{}' not found, searching…", p);
    }
    for c in CLOUDFLARED_SEARCH_PATHS {
        if which_exists(c) { return Ok(c.to_string()); }
    }
    if let Some(home) = dirs::home_dir() {
        for name in ["cloudflared", "cloudflared.exe"] {
            let p = home.join(".cloudflared").join(name);
            if p.exists() { return Ok(p.display().to_string()); }
        }
    }
    Err(ForgeError::CloudflaredNotFound.into())
}

fn which_exists(name: &str) -> bool {
    std::process::Command::new(name)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
}
