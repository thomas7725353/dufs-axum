# 🚀 Dufs-Axum 快速开始

## 5分钟上手指南

### 1. 编译项目

```bash
cd /Users/andy/CLionProjects/dufs-axum
cargo build --release
```

### 2. 运行服务器

```bash
# 基础用法 - 服务当前目录
cargo run

# 完整功能
cargo run -- --port 8080 --allow-all --enable-cors

# 生产环境
./target/release/dufs-axum --port 8080 /var/www
```

### 3. 访问服务

打开浏览器访问: http://localhost:5000

## 📋 常用命令

```bash
# 开发文件服务器
cargo run -- --port 8080 --allow-all

# SPA托管
cargo run -- /path/to/dist --render-spa --enable-cors

# 只读文件服务
cargo run -- /path/to/files

# 调试模式
RUST_LOG=debug cargo run

# WebDAV服务器
cargo run -- --allow-upload --allow-delete /webdav
```

## 🔧 配置示例

### Docker Compose

```yaml
version: '3'
services:
  dufs:
    build: .
    ports:
      - "8080:5000"
    volumes:
      - ./data:/data
    command: ["--port", "5000", "--allow-all", "/data"]
```

### Nginx反向代理

```nginx
server {
    listen 80;
    server_name files.example.com;

    location / {
        proxy_pass http://127.0.0.1:5000;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
    }
}
```

## 📊 功能对照表

| 功能 | 命令行参数 | 默认值 |
|------|-----------|--------|
| 端口 | `--port 8080` | 5000 |
| 上传 | `--allow-upload` | 关闭 |
| 删除 | `--allow-delete` | 关闭 |
| 全部权限 | `--allow-all` | 关闭 |
| CORS | `--enable-cors` | 关闭 |
| SPA模式 | `--render-spa` | 关闭 |
| 隐藏文件 | `--hidden "*.tmp"` | 无 |

## ✨ 特色功能

### 1. JSON API
```bash
curl "http://localhost:5000/?json" | jq
```

### 2. 范围请求
```bash
curl -H "Range: bytes=0-100" http://localhost:5000/file.txt
```

### 3. WebDAV
```bash
# 创建目录
curl -X MKCOL http://localhost:5000/newdir

# 查询属性
curl -X PROPFIND http://localhost:5000/
```

### 4. 健康检查
```bash
curl http://localhost:5000/__health__
```

## 🎯 下一步

1. 浏览器访问 http://localhost:5000
2. 查看 README.md 了解更多功能
3. 查看 FINAL_SUMMARY.md 了解架构
4. 根据需要添加新功能

## 💬 获取帮助

```bash
cargo run -- --help
```

Happy serving! 🎉
