/// ai_gateway.rs — Forge CLI v3.0 (Nexus) AI scaffolding gateway.
///
/// Communicates with a local Ollama instance to generate project file trees
/// from natural-language prompts. Writes all generated files to disk using
/// async parallel I/O via `tokio::task::JoinSet`.

use anyhow::{Context, Result};
use indicatif::{ProgressBar, ProgressStyle};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tracing::{debug, info, warn};

use crate::error::ForgeError;

// ─── Types ─────────────────────────────────────────────────────────────────────

/// A single file entry returned by the AI.
#[derive(Debug, Deserialize, Serialize)]
pub struct FileEntry {
    pub path: String,
    pub content: String,
}

/// The expected JSON response shape from Ollama.
#[derive(Debug, Deserialize, Serialize)]
pub struct FileTree {
    pub files: Vec<FileEntry>,
}

/// Raw Ollama `/api/generate` response envelope.
#[derive(Debug, Deserialize)]
struct OllamaResponse {
    response: String,
}

// ─── Gateway ───────────────────────────────────────────────────────────────────

/// Manages communication with the Ollama API for AI-driven scaffolding.
pub struct AiGateway {
    base_url: String,
    model: String,
    client: reqwest::Client,
    output_dir: String,
}

impl AiGateway {
    /// Create a new `AiGateway`.
    ///
    /// # Arguments
    /// - `base_url`   — Ollama API base URL (e.g. `http://localhost:11434`)
    /// - `model`      — Model tag to use (e.g. `qwen2.5:14b`)
    /// - `timeout_s`  — HTTP request timeout in seconds
    /// - `output_dir` — Root directory where generated files will be written
    pub fn new(base_url: &str, model: &str, timeout_s: u64, output_dir: &str) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_s))
            .build()
            .expect("failed to build HTTP client");

        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            model: model.to_string(),
            client,
            output_dir: output_dir.to_string(),
        }
    }

    /// Generate a full project from a natural-language prompt.
    ///
    /// Returns a list of file paths that were written to disk.
    pub async fn generate_project(&self, prompt: &str) -> Result<Vec<String>> {
        let spinner = ProgressBar::new_spinner();
        spinner.set_style(
            ProgressStyle::with_template("{spinner:.cyan} {msg}")
                .unwrap()
                .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"]),
        );
        spinner.set_message("Waiting for AI response...");
        spinner.enable_steady_tick(Duration::from_millis(100));

        // ── Build the system prompt ────────────────────────────────────────────
        let system_prompt = r#"You are a senior software engineer and code generator.
You MUST respond with ONLY a valid JSON object — no markdown, no explanation, no commentary.

The JSON object MUST conform to this exact schema:
{
  "files": [
    { "path": "relative/path/to/file.ext", "content": "full file content here" }
  ]
}

Rules:
1. Every "path" must be a relative POSIX path (forward slashes, no leading slash).
2. Every "content" must be the COMPLETE, production-ready source code for that file.
3. Include ALL necessary files: source code, config files (Cargo.toml, package.json, etc.), .gitignore, and a README.md.
4. Do NOT wrap the JSON in a markdown code fence.
5. Do NOT include any text before or after the JSON object."#;

        let payload = serde_json::json!({
            "model": self.model,
            "prompt": prompt,
            "system": system_prompt,
            "stream": false,
            "options": {
                "temperature": 0.3,
                "num_predict": 8192
            }
        });

        debug!("Sending generate request to Ollama: {}", self.model);

        // ── Call Ollama ────────────────────────────────────────────────────────
        let url = format!("{}/api/generate", self.base_url);
        let resp = self
            .client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    ForgeError::AiTimeout { seconds: 120 }
                } else {
                    ForgeError::Http(e)
                }
            })?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!(ForgeError::AiResponseFormat {
                detail: format!("Ollama returned HTTP {status}: {body}"),
            });
        }

        let ollama_resp: OllamaResponse = resp
            .json()
            .await
            .context("Failed to deserialize Ollama response envelope")?;

        spinner.set_message("Parsing AI response...");

        // ── Parse the file tree JSON ───────────────────────────────────────────
        let raw = ollama_resp.response.trim().to_string();
        let json_str = strip_code_fence(&raw);

        let file_tree: FileTree = serde_json::from_str(&json_str).map_err(|e| {
            ForgeError::AiParse {
                detail: format!("JSON parse error: {e}\n\nRaw response (first 500 chars):\n{}", &raw[..raw.len().min(500)]),
            }
        })?;

        info!("AI generated {} files", file_tree.files.len());
        spinner.finish_and_clear();

        // ── Write files in parallel ────────────────────────────────────────────
        let written = self.write_files(file_tree.files).await?;

        Ok(written)
    }

    /// Write all generated files to disk using a `JoinSet` for parallel I/O.
    async fn write_files(&self, files: Vec<FileEntry>) -> Result<Vec<String>> {
        use tokio::task::JoinSet;

        let mut set = JoinSet::new();
        let base = self.output_dir.clone();

        let pb = ProgressBar::new(files.len() as u64);
        pb.set_style(
            ProgressStyle::with_template(
                "  {spinner:.green} [{bar:30.cyan/dim}] {pos}/{len} files written",
            )
            .unwrap()
            .progress_chars("█▓░"),
        );

        for file in files {
            let base = base.clone();
            let pb = pb.clone();
            set.spawn(async move {
                let full_path = std::path::Path::new(&base).join(&file.path);

                // Ensure parent directories exist.
                if let Some(parent) = full_path.parent() {
                    tokio::fs::create_dir_all(parent).await.with_context(|| {
                        format!("Failed to create directory: {}", parent.display())
                    })?;
                }

                tokio::fs::write(&full_path, &file.content)
                    .await
                    .with_context(|| format!("Failed to write file: {}", full_path.display()))?;

                pb.inc(1);
                Ok::<String, anyhow::Error>(file.path)
            });
        }

        let mut written = Vec::new();
        while let Some(result) = set.join_next().await {
            match result {
                Ok(Ok(path)) => written.push(path),
                Ok(Err(e)) => {
                    warn!("Failed to write a file: {:#}", e);
                    return Err(e);
                }
                Err(e) => anyhow::bail!("Task join error: {e}"),
            }
        }

        pb.finish_and_clear();
        written.sort();
        Ok(written)
    }
}

// ─── Helpers ───────────────────────────────────────────────────────────────────

/// Strip markdown code fences that LLMs sometimes wrap around JSON.
fn strip_code_fence(s: &str) -> String {
    let trimmed = s.trim();

    // Handle ```json ... ``` or ``` ... ```
    if trimmed.starts_with("```") {
        let without_opening = if let Some(after) = trimmed.strip_prefix("```json") {
            after
        } else if let Some(after) = trimmed.strip_prefix("```JSON") {
            after
        } else {
            // Generic ``` — skip past the first line
            trimmed
                .find('\n')
                .map(|i| &trimmed[i..])
                .unwrap_or(trimmed)
        };

        // Remove trailing ```
        let without_closing = without_opening
            .trim()
            .strip_suffix("```")
            .unwrap_or(without_opening);

        return without_closing.trim().to_string();
    }

    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_plain_json() {
        let input = r#"{"files": []}"#;
        assert_eq!(strip_code_fence(input), input);
    }

    #[test]
    fn strip_json_code_fence() {
        let input = "```json\n{\"files\": []}\n```";
        assert_eq!(strip_code_fence(input), "{\"files\": []}");
    }

    #[test]
    fn strip_generic_code_fence() {
        let input = "```\n{\"files\": []}\n```";
        assert_eq!(strip_code_fence(input), "{\"files\": []}");
    }
}
