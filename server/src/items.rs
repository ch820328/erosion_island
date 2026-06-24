//! 營地共用道具（docs/05 §7）。

use serde::{Deserialize, Serialize};

use crate::config::GameConfig;
use crate::models::GameState;
use crate::resources::CommandResult;
use crate::rng::Rng;
use crate::stats::StatAxis;

use crate::models::Inventory;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CampItem {
    Revival,
    HpPotion,
    SpPotion,
    Enhancement,
    StabilityPotion,
}

impl CampItem {
    pub const ALL: [CampItem; 5] = [
        CampItem::Revival,
        CampItem::HpPotion,
        CampItem::SpPotion,
        CampItem::Enhancement,
        CampItem::StabilityPotion,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            CampItem::Revival => "復活道具",
            CampItem::HpPotion => "HP 藥水",
            CampItem::SpPotion => "SP 藥水",
            CampItem::Enhancement => "增強藥水",
            CampItem::StabilityPotion => "安定藥",
        }
    }

    pub fn count_in(&self, inv: &Inventory) -> u32 {
        match self {
            CampItem::Revival => inv.revival_items,
            CampItem::HpPotion => inv.hp_potions,
            CampItem::SpPotion => inv.sp_potions,
            CampItem::Enhancement => inv.enhancement_potions,
            CampItem::StabilityPotion => inv.stability_potions,
        }
    }

    pub fn add_one(&self, inv: &mut Inventory) {
        match self {
            CampItem::Revival => inv.revival_items += 1,
            CampItem::HpPotion => inv.hp_potions += 1,
            CampItem::SpPotion => inv.sp_potions += 1,
            CampItem::Enhancement => inv.enhancement_potions += 1,
            CampItem::StabilityPotion => inv.stability_potions += 1,
        }
    }

    /// 消耗一個；庫存為 0 時回傳 false。
    pub fn try_consume(&self, inv: &mut Inventory) -> bool {
        if self.count_in(inv) == 0 {
            return false;
        }
        match self {
            CampItem::Revival => inv.revival_items -= 1,
            CampItem::HpPotion => inv.hp_potions -= 1,
            CampItem::SpPotion => inv.sp_potions -= 1,
            CampItem::Enhancement => inv.enhancement_potions -= 1,
            CampItem::StabilityPotion => inv.stability_potions -= 1,
        }
        true
    }
}

pub fn use_item(
    state: &mut GameState,
    config: &GameConfig,
    item: CampItem,
    target_id: Option<&str>,
    rng: &mut Rng,
) -> CommandResult {
    match item {
        CampItem::Revival => use_revival(state, config, target_id),
        CampItem::HpPotion => use_hp_potion(state, config, target_id, rng),
        CampItem::SpPotion => use_sp_potion(state, config, target_id),
        CampItem::Enhancement => use_enhancement(state, config, target_id, rng),
        CampItem::StabilityPotion => use_stability_potion(state, config, target_id, rng),
    }
}

fn use_revival(state: &mut GameState, config: &GameConfig, target_id: Option<&str>) -> CommandResult {
    let Some(tid) = target_id else {
        return fail("請指定要復活的夥伴。");
    };
    let Some(idx) = state.agents.iter().position(|a| a.id == tid) else {
        return fail("找不到該夥伴。");
    };
    if state.agents[idx].alive {
        return fail("該夥伴仍存活，無需復活。");
    }
    if !CampItem::Revival.try_consume(&mut state.inventory) {
        return fail("沒有復活道具。");
    }
    let agent = &mut state.agents[idx];
    agent.alive = true;
    agent.hp = (agent.max_hp * config.erosion.revival_hp_ratio).max(1.0);
    agent.mental = (agent.mental * 0.5).max(20.0);
    agent.sync_mental_state(config);
    agent.days_starving = 0;
    agent.days_thirsty = 0;
    agent.worked_today = false;
    agent.rested_today = false;
    agent.heals_used_today = 0;
    ok(&format!(
        "【{}】以復活道具歸來，HP 恢復至 {:.0}",
        agent.name, agent.hp
    ))
}

fn use_hp_potion(
    state: &mut GameState,
    config: &GameConfig,
    target_id: Option<&str>,
    rng: &mut Rng,
) -> CommandResult {
    let Some(tid) = target_id else {
        return fail("請指定使用對象。");
    };
    let Some(idx) = state.agents.iter().position(|a| a.id == tid && a.alive) else {
        return fail("找不到存活夥伴。");
    };
    if !CampItem::HpPotion.try_consume(&mut state.inventory) {
        return fail("沒有 HP 藥水。");
    }
    let h = &config.healing;
    let gain = rng.float(h.hp_potion_min, h.hp_potion_max);
    let agent = &mut state.agents[idx];
    let before = agent.hp;
    agent.hp = (agent.hp + gain).min(agent.max_hp);
    ok(&format!(
        "【{}】服用 HP 藥水，恢復 {:.0} HP",
        agent.name,
        agent.hp - before
    ))
}

fn use_sp_potion(
    state: &mut GameState,
    _config: &GameConfig,
    target_id: Option<&str>,
) -> CommandResult {
    let Some(tid) = target_id else {
        return fail("請指定使用對象。");
    };
    let Some(idx) = state.agents.iter().position(|a| a.id == tid && a.alive) else {
        return fail("找不到存活夥伴。");
    };
    if !CampItem::SpPotion.try_consume(&mut state.inventory) {
        return fail("沒有 SP 藥水。");
    }
    let agent = &mut state.agents[idx];
    let before = agent.sp;
    agent.sp = agent.sp_max;
    ok(&format!(
        "【{}】服用 SP 藥水，SP 補滿（+{}）",
        agent.name,
        agent.sp.saturating_sub(before)
    ))
}

fn use_stability_potion(
    state: &mut GameState,
    config: &GameConfig,
    target_id: Option<&str>,
    rng: &mut Rng,
) -> CommandResult {
    let Some(tid) = target_id else {
        return fail("請指定使用對象。");
    };
    let Some(idx) = state.agents.iter().position(|a| a.id == tid && a.alive) else {
        return fail("找不到存活夥伴。");
    };
    if !CampItem::StabilityPotion.try_consume(&mut state.inventory) {
        return fail("沒有安定藥。");
    }
    let h = &config.healing;
    let mental_gain = rng.float(h.stability_potion_mental_min, h.stability_potion_mental_max);
    let agent = &mut state.agents[idx];
    let before = agent.mental;
    agent.mental = (agent.mental + mental_gain).min(100.0);
    agent.stress = (agent.stress - h.stability_potion_stress_relief).max(0.0);
    agent.sync_mental_state(config);
    ok(&format!(
        "【{}】服用安定藥，精神 +{:.0}，壓力緩解",
        agent.name,
        agent.mental - before
    ))
}

fn use_enhancement(
    state: &mut GameState,
    config: &GameConfig,
    target_id: Option<&str>,
    rng: &mut Rng,
) -> CommandResult {
    let Some(tid) = target_id else {
        return fail("請指定使用對象。");
    };
    let Some(idx) = state.agents.iter().position(|a| a.id == tid && a.alive) else {
        return fail("找不到存活夥伴。");
    };
    if !CampItem::Enhancement.try_consume(&mut state.inventory) {
        return fail("沒有增強藥水。");
    }
    let cap = config.character.stat_cap;
    let axes = [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ];
    let axis = *rng.choice(&axes);
    let bonus = rng.int(1, 3) as u8;
    let agent = &mut state.agents[idx];
    let cur = agent.stats.get(axis);
    let new_v = (cur + bonus).min(cap);
    agent.stats.set(axis, new_v);
    agent.max_stats.set(axis, agent.max_stats.get(axis).max(new_v));
    let axis_name = match axis {
        StatAxis::Str => "力量",
        StatAxis::Agi => "敏捷",
        StatAxis::Wis => "智慧",
        StatAxis::Sta => "體力",
        StatAxis::Luk => "運氣",
    };
    ok(&format!(
        "【{}】服用增強藥水，{} +{}",
        agent.name, axis_name, bonus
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
    use crate::models::{Agent, Gender};
    use crate::profession::BaseLine;
    use crate::rng::Rng;

    #[test]
    fn camp_item_api_keys_match_frontend() {
        let keys: Vec<String> = CampItem::ALL
            .iter()
            .map(|item| serde_json::to_string(item).unwrap())
            .collect();
        assert_eq!(
            keys,
            [
                "\"revival\"",
                "\"hp_potion\"",
                "\"sp_potion\"",
                "\"enhancement\"",
                "\"stability_potion\""
            ]
        );
    }

    #[test]
    fn revival_restores_dead_agent() {
        let cfg = GameConfig::default();
        let mut a = Agent::with_job("x", "死者", Gender::Female, BaseLine::Medical, 0, &cfg, &mut Rng::new(1));
        a.job.grade = 2;
        a.job.branch = 0;
        a.alive = false;
        a.hp = 0.0;
        let mut s = GameState::new(vec![a], &cfg);
        s.inventory.revival_items = 1;
        let mut rng = Rng::new(1);
        let r = use_item(&mut s, &cfg, CampItem::Revival, Some("x"), &mut rng);
        assert!(r.ok);
        assert!(s.agents[0].alive);
        assert!(s.agents[0].hp > 0.0);
        assert_eq!(s.inventory.revival_items, 0);
    }
}
