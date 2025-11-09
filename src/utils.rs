use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, CONTROLS};
use std::path::Path;

// URL encoding set
#[allow(dead_code)]
const FRAGMENT: &AsciiSet = &CONTROLS.add(b' ').add(b'"').add(b'<').add(b'>').add(b'`');

#[allow(dead_code)]
pub fn encode_uri(path: &str) -> String {
    path.split('/')
        .map(|seg| utf8_percent_encode(seg, FRAGMENT).to_string())
        .collect::<Vec<_>>()
        .join("/")
}

pub fn decode_uri(path: &str) -> Option<String> {
    percent_decode_str(path)
        .decode_utf8()
        .ok()
        .map(|s| s.to_string())
}

#[allow(dead_code)]
pub fn get_file_name(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

#[allow(dead_code)]
pub fn format_size(size: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = size as f64;
    let mut unit_idx = 0;

    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }

    if unit_idx == 0 {
        format!("{} {}", size as u64, UNITS[unit_idx])
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

#[allow(dead_code)]
pub fn format_datetime(timestamp: i64) -> String {
    use chrono::{Local, TimeZone};

    if let Some(dt) = Local.timestamp_opt(timestamp, 0).single() {
        dt.format("%Y-%m-%d %H:%M:%S").to_string()
    } else {
        String::new()
    }
}

pub fn get_etag(path: &Path, modified: i64, size: u64) -> String {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();
    hasher.update(path.to_string_lossy().as_bytes());
    hasher.update(modified.to_le_bytes());
    hasher.update(size.to_le_bytes());

    let result = hasher.finalize();
    let bytes: [u8; 8] = result[0..8].try_into().expect("SHA256 hash is always 32 bytes");
    format!("\"{:x}\"", u64::from_le_bytes(bytes))
}

// Parse HTTP Range header
pub fn parse_range(range_header: &str, total_size: u64) -> Option<(u64, u64)> {
    let range = range_header.strip_prefix("bytes=")?;

    if range.contains(',') {
        return None; // Multiple ranges not supported
    }

    let parts: Vec<&str> = range.split('-').collect();
    if parts.len() != 2 {
        return None;
    }

    match (parts[0].parse::<u64>(), parts[1].parse::<u64>()) {
        (Ok(start), Ok(end)) if start <= end && end < total_size => Some((start, end)),
        (Ok(start), Err(_)) if start < total_size => Some((start, total_size - 1)),
        (Err(_), Ok(suffix)) if suffix <= total_size => Some((total_size - suffix, total_size - 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_range() {
        assert_eq!(parse_range("bytes=0-499", 1000), Some((0, 499)));
        assert_eq!(parse_range("bytes=500-999", 1000), Some((500, 999)));
        assert_eq!(parse_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_range("bytes=-500", 1000), Some((500, 999)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
    }

    #[test]
    fn test_encode_decode() {
        let original = "hello world/test file.txt";
        let encoded = encode_uri(original);
        let decoded = decode_uri(&encoded).unwrap();
        assert_eq!(original, decoded);
    }
}
