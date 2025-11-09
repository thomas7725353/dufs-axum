pub mod handlers;
pub mod render;
pub mod webdav;

use crate::args::Args;
use crate::middleware::{auth_middleware, AuthConfig};
use axum::{
    extract::DefaultBodyLimit,
    middleware as axum_middleware,
    routing::{any, get},
    Router,
};
use std::sync::Arc;
use tower_http::{
    compression::CompressionLayer,
    cors::CorsLayer,
    trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer},
};
use tracing::Level;

const ASSETS_PREFIX: &str = "__dufs__";
const INDEX_HTML: &str = include_str!("../../assets/index.html");
const INDEX_CSS: &str = include_str!("../../assets/index.css");
const INDEX_JS: &str = include_str!("../../assets/index.js");
const FAVICON: &[u8] = include_bytes!("../../assets/favicon.ico");

#[derive(Clone)]
pub struct AppState {
    pub args: Arc<Args>,
    #[allow(dead_code)]
    pub version: String,
}

impl AppState {
    pub fn new(args: Args) -> Self {
        Self {
            args: Arc::new(args),
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

pub fn create_router(state: AppState) -> Router {
    let cors = if state.args.enable_cors {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
    };

    // Parse auth config
    let auth_config = Arc::new(
        state
            .args
            .auth
            .as_ref()
            .and_then(|s| AuthConfig::from_str(s)),
    );

    // Static assets router
    let assets_router = Router::new()
        .route("/index.html", get(serve_index_html))
        .route("/index.css", get(serve_index_css))
        .route("/index.js", get(serve_index_js))
        .route("/favicon.ico", get(serve_favicon));

    Router::new()
        // Assets
        .nest(&format!("/{ASSETS_PREFIX}"), assets_router)
        // Health check
        .route("/__health__", get(|| async { "OK" }))
        // Main file serving routes
        .route("/*path", any(handlers::handle_request))
        .route("/", any(handlers::handle_request))
        .layer(DefaultBodyLimit::max(10 * 1024 * 1024 * 1024)) // 10GB max
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(axum_middleware::from_fn(move |req, next| {
            let config = auth_config.clone();
            auth_middleware(config, req, next)
        }))
        .layer(CompressionLayer::new())
        .layer(cors)
        .with_state(state)
}

async fn serve_index_html() -> ([(String, String); 1], String) {
    (
        [(
            "content-type".to_string(),
            "text/html; charset=utf-8".to_string(),
        )],
        INDEX_HTML.to_string(),
    )
}

async fn serve_index_css() -> ([(String, String); 1], &'static str) {
    (
        [("content-type".to_string(), "text/css".to_string())],
        INDEX_CSS,
    )
}

async fn serve_index_js() -> ([(String, String); 1], &'static str) {
    (
        [(
            "content-type".to_string(),
            "application/javascript".to_string(),
        )],
        INDEX_JS,
    )
}

async fn serve_favicon() -> ([(String, String); 1], &'static [u8]) {
    (
        [("content-type".to_string(), "image/x-icon".to_string())],
        FAVICON,
    )
}
