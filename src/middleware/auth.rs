use axum::{
    body::Body,
    extract::Request,
    http::{header, StatusCode},
    middleware::Next,
    response::Response,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::sync::Arc;

#[derive(Clone)]
pub struct AuthConfig {
    pub username: String,
    pub password: String,
}

impl AuthConfig {
    pub fn from_str(auth_str: &str) -> Option<Self> {
        let parts: Vec<&str> = auth_str.splitn(2, ':').collect();
        if parts.len() == 2 {
            Some(Self {
                username: parts[0].to_string(),
                password: parts[1].to_string(),
            })
        } else {
            None
        }
    }
}

pub async fn auth_middleware(
    auth_config: Arc<Option<AuthConfig>>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // If no auth configured, allow all requests
    let Some(config) = auth_config.as_ref() else {
        return Ok(next.run(request).await);
    };

    // Get Authorization header
    let auth_header = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());

    // Check if auth is valid
    if let Some(auth) = auth_header {
        if let Some(credentials) = auth.strip_prefix("Basic ") {
            if let Ok(decoded) = STANDARD.decode(credentials) {
                if let Ok(decoded_str) = String::from_utf8(decoded) {
                    let parts: Vec<&str> = decoded_str.splitn(2, ':').collect();
                    if parts.len() == 2
                        && parts[0] == config.username
                        && parts[1] == config.password
                    {
                        return Ok(next.run(request).await);
                    }
                }
            }
        }
    }

    // Authentication failed - return 401
    Response::builder()
        .status(StatusCode::UNAUTHORIZED)
        .header(header::WWW_AUTHENTICATE, r#"Basic realm="dufs-axum""#)
        .body(Body::from("Authentication required"))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
