#!/usr/bin/env bash
#
# demo.sh — 不用前端，直接從命令列展示 Erosion Island 核心引擎。
#
#   ./demo.sh              # 預設：跑 365 天模擬 (sim)
#   ./demo.sh sim          # 365 天天災時間軸 + 跨局磨損
#   ./demo.sh sim 7 2      # 指定 seed=7、連續 2 局
#   ./demo.sh narrate      # 實連 Ollama 跑一場朝會 + 跨局潛意識
#   ./demo.sh mock         # 同上，但離線用 Mock 對白（不連網）
#   ./demo.sh test         # 跑 cargo 測試
#   ./demo.sh all          # 測試 → 模擬 → 朝會 一次跑完

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR/server"

command -v cargo >/dev/null 2>&1 || { echo "❌ 找不到 cargo，請先安裝 Rust（stable）。"; exit 1; }
[ -f "$SCRIPT_DIR/.env" ] || { [ -f "$SCRIPT_DIR/.env.example" ] && cp "$SCRIPT_DIR/.env.example" "$SCRIPT_DIR/.env"; }

CMD="${1:-sim}"

run_sim() {
  local seed="${1:-42}" loops="${2:-1}"
  echo "▶ 模擬 365 天 (seed=${seed}, loops=${loops})"
  cargo run --quiet --bin sim -- --seed "$seed" --loops "$loops"
}

run_narrate() {
  echo "▶ 敘事層朝會（實連 Ollama；連不上自動降級 Mock）"
  cargo run --quiet --bin narrate
}

run_mock() {
  echo "▶ 敘事層朝會（離線 Mock）"
  cargo run --quiet --bin narrate -- --mock
}

run_test() {
  echo "▶ cargo test"
  cargo test
}

case "$CMD" in
  sim)     run_sim "${2:-42}" "${3:-1}" ;;
  narrate) run_narrate ;;
  mock)    run_mock ;;
  test)    run_test ;;
  all)     run_test; echo; run_sim 42 1; echo; run_narrate ;;
  *)
    echo "用法：./demo.sh [sim [seed] [loops] | narrate | mock | test | all]"
    exit 1
    ;;
esac
