//! 關係矩陣（relationship_matrix）：好感度 / 信任度演算法。
//! 數值範圍 -100（深仇）~ +100（生死之交）。指揮者以 `is_commander` 辨識（含舊存檔 `player`）。

use std::collections::HashMap;

pub use crate::models::PROTAGONIST_ID as PLAYER_ID;

#[derive(Clone, Copy, Debug)]
pub enum SocialEvent {
    FedWhenStarving,  // 挨餓時被分配食物 → 對給予者好感↑
    CaughtLying,      // 被抓到欺騙 → 對說謊者信任↓
    SacrificedForMe,  // 有人為己犧牲 → 對犧牲者深度羈絆↑
    WitnessedAbandon, // 目睹某人被拋棄 → 對下令者好感↓
    SharedHardship,   // 共同撐過天災 → 微幅互信↑
}

impl SocialEvent {
    fn delta(&self) -> f64 {
        match self {
            SocialEvent::FedWhenStarving => 18.0,
            SocialEvent::CaughtLying => -30.0,
            SocialEvent::SacrificedForMe => 45.0,
            SocialEvent::WitnessedAbandon => -22.0,
            SocialEvent::SharedHardship => 6.0,
        }
    }
}

const MIN: f64 = -100.0;
const MAX: f64 = 100.0;

#[derive(Clone, Debug, Default)]
pub struct RelationshipMatrix {
    matrix: HashMap<String, HashMap<String, f64>>,
}

impl RelationshipMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, from: &str, to: &str) -> f64 {
        self.matrix
            .get(from)
            .and_then(|row| row.get(to))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn set(&mut self, from: &str, to: &str, value: f64) {
        let v = value.clamp(MIN, MAX);
        self.matrix
            .entry(from.to_string())
            .or_default()
            .insert(to.to_string(), v);
    }

    pub fn adjust(&mut self, from: &str, to: &str, delta: f64) -> f64 {
        let next = (self.get(from, to) + delta).clamp(MIN, MAX);
        self.set(from, to, next);
        next
    }

    /// 套用一個社交事件：`from` 對 `to` 因 `event` 改變觀感。
    pub fn apply_event(&mut self, from: &str, to: &str, event: SocialEvent) -> f64 {
        self.adjust(from, to, event.delta())
    }

    /// 產生某人對他人觀感的文字摘要，供人格 prompt 使用。
    pub fn summary_for(
        &self,
        id: &str,
        name_of: impl Fn(&str) -> String,
        is_commander: impl Fn(&str) -> bool,
    ) -> String {
        let Some(row) = self.matrix.get(id) else {
            return "對眾人尚無明顯情感。".to_string();
        };
        let mut parts: Vec<String> = Vec::new();
        // 排序讓輸出穩定
        let mut items: Vec<(&String, &f64)> = row.iter().collect();
        items.sort_by(|a, b| a.0.cmp(b.0));
        for (to, score) in items {
            if *score == 0.0 {
                continue;
            }
            let who = if is_commander(to) {
                "指揮者".to_string()
            } else {
                name_of(to)
            };
            let sign = if *score > 0.0 { "+" } else { "" };
            parts.push(format!("{}({}{})", who, sign, *score as i64));
        }
        if parts.is_empty() {
            "對眾人尚無明顯情感。".to_string()
        } else {
            parts.join("、")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_zero() {
        let rel = RelationshipMatrix::new();
        assert_eq!(rel.get("a", "b"), 0.0);
    }

    #[test]
    fn feed_up_lie_down() {
        let mut rel = RelationshipMatrix::new();
        rel.apply_event("a3", PLAYER_ID, SocialEvent::FedWhenStarving);
        rel.apply_event("a3", "a1", SocialEvent::CaughtLying);
        assert_eq!(rel.get("a3", PLAYER_ID), 18.0);
        assert_eq!(rel.get("a3", "a1"), -30.0);
    }

    #[test]
    fn clamped() {
        let mut rel = RelationshipMatrix::new();
        rel.adjust("a", "b", 999.0);
        assert_eq!(rel.get("a", "b"), 100.0);
        rel.adjust("a", "b", -9999.0);
        assert_eq!(rel.get("a", "b"), -100.0);
    }

    #[test]
    fn summary_marks_player() {
        let mut rel = RelationshipMatrix::new();
        rel.apply_event("a3", PLAYER_ID, SocialEvent::SacrificedForMe); // +45
        let text = rel.summary_for("a3", |_| "某人".to_string(), |id| id == PLAYER_ID);
        assert!(text.contains("指揮者(+45)"));
    }
}
