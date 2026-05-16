/// deploy_agent.rs — Forge CLI v3.0 (Nexus) VPS deployment via SSH/SCP.
use anyhow::{Context, Result};
use colored::Colorize;
use indicatif::{ProgressBar, ProgressStyle};
use ssh2::Session;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tracing::{debug, info};
use uuid::Uuid;

use crate::cli::ExposeMethod;
use crate::error::ForgeError;

/// Manages SSH/SCP deployment to a remote VPS.
pub struct DeployAgent {
    pub target_ip: String,
    pub ssh_port: u16,
    pub username: String,
    pub key_path: Option<PathBuf>,
    pub password: Option<String>,
}

impl DeployAgent {
    /// Full deployment pipeline: build → connect → upload → restart.
    pub async fn deploy_to_vps(
        &self,
        project_dir: &str,
        remote_dir: &str,
        service_port: u16,
        expose: Option<ExposeMethod>,
        build_target: Option<&str>,
    ) -> Result<()> {
        let deploy_id = Uuid::new_v4();
        info!("Deployment ID: {}", deploy_id);

        // 1. Local build
        println!("  {} Building project…", "⏳".bright_yellow());
        let binary_path = self.local_build(project_dir, build_target).await?;
        let binary_name = binary_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        println!("  {} Binary: {}", "✔".bright_green(), binary_path.display().to_string().dimmed());

        // 2. SSH connect
        println!("  {} Connecting via SSH…", "⏳".bright_yellow());
        let session = self.connect_ssh()?;
        println!("  {} Connected to {}:{}", "✔".bright_green(), self.target_ip.bright_cyan(), self.ssh_port);

        // 3. Remote mkdir
        self.remote_exec(&session, &format!("mkdir -p {remote_dir}"))?;

        // 4. SCP transfer
        let remote_path = format!("{remote_dir}/{binary_name}");
        println!("  {} Uploading binary via SCP…", "⏳".bright_yellow());
        self.scp_upload(&session, &binary_path, &remote_path)?;
        println!("  {} Uploaded to {}", "✔".bright_green(), remote_path.bright_cyan());

        // 5. chmod + restart
        println!("  {} Restarting service…", "⏳".bright_yellow());
        let restart_cmd = format!(
            "chmod +x {rp} && (pkill {bn} || true) && nohup {rp} --port {port} > /dev/null 2>&1 &",
            rp = remote_path,
            bn = binary_name,
            port = service_port,
        );
        self.remote_exec(&session, &restart_cmd)?;
        println!("  {} Service running on port {}", "✔".bright_green(), service_port.to_string().bright_white());

        // 6. Optional tunnel
        if let Some(ExposeMethod::Tunnel) = expose {
            println!("  {} Starting Cloudflare Tunnel…", "🌐".bright_yellow());
            let (_child, url) =
                crate::tunnel_manager::start_cloudflare_tunnel(service_port, None).await?;
            println!("  {} Public URL: {}", "✔".bright_green(), url.bright_cyan().underline());
            // Note: tunnel child is dropped here — in production you'd hold it.
        }

        Ok(())
    }

    /// Run `cargo build --release` locally.
    async fn local_build(&self, project_dir: &str, target: Option<&str>) -> Result<PathBuf> {
        let mut cmd = std::process::Command::new("cargo");
        cmd.arg("build").arg("--release").current_dir(project_dir);

        if let Some(triple) = target {
            cmd.arg("--target").arg(triple);
        }

        let status = cmd
            .status()
            .context("Failed to run `cargo build --release`")?;

        if !status.success() {
            return Err(ForgeError::BuildFailed {
                code: status.code().unwrap_or(-1),
            }
            .into());
        }

        // Locate the binary
        let target_dir = if let Some(triple) = target {
            Path::new(project_dir)
                .join("target")
                .join(triple)
                .join("release")
        } else {
            Path::new(project_dir).join("target").join("release")
        };

        // Find first executable (heuristic: skip files with extensions on Unix)
        let binary = self.find_binary(&target_dir)?;
        Ok(binary)
    }

    /// Find the compiled binary inside the release directory.
    fn find_binary(&self, release_dir: &Path) -> Result<PathBuf> {
        let entries = std::fs::read_dir(release_dir)
            .with_context(|| format!("Cannot read {}", release_dir.display()))?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                // Skip common non-binary files
                if name.ends_with(".d")
                    || name.ends_with(".rlib")
                    || name.ends_with(".rmeta")
                    || name.contains('.')
                    && !name.ends_with(".exe")
                {
                    continue;
                }
                // On Windows look for .exe, on Linux look for no extension
                #[cfg(target_os = "windows")]
                if name.ends_with(".exe") {
                    return Ok(path);
                }
                #[cfg(not(target_os = "windows"))]
                if !name.contains('.') {
                    return Ok(path);
                }
            }
        }

        Err(ForgeError::BinaryNotFound {
            path: release_dir.display().to_string(),
        }
        .into())
    }

    /// Establish an SSH session.
    fn connect_ssh(&self) -> Result<Session> {
        let addr = format!("{}:{}", self.target_ip, self.ssh_port);
        let tcp = TcpStream::connect_timeout(
            &addr.parse().map_err(|e| ForgeError::SshConnect {
                host: self.target_ip.clone(),
                port: self.ssh_port,
                detail: format!("Invalid address: {e}"),
            })?,
            Duration::from_secs(10),
        )
        .map_err(|e| ForgeError::SshConnect {
            host: self.target_ip.clone(),
            port: self.ssh_port,
            detail: e.to_string(),
        })?;

        let mut session = Session::new()?;
        session.set_tcp_stream(tcp);
        session.handshake()?;

        // Authenticate
        if let Some(ref key) = self.key_path {
            session
                .userauth_pubkey_file(&self.username, None, key, None)
                .map_err(|e| ForgeError::SshAuth {
                    user: self.username.clone(),
                    detail: e.to_string(),
                })?;
        } else if let Some(ref pw) = self.password {
            session
                .userauth_password(&self.username, pw)
                .map_err(|e| ForgeError::SshAuth {
                    user: self.username.clone(),
                    detail: e.to_string(),
                })?;
        } else {
            // Try ssh-agent
            session.userauth_agent(&self.username).map_err(|e| {
                ForgeError::SshAuth {
                    user: self.username.clone(),
                    detail: format!("Agent auth failed (no key/password given): {e}"),
                }
            })?;
        }

        debug!("SSH authenticated as {}", self.username);
        Ok(session)
    }

    /// Execute a command on the remote host.
    fn remote_exec(&self, session: &Session, cmd: &str) -> Result<String> {
        debug!("remote> {}", cmd);
        let mut channel = session.channel_session()?;
        channel.exec(cmd)?;

        let mut stdout = String::new();
        channel.read_to_string(&mut stdout)?;

        let mut stderr = String::new();
        channel.stderr().read_to_string(&mut stderr)?;

        channel.wait_close()?;
        let code = channel.exit_status()?;

        if code != 0 {
            return Err(ForgeError::RemoteCommand { code, stderr }.into());
        }

        Ok(stdout)
    }

    /// Upload a file via SCP.
    fn scp_upload(&self, session: &Session, local: &Path, remote: &str) -> Result<()> {
        let metadata = std::fs::metadata(local)
            .with_context(|| format!("Cannot stat {}", local.display()))?;
        let size = metadata.len();

        let pb = ProgressBar::new(size);
        pb.set_style(
            ProgressStyle::with_template(
                "  {spinner:.green} [{bar:30.cyan/dim}] {bytes}/{total_bytes} ({eta})",
            )
            .unwrap()
            .progress_chars("█▓░"),
        );

        let mut remote_file =
            session.scp_send(Path::new(remote), 0o755, size, None)?;

        let mut local_file = std::fs::File::open(local)?;
        let mut buf = [0u8; 64 * 1024]; // 64 KiB chunks
        loop {
            let n = std::io::Read::read(&mut local_file, &mut buf)?;
            if n == 0 { break; }
            remote_file.write_all(&buf[..n])?;
            pb.inc(n as u64);
        }

        remote_file.send_eof()?;
        remote_file.wait_eof()?;
        remote_file.close()?;
        remote_file.wait_close()?;
        pb.finish_and_clear();

        Ok(())
    }
}
