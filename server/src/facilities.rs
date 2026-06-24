//! 設施建造、生活技能升級（docs/05 §4、§11）。

use serde::{Deserialize, Serialize};

use crate::config::GameConfig;
use crate::models::{GameState, MineShaft};
use crate::resources::CommandResult;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct BuildCost {
    pub wood: f64,
    pub stone: f64,
}

/// 第 N+1 座同類設施耗材 = 基礎 × (1 + scale × 已有數量)
pub fn scaled_build_cost(base_wood: f64, base_stone: f64, existing: u32, scale: f64) -> BuildCost {
    let mul = 1.0 + scale * existing as f64;
    BuildCost {
        wood: base_wood * mul,
        stone: base_stone * mul,
    }
}

pub fn facility_count(state: &GameState, kind: FacilityKind) -> u32 {
    match kind {
        FacilityKind::Reservoir => state.facilities.reservoirs,
        FacilityKind::MineShaft => state.mine_shafts.len() as u32,
        FacilityKind::Sawmill => state.facilities.sawmills,
        FacilityKind::Farm => state.facilities.farms,
        FacilityKind::Greenhouse => state.facilities.greenhouses,
        FacilityKind::TcmClinic => state.facilities.tcm_clinics,
    }
}

pub fn facility_base_cost(config: &GameConfig, kind: FacilityKind) -> BuildCost {
    let e = &config.economy;
    match kind {
        FacilityKind::Reservoir => BuildCost {
            wood: e.reservoir_wood_cost,
            stone: e.reservoir_stone_cost,
        },
        FacilityKind::MineShaft => BuildCost {
            wood: e.mine_shaft_wood_cost,
            stone: e.mine_shaft_stone_cost,
        },
        FacilityKind::Sawmill => BuildCost {
            wood: e.sawmill_wood_cost,
            stone: 0.0,
        },
        FacilityKind::Farm => BuildCost {
            wood: e.farm_wood_cost,
            stone: e.farm_stone_cost,
        },
        FacilityKind::Greenhouse => BuildCost {
            wood: e.greenhouse_wood_cost,
            stone: e.greenhouse_stone_cost,
        },
        FacilityKind::TcmClinic => BuildCost {
            wood: e.tcm_clinic_wood_cost,
            stone: e.tcm_clinic_stone_cost,
        },
    }
}

pub fn facility_build_cost(state: &GameState, config: &GameConfig, kind: FacilityKind) -> BuildCost {
    let base = facility_base_cost(config, kind);
    scaled_build_cost(
        base.wood,
        base.stone,
        facility_count(state, kind),
        config.economy.facility_cost_scale_per_build,
    )
}

pub fn facility_buildable(state: &GameState, kind: FacilityKind) -> bool {
    match kind {
        FacilityKind::Reservoir => state.facilities.reservoirs < state.exploration.rivers_unlocked,
        FacilityKind::MineShaft => {
            (state.mine_shafts.len() as u32) < state.exploration.mines_unlocked
        }
        FacilityKind::Sawmill | FacilityKind::Farm | FacilityKind::Greenhouse | FacilityKind::TcmClinic => {
            true
        }
    }
}

pub fn all_facility_build_costs(state: &GameState, config: &GameConfig) -> Vec<(FacilityKind, BuildCost)> {
    [
        FacilityKind::Reservoir,
        FacilityKind::MineShaft,
        FacilityKind::Sawmill,
        FacilityKind::Farm,
        FacilityKind::Greenhouse,
        FacilityKind::TcmClinic,
    ]
    .into_iter()
    .map(|k| (k, facility_build_cost(state, config, k)))
    .collect()
}

fn can_afford(state: &GameState, cost: &BuildCost) -> bool {
    state.resources.wood.floor() >= cost.wood && state.resources.stone.floor() >= cost.stone
}

fn pay_cost(state: &mut GameState, cost: &BuildCost) {
    state.resources.wood -= cost.wood;
    state.resources.stone -= cost.stone;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacilityKind {
    Reservoir,
    MineShaft,
    Sawmill,
    Farm,
    Greenhouse,
    TcmClinic,
}

impl FacilityKind {
    pub fn label(&self) -> &'static str {
        match self {
            FacilityKind::Reservoir => "水庫",
            FacilityKind::MineShaft => "礦井",
            FacilityKind::Sawmill => "伐木機",
            FacilityKind::Farm => "農田",
            FacilityKind::Greenhouse => "培養間",
            FacilityKind::TcmClinic => "中醫診所",
        }
    }
}

pub fn build_facility(
    state: &mut GameState,
    config: &GameConfig,
    agent_id: &str,
    kind: FacilityKind,
) -> CommandResult {
    let Some(idx) = state.agents.iter().position(|a| a.id == agent_id && a.alive) else {
        return fail("找不到該夥伴。");
    };
    if !state.agents[idx].is_protagonist {
        return fail("只有主角能建造營地設施。");
    }
    if !state.agents[idx].can_work() {
        return fail("無法工作。");
    }
    if state.agents[idx].sp == 0 {
        return fail("SP 不足。");
    }
    if state.agents[idx].rested_today {
        return fail("今日已休整，無法工作。");
    }
    if !state.agents[idx].is_protagonist
        && state.agents[idx].job.line == Some(crate::profession::BaseLine::Medical)
    {
        return fail("醫療系不能建造生活設施。");
    }

    let name = state.agents[idx].name.clone();
    let e = &config.economy;

    let result = match kind {
        FacilityKind::Reservoir => {
            if state.facilities.reservoirs >= state.exploration.rivers_unlocked {
                return fail("沒有未建水庫的河流（需先探索）。");
            }
            let cost = facility_build_cost(state, config, kind);
            if !can_afford(state, &cost) {
                return fail(&format!(
                    "木材不足（需 {:.0} 木）",
                    cost.wood
                ));
            }
            pay_cost(state, &cost);
            state.facilities.reservoirs += 1;
            consume_work(state, idx);
            ok(&format!(
                "【{}】建成水庫，每日被動產水 +{:.0}",
                name, e.passive_water_per_reservoir
            ))
        }
        FacilityKind::MineShaft => {
            if state.mine_shafts.len() as u32 >= state.exploration.mines_unlocked {
                return fail("沒有未建井的礦坑（需先探索）。");
            }
            let cost = facility_build_cost(state, config, kind);
            if !can_afford(state, &cost) {
                return fail(&format!(
                    "材料不足（需 {:.0} 木、{:.0} 石）",
                    cost.wood, cost.stone
                ));
            }
            pay_cost(state, &cost);
            let shaft_id = format!("ms{}", state.mine_shafts.len());
            state.mine_shafts.push(MineShaft { id: shaft_id });
            consume_work(state, idx);
            ok(&format!(
                "【{}】建成礦井，每日被動產石 +{:.0}",
                name, e.passive_stone_per_mine_shaft
            ))
        }
        FacilityKind::Sawmill => {
            let cost = facility_build_cost(state, config, kind);
            if !can_afford(state, &cost) {
                return fail(&format!("木材不足（需 {:.0}）", cost.wood));
            }
            pay_cost(state, &cost);
            state.facilities.sawmills += 1;
            consume_work(state, idx);
            ok(&format!(
                "【{}】建成伐木機，每日被動產木 +{:.0}",
                name, e.passive_wood_per_sawmill
            ))
        }
        FacilityKind::Farm => {
            let cost = facility_build_cost(state, config, kind);
            if !can_afford(state, &cost) {
                return fail(&format!(
                    "材料不足（需 {:.0} 木、{:.0} 石）",
                    cost.wood, cost.stone
                ));
            }
            pay_cost(state, &cost);
            state.facilities.farms += 1;
            consume_work(state, idx);
            ok(&format!(
                "【{}】建成農田，每日產食 +{:.0}、耗水 {:.0}",
                name, e.passive_food_per_farm, e.farm_water_per_day
            ))
        }
        FacilityKind::Greenhouse => {
            let cost = facility_build_cost(state, config, kind);
            if !can_afford(state, &cost) {
                return fail(&format!(
                    "材料不足（需 {:.0} 木、{:.0} 石）",
                    cost.wood, cost.stone
                ));
            }
            pay_cost(state, &cost);
            state.facilities.greenhouses += 1;
            consume_work(state, idx);
            ok(&format!(
                "【{}】建成培養間，每日被動產藥 +{:.0}",
                name, e.passive_herbs_per_greenhouse
            ))
        }
        FacilityKind::TcmClinic => {
            let cost = facility_build_cost(state, config, kind);
            if !can_afford(state, &cost) {
                return fail(&format!(
                    "材料不足（需 {:.0} 木、{:.0} 石）",
                    cost.wood, cost.stone
                ));
            }
            pay_cost(state, &cost);
            state.facilities.tcm_clinics += 1;
            consume_work(state, idx);
            ok(&format!(
                "【{}】建成中醫診所，醫師每日可轉化藥草補血（1 藥草 = 1 HP）",
                name
            ))
        }
    };

    if result.ok {
        state.recompute_passive_rates(config);
        state.floor_economy();
    }
    result
}

fn consume_work(state: &mut GameState, idx: usize) {
    let agent = &mut state.agents[idx];
    agent.sp = agent.sp.saturating_sub(1);
    agent.worked_today = true;
}

pub fn upgrade_medical_skill(state: &mut GameState, config: &GameConfig) -> CommandResult {
    let max = state.medical_skill_max();
    if max == 0 {
        return fail("營地沒有醫師，無法升級治療生活技能。");
    }
    if state.life_skills.medical_upgrade >= max {
        return fail(&format!("治療生活技能已達上限 Lv{}（醫師人數）。", max));
    }
    let h = &config.healing;
    if state.resources.wood < h.medical_skill_upgrade_wood || state.inventory.herbs < h.medical_skill_upgrade_herb
    {
        return fail(&format!(
            "耗材不足（需 {:.0} 木、{:.0} 藥草）",
            h.medical_skill_upgrade_wood, h.medical_skill_upgrade_herb
        ));
    }
    state.resources.wood -= h.medical_skill_upgrade_wood;
    state.inventory.herbs -= h.medical_skill_upgrade_herb;
    state.life_skills.medical_upgrade += 1;
    let lv = state.life_skills.medical_upgrade;
    let pct = (config.healing.medical_skill_per_level * lv as f64 * 100.0).round();
    state.floor_economy();
    ok(&format!(
        "治療生活技能升至 Lv{}（治療量 +{:.0}%）",
        lv, pct
    ))
}

fn fail(msg: &str) -> CommandResult {
    CommandResult {
        ok: false,
        message: msg.to_string(),
        log_lines: None,
        recruited: None,
        tier_up: None,
        job_discovered: None,
    }
}

fn ok(msg: &str) -> CommandResult {
    CommandResult {
        ok: true,
        message: msg.to_string(),
        log_lines: None,
        recruited: None,
        tier_up: None,
        job_discovered: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Agent;

    fn miner_state() -> GameState {
        let cfg = GameConfig::default();
        let mut a = Agent::protagonist(&cfg);
        a.sp = 5;
        let mut s = GameState::new(vec![a], &cfg);
        s.exploration.mines_unlocked = 1;
        s.resources.wood = 100.0;
        s.resources.stone = 100.0;
        s
    }

    #[test]
    fn build_mine_shaft_without_operator() {
        let cfg = GameConfig::default();
        let mut s = miner_state();
        let r = build_facility(&mut s, &cfg, "player", FacilityKind::MineShaft);
        assert!(r.ok);
        assert_eq!(s.mine_shafts.len(), 1);
    }

    #[test]
    fn tier_one_facility_costs_sum_to_fifteen() {
        let cfg = GameConfig::default();
        let e = &cfg.economy;
        let costs = [
            (e.reservoir_wood_cost, e.reservoir_stone_cost),
            (e.mine_shaft_wood_cost, e.mine_shaft_stone_cost),
            (e.sawmill_wood_cost, 0.0),
            (e.farm_wood_cost, e.farm_stone_cost),
            (e.greenhouse_wood_cost, e.greenhouse_stone_cost),
            (e.tcm_clinic_wood_cost, e.tcm_clinic_stone_cost),
        ];
        for (wood, stone) in costs {
            assert!((wood + stone - 15.0).abs() < 1e-6, "wood={wood} stone={stone}");
        }
    }

    #[test]
    fn build_cost_scales_with_count() {
        let cfg = GameConfig::default();
        let s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        let c0 = facility_build_cost(&s, &cfg, FacilityKind::Farm);
        assert_eq!(c0.wood, 10.0);
        assert_eq!(c0.stone, 5.0);
        assert!((c0.wood + c0.stone - 15.0).abs() < 1e-6);
        let mut s2 = s.clone();
        s2.facilities.farms = 2;
        let c2 = facility_build_cost(&s2, &cfg, FacilityKind::Farm);
        assert!((c2.wood - 20.0).abs() < 0.01);
    }

    #[test]
    fn reservoir_needs_river() {
        let cfg = GameConfig::default();
        let mut s = miner_state();
        let r = build_facility(&mut s, &cfg, "player", FacilityKind::Reservoir);
        assert!(!r.ok);
    }
}
