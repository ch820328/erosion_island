//! 可重現的偽隨機數產生器（mulberry32）。
//!
//! ## 幸運參考（基準 luk = 10 → mult = 1.0）
//!
//! | 幸運 | mult | 好事件機率 | 壞事件機率 | 區間偏向 |
//! |------|------|-----------|-----------|---------|
//! | 0    | 0.5  | base × 0.5 | base × 1.5 | 偏向低值 |
//! | 10   | 1.0  | base × 1.0 | base × 1.0 | 均勻     |
//! | 20   | 1.5  | base × 1.5 | base × 0.5 | 偏向高值 |
//!
//! - **好事件**（河流、礦坑、道具、資源、工作產量）：`base × mult`，上限 100%
//! - **壞事件**（一無所獲、受傷觸發）：`base × (2 − mult)`
//! - **區間數量**（1～5 等）：`biased_float` / `biased_int`，luk 越高越靠近 max
//!
//! **不套用幸運**：徵召「遇到人」機率、NPC 五維隨機、每日 SP 恢復、
//! 自行升階／升等（per-tier 機率）、野外遭遇（徵人／悟職）。
//! **僅 NPC 天生職業階級** 參考探索者幸運（見 `profession::roll_recruit_job`）。

#[derive(Clone, Debug)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn state(&self) -> u32 {
        self.state
    }

    pub fn from_state(state: u32) -> Self {
        Self { state }
    }

    /// 幸運倍率：1 + (luk − 10) / 20
    pub fn luck_multiplier(luk: u8) -> f64 {
        1.0 + (luk as f64 - 10.0) / 20.0
    }

    /// 好事件有效機率（徵召、發現、資源、道具等）
    pub fn luck_good_chance(base: f64, luk: u8) -> f64 {
        (base * Self::luck_multiplier(luk)).clamp(0.0, 1.0)
    }

    /// 壞事件有效機率（一無所獲、受傷）
    pub fn luck_bad_chance(base: f64, luk: u8) -> f64 {
        (base * (2.0 - Self::luck_multiplier(luk))).clamp(0.0, 1.0)
    }

    /// [0, 1)
    pub fn next_f64(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(1 | t);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t));
        let r = (t ^ (t >> 14)) as f64;
        r / 4_294_967_296.0
    }

    pub fn roll_luck_good(&mut self, base: f64, luk: u8) -> bool {
        self.next_f64() < Self::luck_good_chance(base, luk)
    }

    pub fn roll_luck_bad(&mut self, base: f64, luk: u8) -> bool {
        self.next_f64() < Self::luck_bad_chance(base, luk)
    }

    /// 含頭含尾的整數 [min, max]。
    pub fn int(&mut self, min: i64, max: i64) -> i64 {
        min + (self.next_f64() * ((max - min + 1) as f64)).floor() as i64
    }

    /// 連續區間 [min, max)。
    pub fn float(&mut self, min: f64, max: f64) -> f64 {
        min + self.next_f64() * (max - min)
    }

    /// 幸運 10 為基準；越高越偏向 max，越低越偏向 min。
    pub fn biased_float(&mut self, min: f64, max: f64, luk: u8) -> f64 {
        let power = (1.0 - (luk as f64 - 10.0) / 20.0).clamp(0.25, 4.0);
        let t = self.next_f64().powf(power);
        min + t * (max - min)
    }

    /// 含頭含尾整數，套用幸運偏向（最少 min）。
    pub fn biased_int(&mut self, min: i64, max: i64, luk: u8) -> i64 {
        self.biased_float(min as f64, max as f64 + 0.999, luk)
            .floor()
            .clamp(min as f64, max as f64) as i64
    }

    pub fn choice<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        assert!(!items.is_empty(), "choice() 不可用於空陣列");
        let idx = self.int(0, (items.len() - 1) as i64) as usize;
        &items[idx]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reproducible_with_seed() {
        let mut a = Rng::new(999);
        let mut b = Rng::new(999);
        for _ in 0..50 {
            assert_eq!(a.next_f64(), b.next_f64());
        }
    }

    #[test]
    fn int_in_range() {
        let mut r = Rng::new(1);
        for _ in 0..1000 {
            let v = r.int(3, 7);
            assert!((3..=7).contains(&v));
        }
    }

    #[test]
    fn luck_multiplier_reference() {
        assert!((Rng::luck_multiplier(0) - 0.5).abs() < 1e-9);
        assert!((Rng::luck_multiplier(10) - 1.0).abs() < 1e-9);
        assert!((Rng::luck_multiplier(20) - 1.5).abs() < 1e-9);
    }

    #[test]
    fn luck_good_bad_at_reference_points() {
        let base = 0.10;
        assert!((Rng::luck_good_chance(base, 0) - 0.05).abs() < 1e-9);
        assert!((Rng::luck_good_chance(base, 10) - 0.10).abs() < 1e-9);
        assert!((Rng::luck_good_chance(base, 20) - 0.15).abs() < 1e-9);
        assert!((Rng::luck_bad_chance(base, 0) - 0.15).abs() < 1e-9);
        assert!((Rng::luck_bad_chance(base, 10) - 0.10).abs() < 1e-9);
        assert!((Rng::luck_bad_chance(base, 20) - 0.05).abs() < 1e-9);
    }
}
