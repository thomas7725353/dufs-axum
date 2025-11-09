use super::render::*;
use super::webdav;
use super::{AppState, ASSETS_PREFIX, INDEX_HTML};
use crate::utils::{decode_uri, get_etag};
use async_zip::tokio::write::ZipFileWriter;
use async_zip::{Compression, ZipEntryBuilder};
use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::Response,
};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::info;

pub async fn handle_request(
    State(state): State<AppState>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    body: Body,
) -> Result<Response, StatusCode> {
    let path_str = uri.path();

    // Remove URI prefix
    let path_str = path_str
        .strip_prefix(&state.args.uri_prefix)
        .unwrap_or(path_str)
        .trim_start_matches('/');

    // Decode and resolve path
    let decoded = decode_uri(path_str).ok_or(StatusCode::BAD_REQUEST)?;
    let fs_path = state.args.path.join(&decoded);

    // For PUT, file might not exist yet
    let (canonical, metadata) = if method == Method::PUT {
        // Check parent directory exists and is within serve path
        if let Some(parent) = fs_path.parent() {
            let canonical_parent = fs::canonicalize(parent)
                .await
                .map_err(|_| StatusCode::NOT_FOUND)?;
            if !canonical_parent.starts_with(&state.args.path) {
                return Err(StatusCode::FORBIDDEN);
            }
        }
        // File might not exist, get metadata if it does
        let metadata = fs::metadata(&fs_path).await.ok();
        (fs_path.clone(), metadata)
    } else {
        // For other methods, file must exist
        let canonical = fs::canonicalize(&fs_path)
            .await
            .map_err(|_| StatusCode::NOT_FOUND)?;
        
        if !canonical.starts_with(&state.args.path) {
            return Err(StatusCode::FORBIDDEN);
        }
        
        let metadata = fs::metadata(&canonical)
            .await
            .map_err(|_| StatusCode::NOT_FOUND)?;
        (canonical, Some(metadata))
    };

    match method {
        Method::GET | Method::HEAD => {
            let metadata = metadata.ok_or(StatusCode::NOT_FOUND)?;
            handle_get(
                state,
                canonical,
                metadata,
                method == Method::HEAD,
                query,
                headers,
            )
            .await
        }
        Method::PUT => {
            if !state.args.allow_upload {
                return Err(StatusCode::FORBIDDEN);
            }
            // Check if updating existing file requires delete permission
            if metadata.as_ref().map(|m| m.is_file()).unwrap_or(false) && !state.args.allow_delete {
                return Err(StatusCode::FORBIDDEN);
            }
            handle_put(state, canonical, body, headers).await
        }
        Method::PATCH => {
            let metadata = metadata.ok_or(StatusCode::NOT_FOUND)?;
            if !state.args.allow_upload {
                return Err(StatusCode::FORBIDDEN);
            }
            if !metadata.is_file() {
                return Err(StatusCode::NOT_FOUND);
            }
            handle_patch(canonical, body, headers, metadata.len()).await
        }
        Method::DELETE => {
            let metadata = metadata.ok_or(StatusCode::NOT_FOUND)?;
            if !state.args.allow_delete {
                return Err(StatusCode::FORBIDDEN);
            }
            handle_delete(canonical, metadata.is_dir()).await
        }
        Method::OPTIONS => Ok(handle_options()),
        _ if method.as_str() == "PROPFIND" => {
            let metadata = metadata.ok_or(StatusCode::NOT_FOUND)?;
            webdav::handle_propfind(state, canonical, metadata).await
        }
        _ if method.as_str() == "MKCOL" => {
            if !state.args.allow_upload {
                return Err(StatusCode::FORBIDDEN);
            }
            webdav::handle_mkcol(canonical).await
        }
        _ if method.as_str() == "COPY" => {
            let _metadata = metadata.ok_or(StatusCode::NOT_FOUND)?;
            if !state.args.allow_upload {
                return Err(StatusCode::FORBIDDEN);
            }
            webdav::handle_copy(state, canonical, headers).await
        }
        _ if method.as_str() == "MOVE" => {
            let _metadata = metadata.ok_or(StatusCode::NOT_FOUND)?;
            if !state.args.allow_upload || !state.args.allow_delete {
                return Err(StatusCode::FORBIDDEN);
            }
            webdav::handle_move(state, canonical, headers).await
        }
        _ if method.as_str() == "PROPPATCH" => {
            webdav::handle_proppatch(canonical).await
        }
        _ if method.as_str() == "LOCK" => {
            let metadata = metadata.ok_or(StatusCode::NOT_FOUND)?;
            if metadata.is_file() {
                webdav::handle_lock(canonical, headers).await
            } else {
                Err(StatusCode::NOT_FOUND)
            }
        }
        _ if method.as_str() == "UNLOCK" => {
            let metadata = metadata.ok_or(StatusCode::NOT_FOUND)?;
            if metadata.is_file() {
                Response::builder()
                    .status(StatusCode::NO_CONTENT)
                    .body(Body::empty())
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
            } else {
                Err(StatusCode::NOT_FOUND)
            }
        }
        _ => Err(StatusCode::METHOD_NOT_ALLOWED),
    }
}

async fn handle_get(
    state: AppState,
    path: PathBuf,
    metadata: std::fs::Metadata,
    head_only: bool,
    query: HashMap<String, String>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    if metadata.is_dir() {
        handle_directory(state, path, head_only, query).await
    } else {
        // Check for special query parameters for files
        if query.contains_key("edit") {
            handle_edit_file(state, path, "Edit", head_only).await
        } else if query.contains_key("view") {
            handle_edit_file(state, path, "View", head_only).await
        } else if query.contains_key("hash") {
            handle_hash_file(path, head_only).await
        } else {
            handle_file(state, path, metadata, head_only, headers).await
        }
    }
}

async fn handle_directory(
    state: AppState,
    path: PathBuf,
    head_only: bool,
    query: HashMap<String, String>,
) -> Result<Response, StatusCode> {
    // Check for index.html
    if state.args.render_index || state.args.render_try_index {
        let index_path = path.join("index.html");
        if index_path.exists() {
            if let Ok(content) = fs::read(&index_path).await {
                let mime = "text/html; charset=utf-8";
                return Ok(create_file_response(content, mime, head_only));
            }
        }
        if state.args.render_index {
            return Err(StatusCode::NOT_FOUND);
        }
    }

    // Search feature
    if let Some(search_query) = query.get("q").cloned() {
        if state.args.allow_search {
            return handle_search(state, path, &search_query, head_only, query).await;
        }
    }

    // ZIP download
    if query.contains_key("zip") && state.args.allow_archive {
        return handle_zip_download(state, path).await;
    }

    // Generate directory listing
    let mut entries = Vec::new();
    let mut read_dir = fs::read_dir(&path)
        .await
        .map_err(|_| StatusCode::FORBIDDEN)?;

    while let Ok(Some(entry)) = read_dir.next_entry().await {
        let file_name = entry.file_name().to_string_lossy().to_string();

        // Skip hidden files
        if state.args.is_path_hidden(&file_name) {
            continue;
        }

        if let Ok(meta) = entry.metadata().await {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            let path_type = if meta.is_dir() {
                PathType::Dir
            } else if meta.is_symlink() {
                PathType::SymlinkFile
            } else {
                PathType::File
            };

            entries.push(PathItem {
                name: file_name,
                path_type,
                mtime,
                size: meta.len(),
            });
        }
    }

    // Sort by name
    entries.sort_by(|a, b| match (a.is_dir(), b.is_dir()) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    // Build response data
    let relative_path = path.strip_prefix(&state.args.path).unwrap_or(&path);
    let href = format!("/{}", normalize_path(relative_path));

    let data = IndexData {
        href,
        uri_prefix: state.args.uri_prefix.clone(),
        kind: "Index".to_string(),
        allow_upload: state.args.allow_upload,
        allow_delete: state.args.allow_delete,
        allow_search: state.args.allow_search,
        allow_archive: state.args.allow_archive,
        auth: state.args.auth.is_some(),
        dir_exists: true,
        paths: entries,
    };

    // JSON response
    if query.contains_key("json") {
        let json = render_json(&data);
        return Ok(create_json_response(json, head_only));
    }

    // HTML response
    let html = render_index(INDEX_HTML, &data, ASSETS_PREFIX, &state.args.uri_prefix);
    Ok(create_html_response(html, head_only))
}

async fn handle_file(
    _state: AppState,
    path: PathBuf,
    metadata: std::fs::Metadata,
    head_only: bool,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let size = metadata.len();
    let modified = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let etag = get_etag(&path, modified, size);

    // Check If-None-Match
    if let Some(if_none_match) = headers.get(header::IF_NONE_MATCH) {
        if if_none_match.to_str().ok() == Some(&etag) {
            return Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .body(Body::empty())
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR);
        }
    }

    // Handle Range requests
    if let Some(range_header) = headers.get(header::RANGE) {
        if let Ok(range) = range_header.to_str() {
            if let Some((start, end)) = crate::utils::parse_range(range, size) {
                return serve_file_range(&path, start, end, size, &etag, head_only).await;
            }
        }
    }

    // Serve full file
    serve_full_file(&path, size, &etag, head_only).await
}

async fn serve_full_file(
    path: &Path,
    size: u64,
    etag: &str,
    head_only: bool,
) -> Result<Response, StatusCode> {
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string();

    if head_only {
        return Response::builder()
            .header(header::CONTENT_TYPE, mime)
            .header(header::CONTENT_LENGTH, size)
            .header(header::ETAG, etag)
            .header(header::ACCEPT_RANGES, "bytes")
            .body(Body::empty())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR);
    }

    let content = fs::read(path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_LENGTH, content.len())
        .header(header::ETAG, etag)
        .header(header::ACCEPT_RANGES, "bytes")
        .body(Body::from(content))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn serve_file_range(
    path: &Path,
    start: u64,
    end: u64,
    total: u64,
    etag: &str,
    head_only: bool,
) -> Result<Response, StatusCode> {
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string();

    let content_range = format!("bytes {}-{}/{}", start, end, total);
    let length = end - start + 1;

    if head_only {
        return Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, mime)
            .header(header::CONTENT_LENGTH, length)
            .header(header::CONTENT_RANGE, content_range)
            .header(header::ETAG, etag)
            .body(Body::empty())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR);
    }

    // Read range from file
    let mut file = fs::File::open(path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut buffer = vec![0; length as usize];

    use tokio::io::AsyncSeekExt;
    file.seek(std::io::SeekFrom::Start(start))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    file.read_exact(&mut buffer)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Response::builder()
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_LENGTH, length)
        .header(header::CONTENT_RANGE, content_range)
        .header(header::ETAG, etag)
        .body(Body::from(buffer))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn handle_put(
    _state: AppState,
    path: PathBuf,
    body: Body,
    _headers: HeaderMap,
) -> Result<Response, StatusCode> {
    // Ensure parent directory exists
    if let Some(parent) = path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        }
    }

    // Stream body to file
    let mut file = fs::File::create(&path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| StatusCode::BAD_REQUEST)?;
        file.write_all(&chunk)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    file.flush()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    info!("File uploaded: {}", path.display());

    Response::builder()
        .status(StatusCode::CREATED)
        .body(Body::empty())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn handle_delete(path: PathBuf, is_dir: bool) -> Result<Response, StatusCode> {
    let result = if is_dir {
        fs::remove_dir_all(&path).await
    } else {
        fs::remove_file(&path).await
    };

    match result {
        Ok(_) => Response::builder()
            .status(StatusCode::NO_CONTENT)
            .body(Body::empty())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn handle_zip_download(state: AppState, path: PathBuf) -> Result<Response, StatusCode> {
    use std::io::Cursor;
    use tokio_util::compat::TokioAsyncWriteCompatExt;

    // Create a buffer to hold ZIP data
    let buffer = Cursor::new(Vec::new());
    let compat_writer = buffer.compat_write();
    let mut zip_writer = ZipFileWriter::new(compat_writer);

    // Walk directory and add files to ZIP
    let walker = walkdir::WalkDir::new(&path).into_iter();
    for entry in walker.filter_entry(|e| {
        // Skip hidden files
        let name = e.file_name().to_string_lossy();
        !state.args.is_path_hidden(&name)
    }) {
        let entry = entry.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let entry_path = entry.path();

        if entry_path.is_file() {
            let relative_path = entry_path
                .strip_prefix(&path)
                .unwrap_or(entry_path)
                .to_string_lossy()
                .to_string();

            // Read file content
            let content = fs::read(entry_path)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            // Add to ZIP
            let entry_builder = ZipEntryBuilder::new(relative_path.into(), Compression::Deflate);

            zip_writer
                .write_entry_whole(entry_builder, &content)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        }
    }

    let inner = zip_writer
        .close()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .into_inner();

    let zip_buffer = inner.into_inner();

    // Get directory name for ZIP filename
    let dir_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive");

    let filename = format!("{}.zip", dir_name);
    let disposition = format!("attachment; filename=\"{}\"", filename);

    Response::builder()
        .header(header::CONTENT_TYPE, "application/zip")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CONTENT_LENGTH, zip_buffer.len())
        .body(Body::from(zip_buffer))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn handle_search(
    state: AppState,
    path: PathBuf,
    query: &str,
    head_only: bool,
    params: HashMap<String, String>,
) -> Result<Response, StatusCode> {
    let query_lower = query.to_lowercase();
    let mut results = Vec::new();

    // Walk directory and search for matching files
    let walker = walkdir::WalkDir::new(&path).into_iter();
    for entry in walker.filter_entry(|e| {
        let name = e.file_name().to_string_lossy();
        !state.args.is_path_hidden(&name)
    }) {
        let entry = entry.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let entry_path = entry.path();
        let file_name = entry_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");

        // Check if filename matches query
        if file_name.to_lowercase().contains(&query_lower) {
            if let Ok(meta) = entry.metadata() {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);

                let path_type = if meta.is_dir() {
                    PathType::Dir
                } else if meta.is_symlink() {
                    PathType::SymlinkFile
                } else {
                    PathType::File
                };

                results.push(PathItem {
                    name: file_name.to_string(),
                    path_type,
                    mtime,
                    size: meta.len(),
                });
            }
        }
    }

    // Sort results
    results.sort_by(|a, b| match (a.is_dir(), b.is_dir()) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    // Build response data
    let relative_path = path.strip_prefix(&state.args.path).unwrap_or(&path);
    let href = format!("/{}", normalize_path(relative_path));

    let data = IndexData {
        href,
        uri_prefix: state.args.uri_prefix.clone(),
        kind: "Index".to_string(),
        allow_upload: state.args.allow_upload,
        allow_delete: state.args.allow_delete,
        allow_search: state.args.allow_search,
        allow_archive: state.args.allow_archive,
        auth: state.args.auth.is_some(),
        dir_exists: true,
        paths: results,
    };

    // JSON response
    if params.contains_key("json") {
        let json = render_json(&data);
        return Ok(create_json_response(json, head_only));
    }

    // HTML response
    let html = render_index(INDEX_HTML, &data, ASSETS_PREFIX, &state.args.uri_prefix);
    Ok(create_html_response(html, head_only))
}

fn handle_options() -> Response {
    Response::builder()
        .header(
            "Allow",
            "GET, HEAD, PUT, PATCH, DELETE, OPTIONS, PROPFIND, PROPPATCH, MKCOL, COPY, MOVE, LOCK, UNLOCK",
        )
        .header("DAV", "1,2")
        .body(Body::empty())
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

// Handle PATCH - file append/resume upload
async fn handle_patch(
    path: PathBuf,
    body: Body,
    headers: HeaderMap,
    current_size: u64,
) -> Result<Response, StatusCode> {
    // Parse upload offset from Upload-Offset header
    let offset = if let Some(offset_header) = headers.get("Upload-Offset") {
        offset_header
            .to_str()
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or(StatusCode::BAD_REQUEST)?
    } else {
        // If no offset specified, append to end
        current_size
    };

    // Open file for writing at offset
    use tokio::io::AsyncSeekExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    file.seek(std::io::SeekFrom::Start(offset))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Stream body to file
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| StatusCode::BAD_REQUEST)?;
        file.write_all(&chunk)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    file.flush()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Response::builder()
        .status(StatusCode::NO_CONTENT)
        .body(Body::empty())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

// Handle file edit/view
async fn handle_edit_file(
    state: AppState,
    path: PathBuf,
    kind: &str,
    head_only: bool,
) -> Result<Response, StatusCode> {
    // Read file content
    let content = fs::read_to_string(&path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let relative_path = path.strip_prefix(&state.args.path).unwrap_or(&path);
    let href = format!("/{}", normalize_path(relative_path));

    // Create data for editor
    let data = serde_json::json!({
        "href": href,
        "uri_prefix": state.args.uri_prefix,
        "kind": kind,
        "editable": content,
        "allow_upload": state.args.allow_upload,
        "allow_delete": state.args.allow_delete,
        "allow_search": state.args.allow_search,
        "allow_archive": state.args.allow_archive,
        "auth": state.args.auth.is_some(),
        "dir_exists": true,
        "paths": [],
    });

    let json_data = serde_json::to_string(&data).unwrap_or_default();
    use base64::{engine::general_purpose::STANDARD, Engine};
    let encoded_data = STANDARD.encode(json_data);

    let html = INDEX_HTML
        .replace("__ASSETS_PREFIX__", &format!("{}{}", state.args.uri_prefix, ASSETS_PREFIX))
        .replace("__INDEX_DATA__", &encoded_data);

    Ok(create_html_response(html, head_only))
}

// Handle file hash calculation
async fn handle_hash_file(path: PathBuf, head_only: bool) -> Result<Response, StatusCode> {
    use sha2::{Digest, Sha256};

    let content = fs::read(&path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut sha256 = Sha256::new();
    sha256.update(&content);
    let sha256_hash = format!("{:x}", sha256.finalize());

    let md5_hash = format!("{:x}", md5::compute(&content));

    let response_text = format!(
        "SHA-256: {}\nMD5: {}\n",
        sha256_hash, md5_hash
    );

    let builder = Response::builder()
        .header(header::CONTENT_TYPE, "text/plain")
        .header(header::CONTENT_LENGTH, response_text.len());

    if head_only {
        builder.body(Body::empty()).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    } else {
        builder.body(Body::from(response_text)).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    }
}

// Helper functions
fn create_html_response(content: String, head_only: bool) -> Response {
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CONTENT_LENGTH, content.len());

    if head_only {
        builder.body(Body::empty()).unwrap_or_else(|_| Response::new(Body::empty()))
    } else {
        builder.body(Body::from(content)).unwrap_or_else(|_| Response::new(Body::empty()))
    }
}

fn create_json_response(content: String, head_only: bool) -> Response {
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CONTENT_LENGTH, content.len());

    if head_only {
        builder.body(Body::empty()).unwrap_or_else(|_| Response::new(Body::empty()))
    } else {
        builder.body(Body::from(content)).unwrap_or_else(|_| Response::new(Body::empty()))
    }
}

fn create_file_response(content: Vec<u8>, mime: &str, head_only: bool) -> Response {
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_LENGTH, content.len());

    if head_only {
        builder.body(Body::empty()).unwrap_or_else(|_| Response::new(Body::empty()))
    } else {
        builder.body(Body::from(content)).unwrap_or_else(|_| Response::new(Body::empty()))
    }
}
