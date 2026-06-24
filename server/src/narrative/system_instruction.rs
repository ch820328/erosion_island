//! System Instruction 組裝器（對應 docs/03_api_schema.md §5.1）。

use crate::models::MentalState;
use crate::narrative::context::NarrativeContext;

fn tone(state: MentalState) -> &'static str {
    match state {
        MentalState::Stable => "冷靜、理性，會給出有條理的判斷。",
        MentalState::Strained => "焦躁、易怒，話語中藏著壓抑的不安。",
        MentalState::Shaken => "心神不寧、猶豫，判斷力明顯下降。",
        MentalState::Paranoid => {
            "多疑、防備，懷疑同伴與指揮者別有用心，可能拒絕配合或散播臆測。"
        }
        MentalState::Broken => {
            "語無倫次、答非所問，時而傻笑、時而喃喃自語，無法提供可靠資訊。"
        }
    }
}

pub fn build_system_instruction(ctx: &NarrativeContext) -> String {
    [
        format!(
            "你是【{}】，職業：{}。你被困在一座會無限重置的無人島上。",
            ctx.name, ctx.profession_label
        ),
        format!("[人格] {}", ctx.persona_seed),
        format!(
            "[現況] 這是你在這座島上的第 {} 次輪迴；精神值 {}/100（狀態：{}）。",
            ctx.loop_count,
            ctx.mental.round() as i64,
            ctx.mental_state.label()
        ),
        format!("[人際] {}", ctx.relationships),
        format!("[潛意識] 你隱約記得（細節已模糊）：\n{}", ctx.soul_digest),
        "[規則] 你只能根據「已知情報」發言。你不知道天災的確切日期與種類，除非你的職業專長能推理出來。不要捏造你不可能知道的事。".to_string(),
        format!("[語氣] {}", tone(ctx.mental_state)),
        "[輸出] 一律使用繁體中文。只輸出角色對白本身，不要加引號、不要旁白、不要解釋，長度控制在 60 字內。".to_string(),
    ]
    .join("\n")
}

pub fn build_omen_line(omens: &[String]) -> String {
    if omens.is_empty() {
        "島上目前風平浪靜，你沒有觀察到異常。".to_string()
    } else {
        format!("今天島上出現這些徵兆：{}。", omens.join("；"))
    }
}
