//! Ollama 敘事實作（階段二的 LLM 後端）。
//! 呼叫 /api/chat，關閉 thinking 模式，逾時或失敗時降級為 mock。

use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use tokio::sync::mpsc::UnboundedSender;

use crate::narrative::context::NarrativeContext;
use crate::narrative::system_instruction::{build_omen_line, build_system_instruction};

fn briefing_user(ctx: &NarrativeContext) -> String {
    format!(
        "{}\n現在是朝會，請向大家報告你的觀測、現在的狀態，並提出一個建議。",
        build_omen_line(&ctx.omens)
    )
}

fn talk_user(player_prompt: &str) -> String {
    format!(
        "指揮者對你說：「{}」。請以你的人格與當前精神狀態回應。",
        player_prompt
    )
}

#[derive(Clone, Debug)]
pub struct LlmEnv {
    pub ollama_url: String,
    pub chat_model: String,
    pub embed_model: String,
    pub timeout_ms: u64,
}

impl LlmEnv {
    pub fn from_env() -> Self {
        Self {
            ollama_url: std::env::var("OLLAMA_URL")
                .unwrap_or_else(|_| "http://10.140.100.124:6006".to_string()),
            chat_model: std::env::var("OLLAMA_MODEL")
                .unwrap_or_else(|_| "gemma4:latest".to_string()),
            embed_model: std::env::var("OLLAMA_EMBED_MODEL")
                .unwrap_or_else(|_| "nomic-embed-text:latest".to_string()),
            timeout_ms: std::env::var("OLLAMA_TIMEOUT_MS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(60_000),
        }
    }
}

#[derive(Deserialize)]
struct OllamaMessage {
    content: String,
}

#[derive(Deserialize)]
struct OllamaChatResponse {
    message: Option<OllamaMessage>,
}

#[derive(Clone)]
pub struct OllamaNarrator {
    env: LlmEnv,
    client: reqwest::Client,
}

impl OllamaNarrator {
    pub fn new(env: LlmEnv) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(env.timeout_ms))
            .build()
            .expect("建立 reqwest client 失敗");
        Self { env, client }
    }

    pub async fn morning_briefing(&self, ctx: &NarrativeContext) -> Result<String, String> {
        self.chat(ctx, &briefing_user(ctx)).await
    }

    pub async fn talk(&self, ctx: &NarrativeContext, player_prompt: &str) -> Result<String, String> {
        self.chat(ctx, &talk_user(player_prompt)).await
    }

    /// 串流版朝會：逐字 token 透過 `tx` 送出，回傳完整文字。
    pub async fn morning_briefing_stream(
        &self,
        ctx: &NarrativeContext,
        tx: UnboundedSender<String>,
    ) -> Result<String, String> {
        self.chat_stream(ctx, &briefing_user(ctx), tx).await
    }

    pub async fn talk_stream(
        &self,
        ctx: &NarrativeContext,
        player_prompt: &str,
        tx: UnboundedSender<String>,
    ) -> Result<String, String> {
        self.chat_stream(ctx, &talk_user(player_prompt), tx).await
    }

    pub async fn breakdown(&self, ctx: &NarrativeContext) -> Result<String, String> {
        self.chat(ctx, "你的精神剛剛崩潰了。請說出此刻脫口而出的話。")
            .await
    }

    async fn chat(&self, ctx: &NarrativeContext, user_content: &str) -> Result<String, String> {
        let body = json!({
            "model": self.env.chat_model,
            "think": false,
            "stream": false,
            "messages": [
                { "role": "system", "content": build_system_instruction(ctx) },
                { "role": "user", "content": user_content }
            ],
            "options": { "temperature": 0.85, "num_predict": 160 }
        });

        let resp = self
            .client
            .post(format!("{}/api/chat", self.env.ollama_url))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("請求失敗：{e}"))?;

        if !resp.status().is_success() {
            return Err(format!("Ollama HTTP {}", resp.status()));
        }

        let parsed: OllamaChatResponse = resp
            .json()
            .await
            .map_err(|e| format!("解析失敗：{e}"))?;

        let text = parsed
            .message
            .map(|m| m.content.trim().to_string())
            .unwrap_or_default();

        if text.is_empty() {
            return Err("Ollama 回傳空內容".to_string());
        }
        Ok(text)
    }

    /// 串流對話：以 stream=true 讀取 NDJSON，逐 token 經 `tx` 送出，並回傳完整文字。
    async fn chat_stream(
        &self,
        ctx: &NarrativeContext,
        user_content: &str,
        tx: UnboundedSender<String>,
    ) -> Result<String, String> {
        let body = json!({
            "model": self.env.chat_model,
            "think": false,
            "stream": true,
            "messages": [
                { "role": "system", "content": build_system_instruction(ctx) },
                { "role": "user", "content": user_content }
            ],
            "options": { "temperature": 0.85, "num_predict": 200 }
        });

        let mut resp = self
            .client
            .post(format!("{}/api/chat", self.env.ollama_url))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("請求失敗：{e}"))?;

        if !resp.status().is_success() {
            return Err(format!("Ollama HTTP {}", resp.status()));
        }

        let mut full = String::new();
        let mut buf = String::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("串流中斷：{e}"))?
        {
            buf.push_str(&String::from_utf8_lossy(&chunk));
            // Ollama 串流為一行一個 JSON 物件（NDJSON）。
            while let Some(pos) = buf.find('\n') {
                let line: String = buf.drain(..=pos).collect();
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    if let Some(tok) = v
                        .get("message")
                        .and_then(|m| m.get("content"))
                        .and_then(|c| c.as_str())
                    {
                        if !tok.is_empty() {
                            full.push_str(tok);
                            let _ = tx.send(tok.to_string());
                        }
                    }
                }
            }
        }

        if full.trim().is_empty() {
            return Err("Ollama 串流空內容".to_string());
        }
        Ok(full)
    }
}
