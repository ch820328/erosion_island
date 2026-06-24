//! 記憶庫（單局內）。記錄 AI 經歷的關鍵事件，附帶情緒權重；
//! Loop 重置時由 soul_erosion 抽取 top-k 形成跨局潛意識。

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    WitnessDeath,
    Betrayed,
    SacrificedFor,
    FedWhenStarving,
    Starved,
    Injured,
    Abandoned,
    SurvivedDisaster,
}

impl MemoryKind {
    /// 各事件的基礎情緒權重（越高越刻骨銘心，top-k 優先保留）。
    pub fn base_weight(&self) -> f64 {
        match self {
            MemoryKind::WitnessDeath => 100.0,
            MemoryKind::SacrificedFor => 95.0,
            MemoryKind::Betrayed => 80.0,
            MemoryKind::Abandoned => 75.0,
            MemoryKind::Starved => 50.0,
            MemoryKind::Injured => 45.0,
            MemoryKind::FedWhenStarving => 40.0,
            MemoryKind::SurvivedDisaster => 20.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub day: i64,
    pub loop_index: i64,
    pub kind: MemoryKind,
    pub text: String,
    pub weight: f64,
    pub subject_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MemoryLog {
    entries: Vec<MemoryEntry>,
}

impl MemoryLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, kind: MemoryKind, day: i64, loop_index: i64, text: impl Into<String>) {
        self.record_full(kind, day, loop_index, text, None, None);
    }

    pub fn record_full(
        &mut self,
        kind: MemoryKind,
        day: i64,
        loop_index: i64,
        text: impl Into<String>,
        subject_id: Option<String>,
        weight: Option<f64>,
    ) {
        self.entries.push(MemoryEntry {
            day,
            loop_index,
            kind,
            text: text.into(),
            weight: weight.unwrap_or_else(|| kind.base_weight()),
            subject_id,
        });
    }

    pub fn all(&self) -> &[MemoryEntry] {
        &self.entries
    }

    /// 取最關鍵的 k 筆：先依情緒權重，同權重再依較晚發生（記憶猶新）。
    pub fn top_k(&self, k: usize) -> Vec<MemoryEntry> {
        let mut sorted = self.entries.clone();
        sorted.sort_by(|a, b| {
            b.weight
                .partial_cmp(&a.weight)
                .unwrap()
                .then(b.day.cmp(&a.day))
        });
        sorted.truncate(k);
        sorted
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_k_orders_by_weight_then_recency() {
        let mut log = MemoryLog::new();
        log.record(MemoryKind::SurvivedDisaster, 5, 0, "a"); // 20
        log.record(MemoryKind::WitnessDeath, 10, 0, "b"); // 100
        log.record(MemoryKind::Injured, 8, 0, "c"); // 45
        log.record(MemoryKind::Injured, 20, 0, "d"); // 45, 較晚
        let top = log.top_k(3);
        assert_eq!(top[0].text, "b");
        assert_eq!(top[1].text, "d");
        assert_eq!(top[2].text, "c");
    }

    #[test]
    fn clear_resets_size() {
        let mut log = MemoryLog::new();
        log.record(MemoryKind::Starved, 1, 0, "x");
        assert_eq!(log.size(), 1);
        log.clear();
        assert_eq!(log.size(), 0);
    }

    #[test]
    fn weight_override() {
        let mut log = MemoryLog::new();
        log.record_full(MemoryKind::SurvivedDisaster, 1, 0, "x", None, Some(999.0));
        assert_eq!(log.top_k(1)[0].weight, 999.0);
    }
}
