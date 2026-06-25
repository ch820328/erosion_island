# 03 · 前後端通訊與 Gemini Prompt 規格（API Schema）

> 本文件定義 **client ↔ server** 的通訊協定與 **server ↔ Gemini** 的提示規格。
> 原則：**規則層（裁決）與敘事層（Gemini）解耦**。前端只接收結構化事件；Gemini 只負責「表演」，不負責規則裁決。

---

## 1. 傳輸架構（Rust / axum 後端 ↔ Angular 前端）

| 通道 | 技術 | 用途 |
| --- | --- | --- |
| 即時推播 | **WebSocket（axum ws）** | 每日結算、天災、崩潰、聊天串流 → 前端即時刷新 |
| 指令/查詢 | **REST（axum）** | 開新局、送出玩家指令、查詢狀態快照 |

> 已實作端點：`GET /api/health`、`GET /api/state`、`POST /api/new`、`POST /api/tick`、
> `POST /api/command`、`POST /api/build-facility`、`POST /api/purchase-shop`、
> `POST /api/upgrade-fort`、`POST /api/use-item`、`POST /api/exile`、
> `POST /api/consult`、`GET /ws`。
>
> WebSocket 訊息格式：`{ "type": ..., "data": ... }`，type 包含：
> - `snapshot`：連線時的完整狀態
> - `day:report`：每日結算
> - `chat:message`：單則訊息（如 consult 研判結果、每日事件）
> - `chat:start` `{ id, name }` → 多個 `chat:token` `{ id, token }` → `chat:end` `{ id }`：**LLM 逐字串流**
>
> **職業前兆解鎖**：每日 `day:report.omens` 僅給「模糊前兆」；玩家須 `POST /api/consult`
> 指派**職業對得上、未失智**的 AI，才會擲骰解鎖「約 N 天後將有某天災」的精準預警。

---

## 2. REST 端點（已實作）

| Method | Path | 說明 |
| --- | --- | --- |
| `GET` | `/api/health` | 健康檢查 |
| `GET` | `/api/state` | 遊戲快照 |
| `POST` | `/api/new` | 開新局 `{ seed? }` |
| `POST` | `/api/tick` | 推進一天 |
| `POST` | `/api/command` | `{ agentId, action }` — `gather`/`chop_wood`/…（糧食僅 `gather`） |
| `POST` | `/api/build-facility` | `{ agentId, facility }` 建造設施 |
| `POST` | `/api/purchase-shop` | `{ item }` 商店購買 |
| `POST` | `/api/upgrade-fort` | 工事升級（四資源各 `500×2^level`） |
| `POST` | `/api/use-item` | `{ item, targetId? }` |
| `POST` | `/api/exile` | `{ agentId }` 放逐 |
| `POST` | `/api/consult` | 職業前兆解鎖 |

---

## 3. WebSocket 事件（Server → Client）

事件名稱與 payload 型別**前後端共用**（定義於 `server/src/models`，client 以同名 type 對接）。

```ts
// 每日結算（對應 server 的 DayReport）
"day:report" -> {
  day: number;
  omens: string[];               // 已依職業專長解讀/或模糊化後的前兆文字
  disaster?: { type: DisasterType; cycle: number };
  casualties: string[];          // 死亡 agent 名
  breakdowns: string[];          // 本日精神崩潰 agent 名
  volcano: boolean;              // 第 365 天終焉火山
  loopEnded: boolean;
}

"agent:update" -> Agent;          // 單一 AI 數值變動（HP/精神/狀態）
"resource:update" -> Resources;   // food / wood / fortification
"chat:message" -> {               // 營火聊天 / 朝會（Gemini 串流）
  agentId: string;
  name: string;
  text: string;
  streaming: boolean;            // true=逐字串流中
}
"loop:reset" -> GameSnapshot;     // 跨局重置後的新狀態
```

## 4. WebSocket 事件（Client → Server）

```ts
"command:assign" -> {            // 已由 REST POST /api/command 取代
  agentId: string;
  action: "gather" | "chop_wood" | "mine" | "draw_water" | "herbalism" | "build" | "explore";
}
"chat:talk" -> {                 // 與特定 AI 對話（觸發職業前兆解讀）
  agentId: string;
  prompt: string;
}
```

> **職業過濾器**：`POST /api/consult` 指派具情報專長的 AI（礦工／流浪者／築城師等），才能把模糊前兆升級為精準預警；無關職業或失智則維持模糊。

---

## 5. Gemini 提示規格（Server → Gemini）

### 5.1 System Instruction 模板

每個 AI 的人格由結構化欄位組裝，**不把遊戲規則交給模型裁決**：

```text
你是【{name}】，職業：{profession}。
[人格] {persona_seed}
[現況] 這是你在這座島上的第 {loop_count} 次輪迴；精神穩定度 {mental_stability}/100（狀態：{mental_state}）。
[潛意識] {soul_erosion_digest}   // 見 5.2：上一局關鍵記憶的模糊回聲
[規則] 你只能根據「已知情報」發言。你不知道天災確切日期，除非你的職業能推理。
[語氣] {tone_by_mental_state}    // 穩定=冷靜；緊繃=焦躁；偏執=多疑；失智=語無倫次
```

### 5.2 跨循環靈魂侵蝕摘要（soul_erosion_digest）

Loop 重置時的 RAG 流程：

1. 從上一局 `memory_log` 取 **top-k=3** 最關鍵事件（依情緒權重排序：目睹死亡 > 背叛 > 飢餓 > 受傷）。
2. 套用 `soul_erosion` 權重 → 記憶**模糊化**（人名變模糊、細節遺失，只剩情緒殘響）。
3. 組成「潛意識 Prompt」注入 System Instruction，使 AI 帶著上一局的創傷/羈絆醒來，但說不清為什麼。

### 5.3 好感度 / 關係矩陣（relationship_matrix）

```ts
type RelationshipMatrix = Record<string, Record<string, number>>; // [from][to] = -100..100
// 範例規則（@tune）：
//   挨餓時被玩家分配食物      → 對玩家 +好感
//   被抓到欺騙/說謊          → 對說謊者 -信任
//   目睹同伴為己犧牲          → +深度羈絆（影響跨局潛意識）
```

關係矩陣是**規則層**資料；它影響 Gemini 的人格 prompt（誰信任誰、誰記恨誰），但數值本身由 server 計算。

---

## 6. 共用型別來源（Single Source of Truth）

所有 `DisasterType`、`Profession`、`Agent`、`DayReport` 等型別定義於 **`server/src/models`**，
client 透過共用型別（複製或 workspace 引用）對接，確保前後端契約一致。
