#!/bin/bash

# Dufs-Axum 功能测试脚本

set -e

PORT=5555
BASE_URL="http://admin:testpass@localhost:$PORT"
TESTDIR="test_dufs_$$"

echo "🚀 Starting Dufs-Axum test suite..."
echo "=================================="
echo ""

# 创建测试目录
mkdir -p "$TESTDIR"
cd "$TESTDIR"

# 启动服务器
echo "📦 Starting server on port $PORT..."
cargo run --manifest-path=.. -- \
  --port $PORT \
  --allow-all \
  --auth admin:testpass \
  --hidden "*.hidden" &

SERVER_PID=$!
echo "Server PID: $SERVER_PID"

# 等待服务器启动
sleep 3

# 清理函数
cleanup() {
  echo ""
  echo "🧹 Cleaning up..."
  kill $SERVER_PID 2>/dev/null || true
  cd ..
  rm -rf "$TESTDIR"
  echo "✅ Cleanup complete"
}

trap cleanup EXIT

echo ""
echo "🧪 Running tests..."
echo ""

# 测试 1: 健康检查
echo "1️⃣  Health check..."
curl -s http://localhost:$PORT/__health__ | grep -q "OK" && echo "   ✅ Pass" || echo "   ❌ Fail"

# 测试 2: 文件上传
echo "2️⃣  File upload (PUT)..."
echo "Hello, World!" > test.txt
curl -s -X PUT --data-binary @test.txt "$BASE_URL/uploaded.txt" > /dev/null
curl -s "$BASE_URL/uploaded.txt" | grep -q "Hello, World!" && echo "   ✅ Pass" || echo "   ❌ Fail"

# 测试 3: Range 请求
echo "3️⃣  Range request..."
PARTIAL=$(curl -s -H "Range: bytes=0-4" "$BASE_URL/uploaded.txt")
[ "$PARTIAL" = "Hello" ] && echo "   ✅ Pass" || echo "   ❌ Fail (got: $PARTIAL)"

# 测试 4: ETag 和 304
echo "4️⃣  ETag and 304 Not Modified..."
ETAG=$(curl -sI "$BASE_URL/uploaded.txt" | grep -i etag | cut -d' ' -f2 | tr -d '\r')
STATUS=$(curl -sI -H "If-None-Match: $ETAG" "$BASE_URL/uploaded.txt" | head -n1 | cut -d' ' -f2)
[ "$STATUS" = "304" ] && echo "   ✅ Pass" || echo "   ❌ Fail (got status: $STATUS)"

# 测试 5: 搜索功能
echo "5️⃣  File search..."
curl -s "$BASE_URL/?q=uploaded&json" | grep -q "uploaded.txt" && echo "   ✅ Pass" || echo "   ❌ Fail"

# 测试 6: 认证失败
echo "6️⃣  Authentication (should fail)..."
STATUS=$(curl -sI http://localhost:$PORT/uploaded.txt | head -n1 | cut -d' ' -f2)
[ "$STATUS" = "401" ] && echo "   ✅ Pass" || echo "   ❌ Fail (got status: $STATUS)"

# 测试 7: WebDAV MKCOL
echo "7️⃣  WebDAV MKCOL..."
curl -s -X MKCOL "$BASE_URL/testdir/" > /dev/null
curl -s "$BASE_URL/?json" | grep -q "testdir" && echo "   ✅ Pass" || echo "   ❌ Fail"

# 测试 8: WebDAV COPY
echo "8️⃣  WebDAV COPY..."
curl -s -X COPY "$BASE_URL/uploaded.txt" -H "Destination: /backup.txt" > /dev/null
curl -s "$BASE_URL/backup.txt" | grep -q "Hello, World!" && echo "   ✅ Pass" || echo "   ❌ Fail"

# 测试 9: WebDAV MOVE
echo "9️⃣  WebDAV MOVE..."
curl -s -X MOVE "$BASE_URL/backup.txt" -H "Destination: /renamed.txt" > /dev/null
curl -sI "$BASE_URL/renamed.txt" | head -n1 | grep -q "200" && echo "   ✅ Pass" || echo "   ❌ Fail"

# 测试 10: 删除文件
echo "🔟 File deletion..."
curl -s -X DELETE "$BASE_URL/renamed.txt" > /dev/null
STATUS=$(curl -sI "$BASE_URL/renamed.txt" | head -n1 | cut -d' ' -f2)
[ "$STATUS" = "404" ] && echo "   ✅ Pass" || echo "   ❌ Fail (got status: $STATUS)"

echo ""
echo "=================================="
echo "✨ All tests completed!"
echo ""
