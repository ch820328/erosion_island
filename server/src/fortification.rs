//! 工事：資材修理、上限升級（與修繕勞動 `build` 工作分開）。

use crate::config::GameConfig;
use crate::models::GameState;
use crate::resources::CommandResult;

fn fail(msg: &str) -> CommandResult {
    CommandResult {
        ok: false,
        message: msg.to_string(),
        log_lines: None,
        recruited: None,
        agent_id: None,
        tier_up: None,
        grade_up: None,
        grade_up_tier: None,
        job_discovered: None,
        speaker_job: None,
    }
}

/// 工事區「資材修理」：木材、石材各 `base × 2^level`，恢復同值。
pub fn repair_fortification(state: &mut GameState, config: &GameConfig) -> CommandResult {
    let fort = &state.resources.fortification;
    if fort.current >= fort.max {
        return fail("工事已滿，無需資材修理。");
    }
    let unit = fort_repair_unit(config, fort.level);
    if state.resources.wood < unit || state.resources.stone < unit {
        return fail(&format!(
            "資源不足（資材修理需木材、石材各 {:.0}；現有 {:.0}/{:.0}）",
            unit, state.resources.wood, state.resources.stone
        ));
    }
    state.resources.wood -= unit;
    state.resources.stone -= unit;
    state.resources.fortification.repair(unit);
    state.floor_economy();
    let fort = &state.resources.fortification;
    CommandResult {
        ok: true,
        message: format!(
            "資材修理 +{:.0}（木 {:.0}、石 {:.0}），工事 {}/{}",
            unit, unit, unit, fort.current, fort.max
        ),
        log_lines: None,
        recruited: None,
        agent_id: None,
        tier_up: None,
        grade_up: None,
        grade_up_tier: None,
        job_discovered: None,
        speaker_job: None,
    }
}

/// 工事上限升級：四資源各 `base × 2^level`，上限與當前血量翻倍。
pub fn upgrade_fortification(state: &mut GameState, config: &GameConfig) -> CommandResult {
    let level = state.resources.fortification.level;
    let unit = config.economy.fort_upgrade_base_cost * 2f64.powi(level as i32);
    let (food, water, wood, stone) = (
        state.resources.food,
        state.resources.water,
        state.resources.wood,
        state.resources.stone,
    );
    if food < unit || water < unit || wood < unit || stone < unit {
        return fail(&format!(
            "資源不足（工事升級至 Lv.{} 需糧水木石各 {:.0}；現有 {:.0}/{:.0}/{:.0}/{:.0}）",
            level + 1, unit, food, water, wood, stone
        ));
    }
    state.resources.food -= unit;
    state.resources.water -= unit;
    state.resources.wood -= unit;
    state.resources.stone -= unit;
    let fort = &mut state.resources.fortification;
    fort.level += 1;
    fort.max *= 2.0;
    fort.current *= 2.0;
    let (lv, max, current) = (fort.level, fort.max, fort.current);
    state.floor_economy();
    CommandResult {
        ok: true,
        message: format!("工事升級至 Lv.{}！上限 {:.0}、當前 {:.0}", lv, max, current),
        log_lines: None,
        recruited: None,
        agent_id: None,
        tier_up: None,
        grade_up: None,
        grade_up_tier: None,
        job_discovered: None,
        speaker_job: None,
    }
}

/// 資材修理單次：木材、石材各 `base × 2^level`，恢復同值。
pub fn fort_repair_unit(config: &GameConfig, level: u32) -> f64 {
    config.economy.fort_repair_base * 2f64.powi(level as i32)
}

pub fn fort_upgrade_unit_cost(config: &GameConfig, level: u32) -> f64 {
    config.economy.fort_upgrade_base_cost * 2f64.powi(level as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::GameState;

    fn state_with(n: usize) -> GameState {
        let cfg = GameConfig::default();
        let agents: Vec<crate::models::Agent> = (0..n)
            .map(|i| {
                crate::models::Agent::random(
                    format!("a{i}"),
                    format!("夥伴{i}"),
                    crate::models::Gender::Male,
                    &cfg,
                    &mut crate::rng::Rng::new(i as u32),
                )
            })
            .collect();
        GameState::new(agents, &cfg)
    }

    #[test]
    fn repair_costs_wood_stone() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.resources.wood = 50.0;
        s.resources.stone = 50.0;
        let r = repair_fortification(&mut s, &cfg);
        assert!(r.ok);
        assert_eq!(s.resources.wood, 40.0);
        assert_eq!(s.resources.stone, 40.0);
        assert_eq!(s.resources.fortification.current, 10.0);
    }

    #[test]
    fn repair_unit_scales_with_level() {
        let cfg = GameConfig::default();
        assert_eq!(fort_repair_unit(&cfg, 0), 10.0);
        assert_eq!(fort_repair_unit(&cfg, 1), 20.0);
        assert_eq!(fort_repair_unit(&cfg, 2), 40.0);
    }

    #[test]
    fn upgrade_doubles_max_and_costs_resources() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.resources.food = 600.0;
        s.resources.water = 600.0;
        s.resources.wood = 600.0;
        s.resources.stone = 600.0;
        s.resources.fortification.current = 100.0;
        s.resources.fortification.max = 200.0;
        let r = upgrade_fortification(&mut s, &cfg);
        assert!(r.ok);
        assert_eq!(s.resources.fortification.level, 1);
        assert_eq!(s.resources.fortification.max, 400.0);
        assert_eq!(s.resources.fortification.current, 200.0);
        assert_eq!(s.resources.food, 100.0);
    }
}
