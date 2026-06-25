//! 敘事層（與規則層解耦）。規則層只丟結構化 context；
//! 由實作（Mock / Ollama）負責「表演」，產生人格化對白。

pub mod briefing;
pub mod context;
pub mod mock;
pub mod ollama;
pub mod soul_erosion;
pub mod system_instruction;

use tokio::sync::mpsc::UnboundedSender;

pub use context::NarrativeContext;
pub use ollama::{LlmEnv, OllamaNarrator};
pub use soul_erosion::{build_soul_digest, erosion_factor, fuzz_memory, SoulDigest};

/// 統一的敘事入口。Ollama 失敗時自動降級為 Mock。
#[derive(Clone)]
pub enum Narrator {
    Mock,
    Ollama(OllamaNarrator),
}

impl Narrator {
    pub fn from_env() -> Self {
        // 主遊戲伺服器暫不使用 LLM；`narrate` CLI 可改為 Mock 或 Ollama。
        Narrator::Mock
    }

    pub async fn morning_briefing(&self, ctx: &NarrativeContext) -> String {
        match self {
            Narrator::Mock => mock::morning_briefing(ctx),
            Narrator::Ollama(o) => match o.morning_briefing(ctx).await {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[Narrator] Ollama 失敗，降級為 Mock：{e}");
                    mock::morning_briefing(ctx)
                }
            },
        }
    }

    pub async fn talk(&self, ctx: &NarrativeContext, prompt: &str) -> String {
        match self {
            Narrator::Mock => mock::talk(ctx, prompt),
            Narrator::Ollama(o) => match o.talk(ctx, prompt).await {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[Narrator] Ollama 失敗，降級為 Mock：{e}");
                    mock::talk(ctx, prompt)
                }
            },
        }
    }

    pub async fn breakdown(&self, ctx: &NarrativeContext) -> String {
        match self {
            Narrator::Mock => mock::breakdown(ctx),
            Narrator::Ollama(o) => match o.breakdown(ctx).await {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[Narrator] Ollama 失敗，降級為 Mock：{e}");
                    mock::breakdown(ctx)
                }
            },
        }
    }

    /// 串流朝會：逐 token 經 `tx` 送出，回傳完整文字。Mock 則一次送出。
    pub async fn stream_briefing(
        &self,
        ctx: &NarrativeContext,
        tx: UnboundedSender<String>,
    ) -> String {
        match self {
            Narrator::Mock => {
                let s = mock::morning_briefing(ctx);
                let _ = tx.send(s.clone());
                s
            }
            Narrator::Ollama(o) => match o.morning_briefing_stream(ctx, tx.clone()).await {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[Narrator] Ollama 串流失敗，降級為 Mock：{e}");
                    let s = mock::morning_briefing(ctx);
                    let _ = tx.send(s.clone());
                    s
                }
            },
        }
    }

    pub async fn stream_talk(
        &self,
        ctx: &NarrativeContext,
        prompt: &str,
        tx: UnboundedSender<String>,
    ) -> String {
        match self {
            Narrator::Mock => {
                let s = mock::talk(ctx, prompt);
                let _ = tx.send(s.clone());
                s
            }
            Narrator::Ollama(o) => match o.talk_stream(ctx, prompt, tx.clone()).await {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[Narrator] Ollama 串流失敗，降級為 Mock：{e}");
                    let s = mock::talk(ctx, prompt);
                    let _ = tx.send(s.clone());
                    s
                }
            },
        }
    }
}
