# Dufs-Axum

**A clean, modern file server built with Axum + Tower + Tracing**

Pure Axum implementation of the dufs file server - simplified, elegant, and production-ready.

## ✨ Features

### Core Functionality ✅
- **Directory Listing** - Beautiful HTML interface with JSON API
- **File Download** - With proper MIME types and ETag support
- **Range Requests** - Partial content support for large files
- **File Upload** - Streaming upload with PUT method
- **File Delete** - Directory and file removal
- **WebDAV** - Full support (PROPFIND, MKCOL, COPY, MOVE)
- **ZIP Archive** - Download directories as ZIP files
- **File Search** - Search files by name with pattern matching

### Advanced Features ✅
- **Authentication** - HTTP Basic authentication support
- **CORS Support** - Enable cross-origin requests
- **Compression** - Automatic gzip/br/deflate compression via Tower
- **Logging** - Structured logging with tracing
- **SPA Mode** - Single Page Application support
- **Index Rendering** - Serve index.html automatically
- **Hidden Files** - Glob pattern filtering

### Security
- **Path Traversal Protection** - Automatic canonicalization
- **ETag Support** - HTTP caching with conditional requests
- **File Size Limits** - Configurable upload limits (10GB default)
- **Basic Authentication** - Username/password protection

## 🚀 Quick Start

```bash
# Run with defaults (port 5000, current directory)
cargo run

# Specify port and enable features
cargo run -- --port 8080 --allow-all --enable-cors

# Serve specific directory
cargo run -- /path/to/serve --allow-upload --allow-delete

# SPA mode with custom URI prefix
cargo run -- --render-spa --uri-prefix /files/
```

## 📖 Usage

```
Usage: dufs-axum [OPTIONS] [PATH]

Arguments:
  [PATH]  Directory to serve [default: .]

Options:
  -p, --port <PORT>              Port to listen on [default: 5000]
      --allow-upload             Allow file upload
      --allow-delete             Allow file deletion
  -A, --allow-all                Allow all operations
      --allow-archive            Allow archive download
      --allow-search             Allow search
      --enable-cors              Enable CORS
      --render-index             Render index.html if present
      --render-try-index         Try to render index.html
      --render-spa               Single Page Application mode
      --hidden <PATTERN>         Hidden file patterns (glob)
      --uri-prefix <PREFIX>      URI prefix [default: /]
      --compress <LEVEL>         Compression level [none, low, medium, high]
      --auth <USER:PASS>         Basic authentication (format: username:password)
  -h, --help                     Print help
  -V, --version                  Print version
```

## 🏗️ Architecture

### Tech Stack
- **Axum 0.7** - Modern web framework with excellent ergonomics
- **Tower** - Composable middleware (CORS, compression, tracing)
- **Tracing** - Structured logging to stdout
- **Tokio** - Async runtime

### Code Structure
```
src/
├── main.rs              - Entry point and server startup
├── args.rs              - CLI argument parsing
├── utils.rs             - URI encoding, formatting utilities
└── server/
    ├── mod.rs           - Router setup and state
    ├── handlers.rs      - HTTP request handlers
    ├── render.rs        - HTML/JSON rendering
    └── webdav.rs        - WebDAV support
```

### Design Principles
- **Simplicity** - Clean, readable code without unnecessary abstractions
- **Pure Axum** - No Hyper abstractions, native Axum patterns
- **Tower Middleware** - Composable, reusable middleware layers
- **Type Safety** - Leverage Rust's type system for correctness

## 📊 Comparison

| Feature | Original Dufs | Dufs-Axum |
|---------|--------------|-----------|
| Framework | Hyper | Axum |
| Middleware | Custom | Tower |
| Logging | log + custom | tracing |
| Lines of Code | ~4000 | ~1000 |
| Source Files | 8 | 8 |
| File Upload | ✅ | ✅ |
| ZIP Archive | ✅ | ✅ |
| Search | ✅ | ✅ |
| WebDAV | ✅ | ✅ (COPY, MOVE) |
| Authentication | ✅ | ✅ (Basic) |
| TLS | Built-in | Use reverse proxy |
| Complexity | High | Low |

## 🎯 What's Different?

### Removed for Simplicity
- ❌ TLS support (use nginx/caddy)
- ❌ Unix socket support
- ❌ Multi-address binding
- ❌ Custom log formats
- ❌ Log file output

### Added/Improved
- ✅ Cleaner Axum-native routing
- ✅ Type-safe extractors
- ✅ Tower middleware composition
- ✅ Better error handling
- ✅ Structured logging with tracing

## 🔧 Development

```bash
# Build
cargo build --release

# Run tests
cargo test

# Format code
cargo fmt

# Lint
cargo clippy

# Run with debug logging
RUST_LOG=debug cargo run
```

## 📝 Examples

### Basic File Server
```bash
cargo run -- --port 8080
```

### Full-Featured Server (Short Form)
```bash
cargo run -- -A --port 8080
```

### With Authentication
```bash
cargo run -- -A --auth admin:secret123
```

### File Server with ZIP Download Support
```bash
cargo run -- \
  -A \
  --port 8080
```

### SPA Hosting
```bash
cargo run -- \
  /path/to/dist \
  --render-spa \
  --enable-cors
```

### Read-Only Server
```bash
cargo run -- /path/to/files
```

### Server with Hidden Files
```bash
cargo run -- \
  --hidden "*.log" \
  --hidden ".git" \
  --hidden "node_modules"
```

## 🌟 Highlights

1. **Pure Axum** - No Hyper Service trait, native Axum patterns
2. **~1000 Lines** - Complete functionality in minimal code
3. **Tower Middleware** - CORS, compression, tracing out of the box
4. **Production Ready** - ETag, Range requests, proper MIME types
5. **Type Safe** - Compile-time guarantees, no runtime panics
6. **Full WebDAV** - PROPFIND, MKCOL, COPY, MOVE support
7. **Streaming Upload** - Memory-efficient file uploads
8. **ZIP Archives** - Download entire directories as ZIP
9. **Search** - Fast file search with pattern matching
10. **Authentication** - HTTP Basic authentication built-in

## 📦 Deployment

### Docker
```dockerfile
FROM rust:1.75 as builder
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/dufs-axum /usr/local/bin/
EXPOSE 5000
CMD ["dufs-axum", "--port", "5000", "--allow-all"]
```

### Systemd
```ini
[Unit]
Description=Dufs-Axum File Server
After=network.target

[Service]
Type=simple
ExecStart=/usr/local/bin/dufs-axum --port 8080 /var/www
Restart=always

[Install]
WantedBy=multi-user.target
```

## 🤝 Contributing

This is a learning project demonstrating clean Axum architecture. Feel free to:
- Report issues
- Suggest improvements
- Submit PRs

## 📄 License

MIT OR Apache-2.0

## 🙏 Credits

Based on the excellent [dufs](https://github.com/sigoden/dufs) by sigoden.
Reimplemented with Axum for simplicity and modern Rust practices.

---

**Note**: This is a simplified version focused on core functionality.
For production use with TLS/auth needs, consider the original dufs or add reverse proxy.
