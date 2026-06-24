# 04 · 開發流程與項目里程碑（Roadmap）

> 技術棧（皆鎖定 LTS / 穩定版）：**Rust stable（axum + tokio）後端 ／ Angular 21（最新 LTS）前端 ／ Node 22 LTS**。
> 原則：**先文字、再數值、後畫面、終 AI**——避免一開始卡在複雜技術細節。
>
> 註：核心引擎曾以 Python → TypeScript 驗證，現已正式移植為 **Rust**（29 個 cargo 測試通過，
> RNG 跨語言一致、天災排程輸出與 TS 版逐日相同）。

---

## Phase 0 · 核心邏輯定稿（已完成）✅

Python 驗證原型已證明天災排程與磨損曲線可行，邏輯已**移植為 TypeScript** 並成為 `server/` 的心臟。

- [x] 設計文件齊全（GDD / 系統規格）
- [x] 天災排程器：13 週期隱藏排程 + Day 365 終焉火山
- [x] 跨局大磨損（複利遞減）+ 局內崩潰閾值
- [x] 可重現（seed）的 365 天模擬

---

## 階段一 · 核心邏輯與黑白版 MVP（Week 1–2）

**目標**：跑通 365 天與每 4 週隨機天災的後端引擎。

- [x] 初始化後端 Node.js + TypeScript 環境
- [x] `DisasterScheduler`：每 28 天週期內秘密隨機抽一天為災難日
- [x] 動態 `GameState.agents`：不限人數管理 AI（HP、技能、磨損度）
- [x] CLI tick 測試：連續推進 365 天，驗證天災如期爆發、Loop 正確重置並扣減能力

**驗收**：`npm run sim -w server` 完整輸出一年天災時間軸與跨局磨損。

---

## 階段二 · 雙層大腦與 RAG 記憶庫架構（Week 3–4）✅

**目標**：AI 夥伴單局內能「記恨/感恩」，Loop 重置時記憶模糊化。

- [x] `RelationshipMatrix` 好感度演算法（分配食物↑、被抓到欺騙信任↓，夾 -100~100）
- [x] 串接 **LLM API（先用 Ollama，`gemma4:latest`）**，設計 System Instruction（依職業 + loopCount + 精神狀態 + 潛意識）
- [x] 跨循環靈魂侵蝕日誌：重置時抽取上一局最關鍵 top-k 筆 + `soul_erosion` 權重 → 模糊化潛意識 Prompt
- [x] 敘事層與規則層解耦：`NarrativeClient` 介面 + `OllamaNarrator`（逾時/失敗自動降級 `MockNarrator`，無 API key 也能跑）
- [x] `GameLoop` 串接：受傷/目睹死亡寫入 `MemoryLog`；`endLoop` 生成 `soulDigest`

**驗收**：`npm run narrate -w server` 實連 LLM 跑朝會；連不上自動降級 Mock。✅

> 備註：本階段以 **Ollama** 作為 LLM 後端（端點與模型由 `.env` 設定，可換 `qwen3.5:27b` 等）。
> 介面已抽象為 `NarrativeClient`，未來要換 Gemini 只需新增一個實作。
> 待辦延伸：用 embedding（`nomic-embed-text`）做「依當前處境檢索相關往事」的進階 RAG。

---

## 階段三 · 前端數據看板與 WebSocket 通訊（Week 5–6）🚧

**目標**：把黑白文字數據編成精美、一目了然的獨立遊戲 UI。

- [x] 建置 Client（**Angular 21（LTS）** standalone / zoneless components）
- [x] 串接 **WebSocket**：後端推播 `day:report` → 前端（HP 條、物資量、時間軸）即時刷新
- [x] 倖存者名冊卡片（`agent-card`）、營火聊天視窗（`log-console`）、時間軸/前兆（`map-panel`）
- [x] **朝會多人對話 UI**：`POST /api/briefing` 全員依序發言
- [x] **LLM 串流逐字顯示**：`chat:start/token/end`（實測 5 人朝會 191 tokens）+ 前端游標動畫
- [ ] 跨局「重逢」演出、串流自動捲動優化

**驗收**：後端一個事件，前端畫面即時反映；朝會逐字串流呈現。✅（dev server 代理 `/api`、`/ws`）

---

## 階段四 · 天災推理與探索系統（完全體玩法）（Week 7–8）🚧

**目標**：實作每日四階段循環，加入前兆系統與職業技能盲點。

- [x] 前兆解鎖邏輯：天災進入前兆視窗時，後端釋放「模糊前兆」
- [x] AI 職業過濾器（`consult`）：指派職業對得上的 AI，才能把「模糊前兆」解鎖為「精準預警」（受可信度擲骰、失智失效）
- [ ] 迷霧森林探索 + 徵召新夥伴（動態 push 進 `agents` 陣列）
- [ ] 每日四階段循環（朝會 → 指令 → 結算 → 晚間事件）正式串接

**驗收**：玩家須靠收集職業 + 朝會推理，才能猜出天災是什麼、哪一天。前兆解鎖機制已成立 ✅。

---

## 階段五 · 平衡度調整與數值打磨（@tune）（Week 9+）

**目標**：調整 365 天物資消耗公式，確保後期 AI 大幅磨損時仍「絕望但有解」。

- [ ] 調整食物腐爛率、避難所防禦力與天災傷害比例
- [ ] 壓力測試：AI 人數 8 → 30 人，測試記憶檢索與 LLM 呼叫延遲/費用優化（Rust 後端並發優勢）

---

## 風險與對策（Risk Register）

| 風險 | 影響 | 對策 |
| --- | --- | --- |
| Gemini 成本/延遲過高 | 朝會卡頓、燒錢 | 邏輯與敘事解耦；快取；可降級 Mock |
| 365 天節奏拖沓 | 中期無聊 | 難度遞增 + 前兆情報戰維持張力 |
| AI 情報不可靠難平衡 | 玩家挫折 | 多源交叉驗證降低隨機懲罰感 |
| 磨損機制懲罰過重 | 勸退玩家 | 跨局也給「記憶/羈絆」正向回饋，非純扣血 |
| 30 人時記憶檢索爆炸 | 延遲/費用失控 | RAG 只取 top-k 關鍵日誌；批次/快取 |

---

## 立即下一步（Next Actions）

1. ✅ 後端引擎已移植為 Rust 並跑通（`cargo run --bin sim`）。
2. ✅ 記憶/關係/敘事層已跑通（`cargo run --bin narrate`，實連 Ollama）。
3. ✅ axum REST + WebSocket 與 Angular 前端骨架已串通。
4. 階段三深化：朝會多人對話 UI、串流逐字、職業前兆解鎖互動。
5. 進階 RAG：用 `nomic-embed-text` embedding 做情境相關往事檢索（Rust reqwest 呼叫 `/api/embed`）。
