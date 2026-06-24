//! 靈魂磨損系統（Erosion System），兩層：
//!   • apply_strain       — 單局慢性磨損（扣精神，可即時觸發崩潰）
//!   • apply_loop_erosion — 跨局大磨損（永久扣能力上限）

use crate::config::GameConfig;
use crate::models::{Agent, MentalState};
use crate::stats::Stats;

#[derive(Clone, Copy, Debug)]
pub enum StrainEvent {
    DisasterInjury,
    Starvation,
    WitnessDeath,
    Abandoned,
}

impl StrainEvent {
    fn amount(self, config: &GameConfig) -> f64 {
        match self {
            StrainEvent::DisasterInjury => config.erosion.strain_disaster_injury,
            StrainEvent::Starvation => config.erosion.strain_starvation,
            StrainEvent::WitnessDeath => config.erosion.strain_witness_death,
            StrainEvent::Abandoned => config.erosion.strain_abandoned,
        }
    }
}

/// 套用一次局內創傷事件，回傳是否「在此刻觸發崩潰」。
pub fn apply_strain(agent: &mut Agent, event: StrainEvent, config: &GameConfig) -> bool {
    if !agent.alive {
        return false;
    }
    let was_broken = matches!(agent.mental_state, MentalState::Broken);
    agent.mental = (agent.mental - event.amount(config)).max(0.0);
    agent.stress = (agent.stress + event.amount(config) * 0.5).min(100.0);
    agent.sync_mental_state(config);

    let was_functional = !matches!(agent.mental_state, MentalState::Broken);

    if agent.mental < config.erosion.breakdown_threshold && was_functional {
        agent.mental_state = if agent.loop_count >= 3 {
            MentalState::Broken
        } else {
            MentalState::Paranoid
        };
    }

    let now_broken = matches!(agent.mental_state, MentalState::Broken);
    if now_broken && !was_broken {
        agent.force_rest(config);
    }

    now_broken && !was_broken
        || (agent.mental < config.erosion.breakdown_threshold
            && was_functional
            && !matches!(agent.mental_state, MentalState::Broken))
}

/// 局結束時對「參與過本局的 AI」永久套用跨局大磨損，並重置為下一局起點。
pub fn apply_loop_erosion(agent: &mut Agent, config: &GameConfig) {
    let decay = 1.0 - config.erosion.loop_decay;
    agent.loop_count += 1;
    agent.max_hp *= decay;
    agent.max_stats = decay_stats(agent.max_stats, decay, config.character.stat_cap);
    agent.stats = cap_stats_to(agent.stats, agent.max_stats);

    agent.hp = agent.max_hp;
    agent.alive = true;

    agent.mental = (100.0 - 8.0 * agent.loop_count as f64).max(20.0);
    agent.stress = (agent.stress * 0.5).max(0.0);
    agent.mental_state = MentalState::Stable;
    agent.days_starving = 0;
    agent.days_thirsty = 0;
    agent.worked_today = false;
    agent.rested_today = false;
}

fn decay_stats(stats: Stats, decay: f64, cap: u8) -> Stats {
    let d = |v: u8| ((v as f64 * decay).floor() as u8).max(1).min(cap);
    Stats {
        str: d(stats.str),
        agi: d(stats.agi),
        wis: d(stats.wis),
        sta: d(stats.sta),
        luk: d(stats.luk),
    }
}

fn cap_stats_to(stats: Stats, max: Stats) -> Stats {
    Stats {
        str: stats.str.min(max.str),
        agi: stats.agi.min(max.agi),
        wis: stats.wis.min(max.wis),
        sta: stats.sta.min(max.sta),
        luk: stats.luk.min(max.luk),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Gender;
    use crate::profession::BaseLine;
    use crate::rng::Rng;

    fn agent() -> Agent {
        Agent::with_job(
            "x",
            "測試員",
            Gender::Male,
            BaseLine::Apprentice,
            0,
            &GameConfig::default(),
            &mut Rng::new(1),
        )
    }

    #[test]
    fn loop_erosion_reduces_caps() {
        let cfg = GameConfig::default();
        let mut a = agent();
        let hp_before = a.max_hp;
        apply_loop_erosion(&mut a, &cfg);
        assert_eq!(a.loop_count, 1);
        assert!(a.max_hp < hp_before);
        assert!((a.hp - a.max_hp).abs() < 1e-6);
    }

    #[test]
    fn strain_triggers_breakdown() {
        let cfg = GameConfig::default();
        let mut a = agent();
        a.mental = 40.0;
        let broke = apply_strain(&mut a, StrainEvent::DisasterInjury, &cfg);
        assert!(broke);
        assert!(matches!(
            a.mental_state,
            MentalState::Broken | MentalState::Paranoid
        ));
    }

    #[test]
    fn high_loop_breaks_into_broken() {
        let cfg = GameConfig::default();
        let mut a = agent();
        a.mental = 35.0;
        a.loop_count = 5;
        let broke = apply_strain(&mut a, StrainEvent::WitnessDeath, &cfg);
        assert!(broke);
        assert!(a.rested_today);
        assert!(!a.worked_today);
        assert!(a.mental > 35.0 - 25.0);
    }

    #[test]
    fn broken_cannot_predict() {
        use crate::models::DisasterType;
        let mut a = agent();
        a.mental_state = MentalState::Broken;
        assert!(!a.can_predict(DisasterType::Tornado));
        assert_eq!(a.prediction_reliability(), 0.0);
    }
}
