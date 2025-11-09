use clap::{Parser, ValueEnum};
use std::path::PathBuf;

#[derive(Parser, Debug, Clone)]
#[command(author, version, about = "Dufs - A file server (Axum version)", long_about = None)]
pub struct Args {
    /// Directory to serve
    #[arg(default_value = ".")]
    pub path: PathBuf,

    /// Port to listen on
    #[arg(short, long, default_value = "5000", env = "PORT")]
    pub port: u16,

    /// Allow file upload
    #[arg(long)]
    pub allow_upload: bool,

    /// Allow file deletion
    #[arg(long)]
    pub allow_delete: bool,

    /// Allow all operations (upload, delete, search, archive)
    #[arg(short = 'A', long)]
    pub allow_all: bool,

    /// Allow archive download
    #[arg(long)]
    pub allow_archive: bool,

    /// Allow search
    #[arg(long)]
    pub allow_search: bool,

    /// Enable CORS
    #[arg(long)]
    pub enable_cors: bool,

    /// Render index.html if present
    #[arg(long)]
    pub render_index: bool,

    /// Try to render index.html, fallback to directory listing
    #[arg(long)]
    pub render_try_index: bool,

    /// Single Page Application mode
    #[arg(long)]
    pub render_spa: bool,

    /// Hidden file patterns (glob)
    #[arg(long, value_name = "PATTERN")]
    pub hidden: Vec<String>,

    /// URI prefix
    #[arg(long, default_value = "/")]
    pub uri_prefix: String,

    /// Compression level
    #[arg(long, value_enum)]
    pub compress: Option<CompressionLevel>,

    /// Basic authentication (format: username:password)
    #[arg(long, value_name = "USER:PASS", env = "DUFS_AUTH")]
    pub auth: Option<String>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CompressionLevel {
    None,
    Low,
    Medium,
    High,
}

impl Args {
    pub fn normalize(&mut self) -> anyhow::Result<()> {
        // Normalize path
        self.path = std::fs::canonicalize(&self.path)?;

        // Apply --allow-all
        if self.allow_all {
            self.allow_upload = true;
            self.allow_delete = true;
            self.allow_archive = true;
            self.allow_search = true;
        }

        // Ensure uri_prefix starts and ends correctly
        if !self.uri_prefix.starts_with('/') {
            self.uri_prefix = format!("/{}", self.uri_prefix);
        }
        if !self.uri_prefix.ends_with('/') {
            self.uri_prefix.push('/');
        }

        Ok(())
    }

    pub fn is_path_hidden(&self, name: &str) -> bool {
        if self.hidden.is_empty() {
            return false;
        }

        for pattern in &self.hidden {
            if glob_match(pattern, name) {
                return true;
            }
        }
        false
    }
}

fn glob_match(pattern: &str, name: &str) -> bool {
    glob::Pattern::new(pattern)
        .map(|p| p.matches(name))
        .unwrap_or(false)
}
