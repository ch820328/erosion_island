#!/usr/bin/env bash
#
# run.sh — 一鍵啟動 Erosion Island 全端（Rust 後端 + Angular 前端）。
#
#   ./run.sh                              # 前端 :20888、後端 :20889
#   BACK_PORT=20900 FRONT_PORT=20888 ./run.sh
#
# 按 Ctrl+C 會一起關閉前後端。

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

BACK_PORT="${BACK_PORT:-20889}"
FRONT_PORT="${FRONT_PORT:-20888}"

port_in_use() {
  if command -v ss >/dev/null 2>&1; then
    ss -tlnH "sport = :$1" 2>/dev/null | grep -q .
  else
    (echo >/dev/tcp/127.0.0.1/"$1") 2>/dev/null
  fi
}

# 關閉佔用指定埠的程序，再啟動（避免「埠已被佔用」）
free_port() {
  local port="$1"
  local label="$2"
  if ! port_in_use "$port"; then
    return 0
  fi
  echo "⚠️  ${label}埠 ${port} 已被佔用，正在關閉舊程序…"
  if command -v fuser >/dev/null 2>&1; then
    fuser -k "${port}/tcp" 2>/dev/null || true
  else
    local pid
    pid="$(ss -tlnp 2>/dev/null | grep ":${port} " | sed -n 's/.*pid=\([0-9]*\).*/\1/p' | head -1 || true)"
    if [ -n "$pid" ]; then
      kill -TERM "$pid" 2>/dev/null || true
      sleep 1
      kill -KILL "$pid" 2>/dev/null || true
    fi
  fi
  sleep 1
  if port_in_use "$port"; then
    echo "❌ 無法釋放埠 ${port}，請手動關閉後再執行 ./run.sh"
    exit 1
  fi
  echo "   ✓ 埠 ${port} 已釋放"
}

backend_healthy() {
  curl -sf "http://127.0.0.1:${BACK_PORT}/api/health" >/dev/null 2>&1
}

# --- 前置檢查 ---
command -v cargo >/dev/null 2>&1 || { echo "❌ 找不到 cargo，請先安裝 Rust（stable）。"; exit 1; }
command -v npm   >/dev/null 2>&1 || { echo "❌ 找不到 npm，請先安裝 Node.js 22 LTS。"; exit 1; }
command -v curl  >/dev/null 2>&1 || { echo "❌ 找不到 curl。"; exit 1; }

if [ ! -f .env ]; then
  echo "⚠️  根目錄沒有 .env，從 .env.example 複製一份。"
  cp .env.example .env
fi

if [ ! -d client/node_modules ]; then
  echo "📦 第一次執行：安裝前端相依（client/）…"
  (cd client && npm install)
fi

BACK_PID=""
BACK_STARTED_BY_US=false
cleanup() {
  echo ""
  echo "🛑 關閉中…"
  if [ "$BACK_STARTED_BY_US" = true ] && [ -n "$BACK_PID" ]; then
    kill "$BACK_PID" 2>/dev/null || true
  fi
  pkill -P $$ 2>/dev/null || true
  wait 2>/dev/null || true
  echo "✅ 已停止。"
}
trap cleanup INT TERM EXIT

echo "============================================================"
echo "🌋 Erosion Island 啟動中"
echo "   後端 (Rust) : http://localhost:${BACK_PORT}"
echo "   前端 (Angular): http://localhost:${FRONT_PORT}"
echo "   Cursor / 遠端請轉發埠 ${FRONT_PORT}（前端）"
echo "============================================================"

# 先釋放本專案使用的埠，再啟動（前端必須先關，否則 Vite ws 代理仍會連已死的後端而刷屏 EPIPE）
free_port "$FRONT_PORT" "前端"
free_port "$BACK_PORT" "後端"

# --- 後端 ---
echo "🦀 啟動 Rust 後端…（首次編譯需稍候）"
( cd server && PORT="$BACK_PORT" cargo run --quiet --bin server ) &
BACK_PID=$!
BACK_STARTED_BY_US=true

echo -n "   等待後端就緒"
for _ in $(seq 1 90); do
  if backend_healthy; then
    echo " OK"
    break
  fi
  if [ -n "$BACK_PID" ] && ! kill -0 "$BACK_PID" 2>/dev/null; then
    echo ""
    echo "❌ 後端程序意外結束，請檢查 server/ 編譯錯誤。"
    exit 1
  fi
  echo -n "."
  sleep 1
done
if ! backend_healthy; then
  echo ""
  echo "❌ 後端在 90 秒內未就緒（http://localhost:${BACK_PORT}/api/health）"
  exit 1
fi

# --- 前端（前景）---
echo "🅰️  啟動 Angular 前端於 http://0.0.0.0:${FRONT_PORT} …"
cd client
export BACK_PORT
exec npm start -- --host 0.0.0.0 --port "$FRONT_PORT" --allowed-hosts --proxy-config proxy.conf.js
