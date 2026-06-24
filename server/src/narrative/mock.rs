//! 離線/測試用敘事實作。完全不連網，依精神狀態回傳樣板對白，可重現。
//! 也是 OllamaNarrator 連線失敗時的降級後援。

use crate::models::MentalState;
use crate::narrative::context::NarrativeContext;

pub fn morning_briefing(ctx: &NarrativeContext) -> String {
    if ctx.mental_state == MentalState::Broken {
        return format!("（{}盯著遠方傻笑）……早安？今天天氣真好啊，嘿嘿。", ctx.name);
    }
    if let Some(first) = ctx.omens.first() {
        return format!("（{}）我注意到了：{}", ctx.name, first);
    }
    format!("（{}）目前一切平靜，趁現在多做準備吧。", ctx.name)
}

pub fn talk(ctx: &NarrativeContext, player_prompt: &str) -> String {
    if ctx.mental_state == MentalState::Paranoid {
        return format!("（{}瞇起眼）你問這個做什麼？你是不是又在打什麼算盤？", ctx.name);
    }
    format!("（{}）關於「{}」——我盡力而為。", ctx.name, player_prompt)
}

pub fn breakdown(ctx: &NarrativeContext) -> String {
    if ctx.mental_state == MentalState::Broken {
        format!("（{}）氣壓計……在笑……它在對我笑……", ctx.name)
    } else {
        format!("（{}）別過來！我知道你們想對我做什麼！", ctx.name)
    }
}
