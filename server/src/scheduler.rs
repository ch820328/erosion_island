//! 天災排程器（Disaster Scheduler）。
//! 每個 28 天週期內，秘密隨機抽一天作為災難日；一次排完整年 13 週期 + 第 365 天終焉火山。

use crate::config::GameConfig;
use crate::models::{DisasterPlan, DisasterType};
use crate::rng::Rng;

const EARLY: &[DisasterType] = &[DisasterType::HeavyRain, DisasterType::AcidRain];
const MID: &[DisasterType] = &[
    DisasterType::Tornado,
    DisasterType::Earthquake,
    DisasterType::ToxicFog,
];
const LATE: &[DisasterType] = &[
    DisasterType::Wildfire,
    DisasterType::Landslide,
    DisasterType::Tornado,
];

/// 各週期可選的天災池（難度隨週期遞增：單一 → 複合）。
fn disaster_pool(cycle: i64) -> Vec<DisasterType> {
    if cycle <= 3 {
        EARLY.to_vec()
    } else if cycle <= 7 {
        MID.to_vec()
    } else {
        let mut v = LATE.to_vec();
        v.extend_from_slice(MID);
        v
    }
}

pub struct DisasterScheduler<'a> {
    config: &'a GameConfig,
}

impl<'a> DisasterScheduler<'a> {
    pub fn new(config: &'a GameConfig) -> Self {
        Self { config }
    }

    /// 為單一週期抽選隱藏天災日與類型。
    /// 天災日範圍 [start + early_buffer, end]，即週期最前面 early_buffer 天保證安全。
    pub fn schedule_cycle(&self, cycle: i64, rng: &mut Rng) -> DisasterPlan {
        let cfg = &self.config.disaster;
        let (start, end) = self.config.cycle_bounds(cycle);
        let earliest = start + cfg.early_buffer;
        let disaster_day = rng.int(earliest, end);
        let pool = disaster_pool(cycle);
        let disaster_type = *rng.choice(&pool);

        let raw_lead = rng.int(cfg.omen_lead_min, cfg.omen_lead_max);
        // 前兆不應早於該週期開始（避免跨週期洩題）。
        let omen_lead = raw_lead.min(disaster_day - start).max(0);

        DisasterPlan {
            cycle,
            disaster_day,
            disaster_type,
            omen_lead,
            triggered: false,
        }
    }

    /// 一次排完整年 13 週期 + 第 365 天終焉火山。
    pub fn build_year_schedule(&self, rng: &mut Rng) -> Vec<DisasterPlan> {
        let cycles = self.config.disaster.cycles;
        let mut schedule: Vec<DisasterPlan> = (1..=cycles)
            .map(|c| self.schedule_cycle(c, rng))
            .collect();
        schedule.push(DisasterPlan {
            cycle: cycles + 1,
            disaster_day: self.config.volcano_day(),
            disaster_type: DisasterType::Volcano,
            omen_lead: 0, // 火山無前兆、無法防禦
            triggered: false,
        });
        schedule
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_schedule_has_cycles_plus_volcano() {
        let cfg = GameConfig::default();
        let mut rng = Rng::new(0);
        let sched = DisasterScheduler::new(&cfg).build_year_schedule(&mut rng);
        assert_eq!(sched.len() as i64, cfg.disaster.cycles + 1);
        let last = sched.last().unwrap();
        assert_eq!(last.disaster_type, DisasterType::Volcano);
        assert_eq!(last.disaster_day, 365);
    }

    #[test]
    fn disaster_day_respects_buffer_and_bounds() {
        let cfg = GameConfig::default();
        let mut rng = Rng::new(123);
        let sched = DisasterScheduler::new(&cfg).build_year_schedule(&mut rng);
        for plan in &sched {
            if plan.disaster_type == DisasterType::Volcano {
                continue;
            }
            let (start, end) = cfg.cycle_bounds(plan.cycle);
            assert!(plan.disaster_day >= start + cfg.disaster.early_buffer);
            assert!(plan.disaster_day <= end);
        }
    }

    #[test]
    fn omen_window_within_cycle() {
        let cfg = GameConfig::default();
        let mut rng = Rng::new(7);
        let sched = DisasterScheduler::new(&cfg).build_year_schedule(&mut rng);
        for plan in &sched {
            if plan.disaster_type == DisasterType::Volcano || plan.omen_lead == 0 {
                continue;
            }
            let (start, _) = cfg.cycle_bounds(plan.cycle);
            assert!(plan.disaster_day - plan.omen_lead >= start);
        }
    }

    #[test]
    fn reproducible_with_seed() {
        let cfg = GameConfig::default();
        let a = DisasterScheduler::new(&cfg).build_year_schedule(&mut Rng::new(999));
        let b = DisasterScheduler::new(&cfg).build_year_schedule(&mut Rng::new(999));
        let key = |s: &[DisasterPlan]| {
            s.iter()
                .map(|p| (p.disaster_day, p.disaster_type))
                .collect::<Vec<_>>()
        };
        assert_eq!(key(&a), key(&b));
    }
}
