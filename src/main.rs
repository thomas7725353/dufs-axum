mod args;
mod middleware;
mod server;
mod utils;

use args::Args;
use clap::Parser;
use server::{create_router, AppState};
use std::net::SocketAddr;
use tokio::net::TcpListener;
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Parse arguments
    let mut args = Args::parse();
    args.normalize()?;

    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // Create server state
    let state = AppState::new(args.clone());

    // Build router
    let app = create_router(state);

    // Bind to address
    let addr = SocketAddr::from(([0, 0, 0, 0], args.port));
    let listener = TcpListener::bind(addr).await?;

    // Print listening info
    print_banner(&args)?;

    info!("Server started on port {}", args.port);

    // Run server
    axum::serve(listener, app).await?;

    Ok(())
}

fn print_banner(args: &Args) -> anyhow::Result<()> {
    println!("Dufs {} - File Server", env!("CARGO_PKG_VERSION"));
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Serve path: {}", args.path.display());
    println!("URI prefix: {}", args.uri_prefix);
    println!();

    // Get local IP addresses
    let ifaces = if_addrs::get_if_addrs()?;
    let mut printed = false;

    for iface in ifaces.iter() {
        if iface.ip().is_ipv4() {
            println!("  http://{}:{}{}", iface.ip(), args.port, args.uri_prefix);
            printed = true;
        }
    }

    if !printed {
        println!("  http://0.0.0.0:{}{}", args.port, args.uri_prefix);
    }

    println!();
    println!("Features:");
    if args.allow_upload {
        println!("  ✓ Upload enabled");
    }
    if args.allow_delete {
        println!("  ✓ Delete enabled");
    }
    if args.allow_archive {
        println!("  ✓ Archive enabled");
    }
    if args.allow_search {
        println!("  ✓ Search enabled");
    }
    if args.enable_cors {
        println!("  ✓ CORS enabled");
    }
    if args.render_index {
        println!("  ✓ Render index.html");
    }
    if args.render_spa {
        println!("  ✓ SPA mode");
    }
    if args.auth.is_some() {
        println!("  ✓ Authentication enabled");
    }

    if !args.hidden.is_empty() {
        println!("  ✓ Hidden patterns: {:?}", args.hidden);
    }

    println!();
    println!("Press Ctrl+C to stop");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    Ok(())
}
