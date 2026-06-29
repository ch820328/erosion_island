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
        CampItem::HpPotion => use_hp_potion(state, target_id),
        CampItem::SpPotion => use_sp_potion(state, target_id),
        CampItem::Enhancement => use_enhancement(state, config, target_id, rng),
        CampItem::StabilityPotion => use_stability_potion(state, config, target_id),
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

fn use_hp_potion(state: &mut GameState, target_id: Option<&str>) -> CommandResult {
    let Some(tid) = target_id else {
        return fail("請指定使用對象。");
    };
    let Some(idx) = state.agents.iter().position(|a| a.id == tid && a.alive) else {
        return fail("找不到存活夥伴。");
    };
    if state.agents[idx].hp >= state.agents[idx].max_hp {
        return fail("HP 已滿，無需使用。");
    }
    if !CampItem::HpPotion.try_consume(&mut state.inventory) {
        return fail("沒有 HP 藥水。");
    }
    let agent = &mut state.agents[idx];
    let gain = apply_hp_potion_to_agent(agent).unwrap_or(0.0);
    ok(&format!(
        "【{}】服用 HP 藥水，HP 補滿（+{:.0}）",
        agent.name, gain
    ))
}

fn use_sp_potion(state: &mut GameState, target_id: Option<&str>) -> CommandResult {
    let Some(tid) = target_id else {
        return fail("請指定使用對象。");
    };
    let Some(idx) = state.agents.iter().position(|a| a.id == tid && a.alive) else {
        return fail("找不到存活夥伴。");
    };
    if state.agents[idx].sp >= state.agents[idx].sp_max {
        return fail("SP 已滿，無需使用。");
    }
    if !CampItem::SpPotion.try_consume(&mut state.inventory) {
        return fail("沒有 SP 藥水。");
    }
    let agent = &mut state.agents[idx];
    let gain = apply_sp_potion_to_agent(agent).unwrap_or(0);
    ok(&format!(
        "【{}】服用 SP 藥水，SP 補滿（+{}）",
        agent.name, gain
    ))
}

fn use_stability_potion(state: &mut GameState, config: &GameConfig, target_id: Option<&str>) -> CommandResult {
    let Some(tid) = target_id else {
        return fail("請指定使用對象。");
    };
    let Some(idx) = state.agents.iter().position(|a| a.id == tid && a.alive) else {
        return fail("找不到存活夥伴。");
    };
    if state.agents[idx].mental >= 100.0 {
        return fail("精神已滿，無需使用。");
    }
    if !CampItem::StabilityPotion.try_consume(&mut state.inventory) {
        return fail("沒有安定藥。");
    }
    let agent = &mut state.agents[idx];
    let gain = apply_stability_potion_to_agent(agent, config).unwrap_or(0.0);
    ok(&format!(
        "【{}】服用安定藥，精神補滿（+{:.0}）",
        agent.name, gain
    ))
}

/// 探索撿到時當場服用；回傳 HP 恢復量。
pub fn apply_hp_potion_to_agent(agent: &mut crate::models::Agent) -> Option<f64> {
    if agent.hp >= agent.max_hp {
        return None;
    }
    let before = agent.hp;
    agent.hp = agent.max_hp;
    Some(agent.hp - before)
}

/// 探索撿到時當場服用；回傳 SP 恢復量。
pub fn apply_sp_potion_to_agent(agent: &mut crate::models::Agent) -> Option<u8> {
    if agent.sp >= agent.sp_max {
        return None;
    }
    let before = agent.sp;
    agent.sp = agent.sp_max;
    Some(agent.sp.saturating_sub(before))
}

/// 探索撿到時當場服用；回傳精神恢復量。
pub fn apply_stability_potion_to_agent(
    agent: &mut crate::models::Agent,
    config: &GameConfig,
) -> Option<f64> {
    if agent.mental >= 100.0 {
        return None;
    }
    let before = agent.mental;
    agent.mental = 100.0;
    agent.stress = 0.0;
    agent.sync_mental_state(config);
    Some(agent.mental - before)
}

fn enhancement_eligible_axes(agent: &crate::models::Agent, cap: u8) -> Vec<StatAxis> {
    const AXES: [StatAxis; 5] = [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ];
    AXES
        .into_iter()
        .filter(|axis| agent.stats.get(*axis) < cap)
        .collect()
}

fn axis_label(axis: StatAxis) -> &'static str {
    match axis {
        StatAxis::Str => "力量",
        StatAxis::Agi => "敏捷",
        StatAxis::Wis => "智慧",
        StatAxis::Sta => "體力",
        StatAxis::Luk => "運氣",
    }
}

pub fn stat_axis_label(axis: StatAxis) -> &'static str {
    axis_label(axis)
}

/// 增強藥水效果：隨機可升維度 +1～3。五維已滿時回傳 None。
pub fn apply_enhancement_to_agent(
    agent: &mut crate::models::Agent,
    config: &GameConfig,
    rng: &mut Rng,
) -> Option<(StatAxis, u8)> {
    let cap = agent.stat_cap(config);
    let eligible = enhancement_eligible_axes(agent, cap);
    if eligible.is_empty() {
        return None;
    }
    let axis = *rng.choice(&eligible);
    let bonus = rng.int(1, 3) as u8;
    let cur = agent.stats.get(axis);
    let new_v = (cur + bonus).min(cap);
    let gained = new_v.saturating_sub(cur);
    if gained == 0 {
        return None;
    }
    agent.stats.set(axis, new_v);
    agent.max_stats.set(axis, agent.max_stats.get(axis).max(new_v));
    Some((axis, gained))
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
    let cap = state.agents[idx].stat_cap(config);
    if enhancement_eligible_axes(&state.agents[idx], cap).is_empty() {
        return fail("該夥伴五維已達上限，無法使用增強藥水。");
    }
    if !CampItem::Enhancement.try_consume(&mut state.inventory) {
        return fail("沒有增強藥水。");
    }
    let agent = &mut state.agents[idx];
    let Some((axis, gained)) = apply_enhancement_to_agent(agent, config, rng) else {
        CampItem::Enhancement.add_one(&mut state.inventory);
        return fail("該夥伴五維已達上限，無法使用增強藥水。");
    };
    let axis_name = axis_label(axis);
    ok(&format!(
        "【{}】服用增強藥水，{} +{}",
        agent.name, axis_name, gained
    ))
}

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

fn ok(msg: &str) -> CommandResult {
    CommandResult {
        ok: true,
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

    #[test]
    fn hp_and_sp_potions_restore_to_max() {
        let cfg = GameConfig::default();
        let mut a = Agent::with_job("a", "測試", Gender::Male, BaseLine::Farmer, 0, &cfg, &mut Rng::new(1));
        a.hp = 10.0;
        a.max_hp = 80.0;
        a.sp = 2;
        a.sp_max = 10;
        let mut s = GameState::new(vec![a], &cfg);
        s.inventory.hp_potions = 1;
        s.inventory.sp_potions = 1;
        let mut rng = Rng::new(1);
        let r = use_item(&mut s, &cfg, CampItem::HpPotion, Some("a"), &mut rng);
        assert!(r.ok);
        assert_eq!(s.agents[0].hp, 80.0);
        let r = use_item(&mut s, &cfg, CampItem::SpPotion, Some("a"), &mut rng);
        assert!(r.ok);
        assert_eq!(s.agents[0].sp, 10);
    }

    #[test]
    fn stability_potion_restores_mental_to_max() {
        let cfg = GameConfig::default();
        let mut a = Agent::with_job("a", "測試", Gender::Male, BaseLine::Farmer, 0, &cfg, &mut Rng::new(1));
        a.mental = 30.0;
        a.stress = 50.0;
        a.sync_mental_state(&cfg);
        let mut s = GameState::new(vec![a], &cfg);
        s.inventory.stability_potions = 1;
        let mut rng = Rng::new(1);
        let r = use_item(&mut s, &cfg, CampItem::StabilityPotion, Some("a"), &mut rng);
        assert!(r.ok);
        assert_eq!(s.agents[0].mental, 100.0);
        assert_eq!(s.agents[0].stress, 0.0);
    }

    #[test]
    fn potions_fail_without_consuming_when_already_full() {
        let cfg = GameConfig::default();
        let mut a = Agent::with_job("a", "測試", Gender::Male, BaseLine::Farmer, 0, &cfg, &mut Rng::new(1));
        a.hp = a.max_hp;
        a.sp = a.sp_max;
        a.mental = 100.0;
        a.stats.str = cfg.character.max_stat_cap();
        a.stats.agi = cfg.character.max_stat_cap();
        a.stats.wis = cfg.character.max_stat_cap();
        a.stats.sta = cfg.character.max_stat_cap();
        a.stats.luk = cfg.character.max_stat_cap();
        a.job.tier = 10;
        a.max_stats = a.stats;
        let mut s = GameState::new(vec![a], &cfg);
        s.inventory.hp_potions = 1;
        s.inventory.sp_potions = 1;
        s.inventory.stability_potions = 1;
        s.inventory.enhancement_potions = 1;
        let mut rng = Rng::new(1);

        let r = use_item(&mut s, &cfg, CampItem::HpPotion, Some("a"), &mut rng);
        assert!(!r.ok);
        assert_eq!(s.inventory.hp_potions, 1);

        let r = use_item(&mut s, &cfg, CampItem::SpPotion, Some("a"), &mut rng);
        assert!(!r.ok);
        assert_eq!(s.inventory.sp_potions, 1);

        let r = use_item(&mut s, &cfg, CampItem::StabilityPotion, Some("a"), &mut rng);
        assert!(!r.ok);
        assert_eq!(s.inventory.stability_potions, 1);

        let r = use_item(&mut s, &cfg, CampItem::Enhancement, Some("a"), &mut rng);
        assert!(!r.ok);
        assert_eq!(s.inventory.enhancement_potions, 1);
    }
}
