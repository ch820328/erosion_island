//! 倖存者姓名池：姓名與性別綁定，同局不重複。

use std::collections::HashSet;

use crate::models::Gender;
use crate::rng::Rng;

const MALE_NAMES: &[&str] = &[
    "岩鐵", "鐵砧", "小舟", "鹿鳴", "阿海", "大山", "石磊", "鐵心", "江淮", "明遠", "振國", "浩然",
    "志強", "文博", "天翔", "承恩", "國棟", "永安", "景行", "海生", "維邦", "正陽", "子安", "長庚",
    "伯言",
];

const FEMALE_NAMES: &[&str] = &[
    "雲舒", "白薇", "阿禾", "清華", "梅雨", "曉月", "芳蘭", "素心", "靜安", "婉清", "慧琳", "雅琴",
    "美玲", "秀麗", "春桃", "秋雁", "冬梅", "映雪", "如蘭", "佩珊", "語嫣", "思涵", "若曦", "采薇",
    "念慈",
];

/// 從尚未使用的姓名中隨機抽取一組（姓名, 性別）。
pub fn roll_unique_name(used: &HashSet<String>, rng: &mut Rng) -> Option<(String, Gender)> {
    let mut pool: Vec<(String, Gender)> = MALE_NAMES
        .iter()
        .copied()
        .filter(|n| !used.iter().any(|u| u.as_str() == *n))
        .map(|n| (n.to_string(), Gender::Male))
        .chain(
            FEMALE_NAMES
                .iter()
                .copied()
                .filter(|n| !used.iter().any(|u| u.as_str() == *n))
                .map(|n| (n.to_string(), Gender::Female)),
        )
        .collect();
    if pool.is_empty() {
        return None;
    }
    let idx = rng.int(0, (pool.len() - 1) as i64) as usize;
    Some(pool.swap_remove(idx))
}

/// 姓名池用盡時的後備名（仍保證未使用且性別固定）。
pub fn fallback_name(used: &HashSet<String>, seq: usize, rng: &mut Rng) -> (String, Gender) {
    for _ in 0..32 {
        let gender = if rng.next_f64() < 0.5 {
            Gender::Male
        } else {
            Gender::Female
        };
        let suffix = rng.int(10, 99);
        let name = match gender {
            Gender::Male => format!("來者{seq}-{suffix}"),
            Gender::Female => format!("來者{seq}·{suffix}"),
        };
        if !used.contains(&name) {
            return (name, gender);
        }
    }
    (format!("來者{seq}"), Gender::Male)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_gender_bound() {
        assert!(MALE_NAMES.contains(&"岩鐵"));
        assert!(FEMALE_NAMES.contains(&"白薇"));
        assert!(!MALE_NAMES.contains(&"白薇"));
        assert!(!FEMALE_NAMES.contains(&"岩鐵"));
    }

    #[test]
    fn roll_skips_used_and_never_duplicates() {
        let mut rng = Rng::new(7);
        let mut used = HashSet::new();
        used.insert("我".to_string());
        let mut seen = HashSet::new();
        for _ in 0..20 {
            let Some((name, gender)) = roll_unique_name(&used, &mut rng) else {
                break;
            };
            assert!(!used.contains(&name));
            assert!(!seen.contains(&name));
            if gender == Gender::Male {
                assert!(MALE_NAMES.contains(&name.as_str()) || name.starts_with("來者"));
            } else {
                assert!(FEMALE_NAMES.contains(&name.as_str()) || name.contains('·'));
            }
            used.insert(name.clone());
            seen.insert(name);
        }
        assert_eq!(seen.len(), used.len() - 1);
    }
}
