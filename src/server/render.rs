use crate::utils::{format_datetime, format_size};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize)]
pub struct IndexData {
    pub href: String,
    pub uri_prefix: String,
    pub kind: String,
    pub allow_upload: bool,
    pub allow_delete: bool,
    pub allow_search: bool,
    pub allow_archive: bool,
    pub auth: bool,
    pub dir_exists: bool,
    pub paths: Vec<PathItem>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PathItem {
    pub name: String,
    pub path_type: PathType,
    pub mtime: i64,
    pub size: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum PathType {
    Dir,
    File,
    SymlinkDir,
    SymlinkFile,
}

impl PathItem {
    pub fn is_dir(&self) -> bool {
        matches!(self.path_type, PathType::Dir | PathType::SymlinkDir)
    }

    #[allow(dead_code)]
    pub fn formatted_size(&self) -> String {
        if self.is_dir() {
            String::new()
        } else {
            format_size(self.size)
        }
    }

    #[allow(dead_code)]
    pub fn formatted_mtime(&self) -> String {
        format_datetime(self.mtime)
    }
}

pub fn render_index(
    template: &str,
    data: &IndexData,
    assets_prefix: &str,
    uri_prefix: &str,
) -> String {
    let json_data = serde_json::to_string(data).unwrap_or_default();
    let encoded_data = STANDARD.encode(json_data);

    template
        .replace("__ASSETS_PREFIX__", &format!("{uri_prefix}{assets_prefix}"))
        .replace("__INDEX_DATA__", &encoded_data)
}

pub fn render_json(data: &IndexData) -> String {
    serde_json::to_string_pretty(data).unwrap_or_default()
}

pub fn normalize_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_string()
}
