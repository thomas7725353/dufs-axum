# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview
This repository contains Dufs-Axum, a distinctive utility file server built with the Rust Axum web framework. It's a single-crate application that provides HTTP file serving capabilities with authentication, WebDAV support, and extensive configuration options.

## Common Commands

### Build
* Release build:
    * cargo build --release
* Debug build:
    * cargo build
* Check (fast build verification):
    * cargo check

### Run
* Basic server (serves current directory on port 5000):
    * cargo run
* Custom port and path:
    * cargo run -- --port 8080 --serve-path /path/to/serve
* With authentication:
    * cargo run -- --auth user:pass@/
* Shell completions:
    * cargo run -- --completions zsh

### Test
* Run all tests:
    * cargo test
* Run tests with output:
    * cargo test -- --nocapture
* Run specific test:
    * cargo test test_name

### Lint/Format
* Format code:
    * cargo fmt
* Lint (Clippy):
    * cargo clippy
* Combined checks:
    * cargo fmt && cargo clippy -- -D warnings

## Project Structure and Architecture

### Single-Crate Architecture
This is a **single-crate workspace** (not a multi-crate workspace). The project structure is:

```
src/
├── main.rs         # Application entry point and HTTP handlers
├── lib.rs          # Library module exports
├── args.rs         # Command-line argument parsing with Clap
├── auth.rs         # Authentication middleware and access control
├── server.rs       # Server state structures (AppState, PathInfo)
├── middleware.rs   # HTTP middleware layers (logging, auth, CORS)
├── logger.rs       # Logging configuration
└── utils.rs        # Utility functions
```

### Core Components

**1. Main Application (`main.rs`):**
- Axum router setup with routes for all HTTP methods (GET, HEAD, PUT, PATCH, DELETE, OPTIONS)
- WebDAV support (PROPFIND, MKCOL, COPY, MOVE)
- Middleware stack (logging, auth, CORS)
- Server startup with graceful shutdown

**2. Command-Line Interface (`args.rs`):**
- Comprehensive CLI with 20+ configurable options using Clap
- Environment variable support for all settings (DUFS_* prefix)
- Shell completion generation for bash, zsh, fish, powershell, elvish
- Configuration file support (TOML format)

**3. Authentication System (`auth.rs`):**
- Basic HTTP authentication
- Per-directory access control (read/write/readonly/index-only)
- Anonymous access support
- Path-based permission mapping

**4. HTTP Handlers (in `main.rs`):**
- `GET/HEAD`: File serving and directory listing
- `PUT`: File upload and creation
- `PATCH`: File appending
- `DELETE`: File/directory deletion
- `OPTIONS`: CORS preflight
- `PROPFIND/MKCOL/COPY/MOVE`: WebDAV operations

**5. Middleware Layers (`middleware.rs`):**
- `HttpLogger`: Custom HTTP request/response logging
- `AuthLayer`: Authentication and authorization
- `CorsLayer`: Cross-origin resource sharing

**6. State Management (`server.rs`):**
- `AppState`: Shared application state (args, access_control, running flag)
- `PathInfo`: Path resolution and security

### Configuration Approach

**Command-Line Configuration:**
- Server binding: `--bind`, `--port`
- Serving path: `--serve-path`
- Authentication: `--auth user:pass@/dir1:rw,/dir2`
- Access control: `--allow-upload`, `--allow-delete`, `--allow-search`, `--allow-symlink`, `--allow-archive`
- Rendering modes: `--render-index`, `--render-try-index`, `--render-spa`
- CORS: `--enable-cors`
- Logging: `--log-format`, `--log-file`
- Compression: `--compress` (none, low, medium, high)

**Environment Variables:**
- All CLI options have corresponding environment variables with `DUFS_*` prefix
- Example: `DUFS_PORT=8080 cargo run`

### Key Dependencies

**Core HTTP Framework:**
- `axum` (0.7) - Main web framework
- `hyper` (1) + `hyper-util` - Low-level HTTP implementation
- `tokio` (1) - Async runtime

**Authentication & Security:**
- `base64` - Base64 encoding for HTTP auth
- `md5` - MD5 hashing for authentication
- `sha2` - SHA-256 hashing for file ETags

**File System Operations:**
- `async_zip` - Asynchronous ZIP file creation
- `tokio-fs` - Async file system operations
- `walkdir` - Directory traversal

**HTTP & Web Standards:**
- `headers` - HTTP header types
- `mime_guess` - MIME type detection
- `httpdate` - HTTP date formatting
- `percent-encoding` - URL encoding/decoding
- `xml-rs` - XML generation for WebDAV

**Utilities:**
- `chrono` - Date/time handling
- `uuid` - UUID generation for nonces
- `indexmap` - Insertion-ordered HashMap
- `serde` + `serde_json` + `serde_yaml` - Serialization
- `anyhow` - Error handling
- `tracing` + `log` - Structured logging

### Security Features

- **Path Traversal Protection**: Canonical path checking in `resolve_path`
- **Basic Authentication**: Username/password protection
- **Per-Directory Permissions**: Granular access control (ro/rw/index)
- **CORS Support**: Configurable cross-origin policies
- **Request Validation**: Input sanitization and encoding

### Development Patterns

**Code Organization:**
- Clear module separation by functionality
- Comprehensive error handling with `anyhow`
- Async/await throughout for concurrent operations
- Tower middleware pattern for cross-cutting concerns

**State Management:**
- `Arc` for shared state across async tasks
- `AtomicBool` for server shutdown signal
- Path resolution with security checks

**HTTP Handling:**
- Conditional request support (ETag, Last-Modified)
- Range request support (partial implementation)
- Proper MIME type detection
- HTML directory listing generation

### Testing

**Test Dependencies:**
- `assert_cmd` - Command-line testing
- `reqwest` - HTTP client for integration tests
- `assert_fs` - File system testing utilities
- `rstest` - Parameterized testing

**Test Organization:** Tests are organized within source files (unit tests), with integration tests covering HTTP operations.

### Notable Implementation Details

**WebDAV Support:**
- PROPFIND for property discovery
- MKCOL for directory creation
- COPY/MOVE for file operations
- XML-based property responses

**Authentication Flow:**
- Basic authentication with per-path permissions
- Anonymous access support
- Path-based access control (read/write/readonly/index-only)

**File Serving:**
- Directory listing with HTML interface
- File streaming with proper headers
- ETag generation for caching
- Conditional request handling

**Middleware Stack:**
- Request logging with customizable format
- Authentication and authorization
- CORS handling for cross-origin requests

### Build Configuration

**Release Optimization:**
- LTO (Link Time Optimization)
- Single codegen unit
- Symbol stripping
- Panic abort for smaller binaries

This is a well-structured, feature-rich file server following Rust best practices with proper error handling, async operations, and clean module separation.