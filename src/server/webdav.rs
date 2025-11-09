use super::AppState;
use crate::utils::decode_uri;
use axum::{
    body::Body,
    http::{HeaderMap, StatusCode},
    response::Response,
};
use std::path::PathBuf;
use tokio::fs;

pub async fn handle_propfind(
    _state: AppState,
    path: PathBuf,
    metadata: std::fs::Metadata,
) -> Result<Response, StatusCode> {
    let is_dir = metadata.is_dir();
    let size = metadata.len();

    let modified = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:">
  <D:response>
    <D:href>{}</D:href>
    <D:propstat>
      <D:prop>
        <D:displayname>{}</D:displayname>
        <D:getcontentlength>{}</D:getcontentlength>
        <D:getlastmodified>{}</D:getlastmodified>
        <D:resourcetype>{}</D:resourcetype>
      </D:prop>
      <D:status>HTTP/1.1 200 OK</D:status>
    </D:propstat>
  </D:response>
</D:multistatus>"#,
        path.file_name().unwrap_or_default().to_string_lossy(),
        path.file_name().unwrap_or_default().to_string_lossy(),
        if is_dir { 0 } else { size },
        httpdate::fmt_http_date(std::time::UNIX_EPOCH + std::time::Duration::from_secs(modified)),
        if is_dir { "<D:collection/>" } else { "" }
    );

    Response::builder()
        .status(207) // Multi-Status
        .header("Content-Type", "application/xml; charset=utf-8")
        .header("DAV", "1,2")
        .body(Body::from(xml))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

pub async fn handle_mkcol(path: PathBuf) -> Result<Response, StatusCode> {
    match fs::create_dir(&path).await {
        Ok(_) => Response::builder()
            .status(StatusCode::CREATED)
            .body(Body::empty())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR),
        Err(_) => Err(StatusCode::CONFLICT),
    }
}

pub async fn handle_copy(
    state: AppState,
    src_path: PathBuf,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    // Get Destination header
    let destination = headers
        .get("Destination")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;

    // Parse destination URL to get path
    let dest_path_str = if let Some(url_path) = destination
        .strip_prefix("http://")
        .or_else(|| destination.strip_prefix("https://"))
    {
        // Extract path from full URL
        url_path.split('/').skip(1).collect::<Vec<_>>().join("/")
    } else {
        destination.trim_start_matches('/').to_string()
    };

    // Remove URI prefix if present
    let dest_path_str = dest_path_str
        .strip_prefix(state.args.uri_prefix.trim_start_matches('/'))
        .unwrap_or(&dest_path_str);

    // Decode and resolve destination path
    let decoded = decode_uri(dest_path_str).ok_or(StatusCode::BAD_REQUEST)?;
    let dest_path = state.args.path.join(&decoded);

    // Security check
    let _canonical_dest = match dest_path.canonicalize() {
        Ok(p) => p,
        Err(_) => {
            // Path might not exist yet, check parent
            if let Some(parent) = dest_path.parent() {
                let canonical_parent = parent.canonicalize().map_err(|_| StatusCode::CONFLICT)?;
                if !canonical_parent.starts_with(&state.args.path) {
                    return Err(StatusCode::FORBIDDEN);
                }
            }
            dest_path.clone()
        }
    };

    // Check Overwrite header (default is "T")
    let overwrite = headers
        .get("Overwrite")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("T");

    if dest_path.exists() && overwrite == "F" {
        return Err(StatusCode::PRECONDITION_FAILED);
    }

    // Perform copy
    if src_path.is_dir() {
        copy_dir_recursive(src_path.clone(), dest_path.clone()).await?;
    } else {
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        }
        fs::copy(&src_path, &dest_path)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    let status = if dest_path.exists() {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::CREATED
    };

    Response::builder()
        .status(status)
        .body(Body::empty())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

pub async fn handle_move(
    state: AppState,
    src_path: PathBuf,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    // Get Destination header
    let destination = headers
        .get("Destination")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;

    // Parse destination URL to get path
    let dest_path_str = if let Some(url_path) = destination
        .strip_prefix("http://")
        .or_else(|| destination.strip_prefix("https://"))
    {
        url_path.split('/').skip(1).collect::<Vec<_>>().join("/")
    } else {
        destination.trim_start_matches('/').to_string()
    };

    // Remove URI prefix if present
    let dest_path_str = dest_path_str
        .strip_prefix(state.args.uri_prefix.trim_start_matches('/'))
        .unwrap_or(&dest_path_str);

    // Decode and resolve destination path
    let decoded = decode_uri(dest_path_str).ok_or(StatusCode::BAD_REQUEST)?;
    let dest_path = state.args.path.join(&decoded);

    // Security check
    if let Some(parent) = dest_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .await
                .map_err(|_| StatusCode::CONFLICT)?;
        }
        let canonical_parent = parent.canonicalize().map_err(|_| StatusCode::CONFLICT)?;
        if !canonical_parent.starts_with(&state.args.path) {
            return Err(StatusCode::FORBIDDEN);
        }
    }

    // Check Overwrite header
    let overwrite = headers
        .get("Overwrite")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("T");

    if dest_path.exists() && overwrite == "F" {
        return Err(StatusCode::PRECONDITION_FAILED);
    }

    // Perform move
    fs::rename(&src_path, &dest_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Response::builder()
        .status(StatusCode::CREATED)
        .body(Body::empty())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn copy_dir_recursive(
    src: PathBuf,
    dst: PathBuf,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), StatusCode>> + Send>> {
    Box::pin(async move {
        fs::create_dir_all(&dst)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let mut entries = fs::read_dir(&src)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        while let Ok(Some(entry)) = entries.next_entry().await {
            let entry_path = entry.path();
            let file_name = entry.file_name();
            let dest_path = dst.join(&file_name);

            if entry_path.is_dir() {
                copy_dir_recursive(entry_path, dest_path).await?;
            } else {
                fs::copy(&entry_path, &dest_path)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            }
        }

        Ok(())
    })
}

pub async fn handle_proppatch(_path: PathBuf) -> Result<Response, StatusCode> {
    // WebDAV PROPPATCH - just return success (we don't actually store properties)
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:">
  <D:response>
    <D:propstat>
      <D:status>HTTP/1.1 200 OK</D:status>
    </D:propstat>
  </D:response>
</D:multistatus>"#;

    Response::builder()
        .status(207) // Multi-Status
        .header("Content-Type", "application/xml; charset=utf-8")
        .body(Body::from(xml))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

pub async fn handle_lock(path: PathBuf, _headers: HeaderMap) -> Result<Response, StatusCode> {
    // Fake lock implementation - WebDAV clients expect this
    let lock_token = uuid::Uuid::new_v4().to_string();
    
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<D:prop xmlns:D="DAV:">
  <D:lockdiscovery>
    <D:activelock>
      <D:locktype><D:write/></D:locktype>
      <D:lockscope><D:exclusive/></D:lockscope>
      <D:depth>0</D:depth>
      <D:timeout>Second-3600</D:timeout>
      <D:locktoken>
        <D:href>opaquelocktoken:{}</D:href>
      </D:locktoken>
      <D:lockroot>
        <D:href>{}</D:href>
      </D:lockroot>
    </D:activelock>
  </D:lockdiscovery>
</D:prop>"#,
        lock_token,
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
    );

    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/xml; charset=utf-8")
        .header("Lock-Token", format!("<opaquelocktoken:{}>", lock_token))
        .body(Body::from(xml))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
