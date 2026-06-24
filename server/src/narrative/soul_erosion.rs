//! 跨循環靈魂侵蝕摘要（soul_erosion_digest）。
//! Loop 重置時：取上一局 top-k 關鍵記憶 → 依 loop_count 套用 erosion 權重模糊化
//! → 組成「潛意識 Prompt」，讓 AI 帶著創傷/羈絆醒來，卻說不清為什麼。

use crate::memory::{MemoryEntry, MemoryKind, MemoryLog};

/// 侵蝕強度 0~1：撐越多局，記憶越模糊（每局 +0.18，封頂 0.9）。
pub fn erosion_factor(loop_count: i64) -> f64 {
    (0.18 * loop_count as f64).min(0.9)
}

fn emotional_echo(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::WitnessDeath => "有人在我眼前消失了，那畫面我忘不掉……",
        MemoryKind::SacrificedFor => "有人為我擋下了什麼，我欠著一條命。",
        MemoryKind::Betrayed => "我不該再相信任何人的。",
        MemoryKind::Abandoned => "我被丟下了……是嗎？還是我記錯了？",
        MemoryKind::Starved => "那種餓到發抖的感覺，又回來了。",
        MemoryKind::Injured => "舊傷在隱隱作痛，雖然這具身體是新的。",
        MemoryKind::FedWhenStarving => "曾經有人在我最餓的時候，遞給我食物。",
        MemoryKind::SurvivedDisaster => "我們撐過了什麼……我記得風聲。",
    }
}

/// 把一筆清晰記憶依侵蝕強度模糊化。
pub fn fuzz_memory(entry: &MemoryEntry, factor: f64) -> String {
    if factor < 0.35 {
        // 輕度侵蝕：保留原文。
        return entry.text.clone();
    }
    if factor < 0.7 {
        // 中度：去除具體日期，僅留事件與情緒。
        let stripped = strip_days(&entry.text);
        return format!("（模糊的記憶）{}", stripped);
    }
    // 重度：只剩情緒殘響。
    emotional_echo(entry.kind).to_string()
}

/// 將「第 N 天」替換為「某一天」。
fn strip_days(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '第' {
            // 嘗試吃掉 第\s*\d+\s*天
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let digit_start = j;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            let has_digits = j > digit_start;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if has_digits && j < chars.len() && chars[j] == '天' {
                out.push_str("某一天");
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[derive(Clone, Debug)]
pub struct SoulDigest {
    pub loop_count: i64,
    pub factor: f64,
    pub lines: Vec<String>,
    pub text: String,
}

pub fn build_soul_digest(memory: &MemoryLog, loop_count: i64, k: usize) -> SoulDigest {
    let factor = erosion_factor(loop_count);
    let lines: Vec<String> = memory
        .top_k(k)
        .iter()
        .map(|e| fuzz_memory(e, factor))
        .collect();
    let text = if lines.is_empty() {
        "（你對之前的輪迴幾乎沒有印象，只有一種說不出的疲憊。）".to_string()
    } else {
        lines
            .iter()
            .map(|l| format!("· {}", l))
            .collect::<Vec<_>>()
            .join("\n")
    };
    SoulDigest {
        loop_count,
        factor,
        lines,
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factor_rises_and_caps() {
        assert_eq!(erosion_factor(0), 0.0);
        assert!((erosion_factor(2) - 0.36).abs() < 1e-9);
        assert_eq!(erosion_factor(100), 0.9);
    }

    #[test]
    fn light_keeps_text_heavy_only_echo() {
        let e = MemoryEntry {
            day: 12,
            loop_index: 0,
            kind: MemoryKind::WitnessDeath,
            text: "第 12 天，親眼看著阿明死去。".to_string(),
            weight: 100.0,
            subject_id: None,
        };
        assert_eq!(fuzz_memory(&e, 0.1), e.text);
        let heavy = fuzz_memory(&e, 0.85);
        assert_ne!(heavy, e.text);
        assert!(!heavy.contains("阿明"));
    }

    #[test]
    fn mid_strips_day() {
        let e = MemoryEntry {
            day: 12,
            loop_index: 0,
            kind: MemoryKind::Injured,
            text: "第 12 天，在龍捲風中受重傷。".to_string(),
            weight: 45.0,
            subject_id: None,
        };
        let mid = fuzz_memory(&e, 0.5);
        assert!(mid.contains("某一天"));
        assert!(!mid.contains("第 12 天"));
    }

    #[test]
    fn empty_memory_digest() {
        let d = build_soul_digest(&MemoryLog::new(), 3, 3);
        assert!(d.text.contains("幾乎沒有印象"));
        assert!(d.lines.is_empty());
    }

    #[test]
    fn digest_takes_top_k() {
        let mut log = MemoryLog::new();
        log.record(MemoryKind::WitnessDeath, 1, 0, "a");
        log.record(MemoryKind::Betrayed, 2, 0, "b");
        log.record(MemoryKind::Injured, 3, 0, "c");
        log.record(MemoryKind::Starved, 4, 0, "d");
        let d = build_soul_digest(&log, 0, 2);
        assert_eq!(d.lines.len(), 2);
    }
}
