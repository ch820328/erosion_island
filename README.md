# 🌋 Erosion Island（侵蝕之島）

> 一場長達 365 天的無人島驚悚生存博弈。玩家指揮一群由 LLM 驅動的 AI 夥伴，在「四週隨機天災」與「靈魂磨損」的雙重壓力下，掙扎求生到第 365 天的終焉火山爆發——然後一切重置，AI 夥伴帶著上一局的創傷與磨損，再次醒來。

**核心一句話**：跟不可預知的時間與逐漸瘋狂的 AI 夥伴賭命。

---

## 技術棧

| 層級 | 技術（皆鎖定 LTS / 穩定版） |
| --- | --- |
| 後端（規則引擎 + 伺服器） | **Rust stable**（`rust-toolchain.toml` 鎖定）— axum 0.7 + tokio 1 + reqwest 0.12 |
| 前端（介面） | **Angular 21（最新 LTS）** standalone / zoneless |
| 執行環境 | **Node.js 22 LTS**（`.nvmrc` / `engines`） |
| AI 敘事 | **LLM API**（先用 **Ollama**；介面解耦、可換 Gemini，連不上自動降級 Mock） |
| 即時通訊 | WebSocket（後端推播 `day:report` / `chat:message`） |

> **版本策略（LTS）**：Rust 無官方 LTS 通道，`stable` 即生產建議通道；Angular 取仍在 LTS
> 支援窗內的最新版（v21，支援至 ~2027/05）；Node 取偶數 LTS（22）。

> 設計鐵則：**規則層（裁決）與敘事層（LLM）解耦**。核心引擎可純命令列、無網路執行與測試。

---

## 專案結構

```text
.
├── docs/                      # 設計與開發文件
│   ├── 01_gdd.md              # 遊戲設計總綱
│   ├── 02_system_spec.md      # 系統規格（天災 / 數值 / 磨損）
│   ├── 03_api_schema.md       # 前後端通訊 + Gemini/LLM Prompt 規格
│   ├── 04_roadmap.md          # 開發流程與里程碑
│   └── 05_stats_economy.md    # 能力、職業、資源與 API（現行數值）
├── server/                    # 後端 (Rust)
│   ├── Cargo.toml
│   └── src/
│       ├── config.rs          # 全域可調參數
│       ├── rng.rs             # 可重現 RNG（mulberry32，跨語言一致）
│       ├── models.rs          # Agent / DisasterPlan / GameState / 職業專長
│       ├── scheduler.rs       # 天災排程器（隱藏排程 + 終焉火山）
│       ├── erosion.rs         # 跨局大磨損 + 局內慢性磨損
│       ├── memory.rs          # MemoryLog（情緒權重、top-k 抽取）
│       ├── social.rs          # RelationshipMatrix（好感度演算法）
│       ├── narrative/         # NarrativeContext / Ollama+Mock / soul_erosion / prompt
│       ├── game.rs            # GameLoop（advance_day / run_year）
│       ├── main.rs            # axum 伺服器（REST + WebSocket）
│       └── bin/{sim,narrate}.rs  # CLI：365 天模擬 / 實連 LLM 朝會
└── client/                    # 前端 (Angular 21)
    └── src/app/
        ├── game.service.ts    # REST + WebSocket 串接（signals）
        ├── models.ts          # 與 Rust 對齊的型別契約
        └── components/        # agent-card / log-console / map-panel
```

---

## 快速開始

需求：**Rust stable（cargo）** 與 **Node.js 22 LTS**（見 `.nvmrc`，可用 `nvm use`）。LLM 設定見 [`.env.example`](.env.example)。

```bash
# 後端：跑一場可重現的 365 天模擬（核心引擎驗收）
cd server && cargo run --bin sim                 # 或 -- --seed 7 --loops 2
cargo run --bin sim -- --batch 100               # 100 局批量平衡報告（七職業夥伴自動派工）

# 後端：實連 LLM 跑一場朝會（連不上自動降級 Mock；--mock 強制離線）
cargo run --bin narrate

# 後端：測試 + 啟動伺服器
cargo test
PORT=20889 cargo run --bin server                 # http://localhost:20889

# 前端：安裝 + 啟動（dev server 代理 /api 與 /ws 到後端）
cd ../client && npm install && npm start          # http://localhost:20888

# 或一鍵啟動全端（推薦）
./run.sh                                          # 前端 :20888、後端 :20889

# 平衡調參：編輯 server/game_balance.toml 後重啟 server（見 docs/05_stats_economy.md）
```

---

## 開發狀態

- **階段一（核心邏輯 MVP）** ✅ 天災排程器、磨損系統、365 天主迴圈。
- **階段二（雙層大腦與記憶庫）** ✅ `MemoryLog` + `RelationshipMatrix` + `soul_erosion` 跨局記憶模糊化 + Ollama/Mock 敘事層。
- **技術棧遷移（Angular + Rust）** ✅ 後端 Rust（`cargo test --lib` 94+ 測試），axum REST + WebSocket；前端 **Angular 21**。
- **階段三/四深化** ✅ 職業前兆解鎖（`/api/consult`）、工事升級、夥伴自動派工、野外遭遇徵人／悟職。

下一步：每日四階段循環串接、跨局「重逢」演出。數值與職業規則以 [`docs/05_stats_economy.md`](docs/05_stats_economy.md) 為準。
完整里程碑見 [`docs/04_roadmap.md`](docs/04_roadmap.md)。
