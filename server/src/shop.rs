//! 營地商店：全隊永久強化道具（冥想球、回復球、安定球、屬性水晶）。

use serde::{Deserialize, Serialize};

use crate::config::GameConfig;
use crate::models::{CampUpgrades, GameState};
use crate::resources::CommandResult;
use crate::stats::StatAxis;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopItemKind {
    MeditationOrb,
    RecoveryOrb,
    StabilityOrb,
    StrCrystal,
    AgiCrystal,
    WisCrystal,
    StaCrystal,
    LukCrystal,
}

impl ShopItemKind {
    pub const ALL: [ShopItemKind; 8] = [
        ShopItemKind::MeditationOrb,
        ShopItemKind::RecoveryOrb,
        ShopItemKind::StabilityOrb,
        ShopItemKind::StrCrystal,
        ShopItemKind::AgiCrystal,
        ShopItemKind::WisCrystal,
        ShopItemKind::StaCrystal,
        ShopItemKind::LukCrystal,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ShopItemKind::MeditationOrb => "冥想球",
            ShopItemKind::RecoveryOrb => "回復球",
            ShopItemKind::StabilityOrb => "安定球",
            ShopItemKind::StrCrystal => "力量水晶",
            ShopItemKind::AgiCrystal => "敏捷水晶",
            ShopItemKind::WisCrystal => "智慧水晶",
            ShopItemKind::StaCrystal => "耐力水晶",
            ShopItemKind::LukCrystal => "幸運水晶",
        }
    }

    pub fn effect_hint(&self) -> &'static str {
        match self {
            ShopItemKind::MeditationOrb => "全隊 SP 上限 +3、每日 SP +1",
            ShopItemKind::RecoveryOrb => "全隊 HP 上限 +10、每日 HP +5",
            ShopItemKind::StabilityOrb => "每日全隊精神 +5（每顆累加，無上限提升）",
            ShopItemKind::StrCrystal => "全隊力量 +1（含上限）",
            ShopItemKind::AgiCrystal => "全隊敏捷 +1（含上限）",
            ShopItemKind::WisCrystal => "全隊智慧 +1（含上限）",
            ShopItemKind::StaCrystal => "全隊耐力 +1（含上限）",
            ShopItemKind::LukCrystal => "全隊幸運 +1（含上限）",
        }
    }

    fn count_in(&self, upgrades: &CampUpgrades) -> u32 {
        match self {
            ShopItemKind::MeditationOrb => upgrades.meditation_orbs,
            ShopItemKind::RecoveryOrb => upgrades.recovery_orbs,
            ShopItemKind::StabilityOrb => upgrades.stability_orbs,
            ShopItemKind::StrCrystal => upgrades.str_crystals,
            ShopItemKind::AgiCrystal => upgrades.agi_crystals,
            ShopItemKind::WisCrystal => upgrades.wis_crystals,
            ShopItemKind::StaCrystal => upgrades.sta_crystals,
            ShopItemKind::LukCrystal => upgrades.luk_crystals,
        }
    }

    fn increment(&self, upgrades: &mut CampUpgrades) {
        match self {
            ShopItemKind::MeditationOrb => upgrades.meditation_orbs += 1,
            ShopItemKind::RecoveryOrb => upgrades.recovery_orbs += 1,
            ShopItemKind::StabilityOrb => upgrades.stability_orbs += 1,
            ShopItemKind::StrCrystal => upgrades.str_crystals += 1,
            ShopItemKind::AgiCrystal => upgrades.agi_crystals += 1,
            ShopItemKind::WisCrystal => upgrades.wis_crystals += 1,
            ShopItemKind::StaCrystal => upgrades.sta_crystals += 1,
            ShopItemKind::LukCrystal => upgrades.luk_crystals += 1,
        }
    }

    fn stat_axis(&self) -> Option<StatAxis> {
        match self {
            ShopItemKind::StrCrystal => Some(StatAxis::Str),
            ShopItemKind::AgiCrystal => Some(StatAxis::Agi),
            ShopItemKind::WisCrystal => Some(StatAxis::Wis),
            ShopItemKind::StaCrystal => Some(StatAxis::Sta),
            ShopItemKind::LukCrystal => Some(StatAxis::Luk),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ShopCost {
    pub food: f64,
    pub water: f64,
    pub wood: f64,
    pub stone: f64,
    pub herbs: f64,
}

pub fn shop_item_cost(state: &GameState, config: &GameConfig, kind: ShopItemKind) -> ShopCost {
    let base = config.shop.item_base_cost(kind);
    let owned = kind.count_in(&state.camp_upgrades);
    let mul = config.shop.cost_multiplier.powi(owned as i32);
    let each = base * mul;
    ShopCost {
        food: each,
        water: each,
        wood: each,
        stone: each,
        herbs: each,
    }
}

pub fn all_shop_costs(state: &GameState, config: &GameConfig) -> Vec<(ShopItemKind, ShopCost)> {
    ShopItemKind::ALL
        .into_iter()
        .map(|k| (k, shop_item_cost(state, config, k)))
        .collect()
}

fn can_afford(state: &GameState, cost: &ShopCost) -> bool {
    state.resources.food.floor() >= cost.food
        && state.resources.water.floor() >= cost.water
        && state.resources.wood.floor() >= cost.wood
        && state.resources.stone.floor() >= cost.stone
        && state.inventory.herbs.floor() >= cost.herbs
}

fn pay_cost(state: &mut GameState, cost: &ShopCost) {
    state.resources.food -= cost.food;
    state.resources.water -= cost.water;
    state.resources.wood -= cost.wood;
    state.resources.stone -= cost.stone;
    state.inventory.herbs -= cost.herbs;
}

fn crystal_count(upgrades: &CampUpgrades, axis: StatAxis) -> u32 {
    match axis {
        StatAxis::Str => upgrades.str_crystals,
        StatAxis::Agi => upgrades.agi_crystals,
        StatAxis::Wis => upgrades.wis_crystals,
        StatAxis::Sta => upgrades.sta_crystals,
        StatAxis::Luk => upgrades.luk_crystals,
    }
}

fn bump_stat_all(state: &mut GameState, axis: StatAxis, config: &GameConfig) {
    for a in &mut state.agents {
        if !a.alive {
            continue;
        }
        a.stats.set(axis, a.stats.get(axis).saturating_add(1));
        let tier_cap = a.stat_cap(config);
        let crystals = crystal_count(&state.camp_upgrades, axis);
        let floor = tier_cap.saturating_add(crystals as u8);
        a.max_stats.set(axis, a.max_stats.get(axis).max(floor));
    }
}

/// 升階 clamp 後還原水晶額外上限（tier 上限 + 已購水晶數）。
pub fn ensure_crystal_stat_floors(
    agent: &mut crate::models::Agent,
    upgrades: &CampUpgrades,
    config: &GameConfig,
) {
    let tier_cap = agent.stat_cap(config);
    for axis in [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ] {
        let n = crystal_count(upgrades, axis);
        if n == 0 {
            continue;
        }
        let floor = tier_cap.saturating_add(n as u8);
        if agent.max_stats.get(axis) < floor {
            agent.max_stats.set(axis, floor);
        }
    }
}

/// 新夥伴加入時套用已購買的全隊強化（水晶永久加在屬性上；球類已在購買時寫入上限）。
pub fn apply_camp_bonuses_to_agent(
    agent: &mut crate::models::Agent,
    upgrades: &CampUpgrades,
    config: &GameConfig,
) {
    let tier_cap = agent.stat_cap(config);
    agent.sp_max = agent
        .sp_max
        .saturating_add(upgrades.meditation_orbs.saturating_mul(3) as u8);
    agent.sp = agent.sp.min(agent.sp_max);
    agent.max_hp += upgrades.recovery_orbs as f64 * 10.0;
    agent.hp = agent.hp.min(agent.max_hp);

    for axis in [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ] {
        let n = crystal_count(upgrades, axis);
        if n == 0 {
            continue;
        }
        let bonus = n as u8;
        agent.stats.set(axis, agent.stats.get(axis).saturating_add(bonus));
        let floor = tier_cap.saturating_add(bonus);
        agent.max_stats.set(axis, agent.max_stats.get(axis).max(floor));
    }
}

pub fn purchase_shop_item(
    state: &mut GameState,
    config: &GameConfig,
    kind: ShopItemKind,
) -> CommandResult {
    if state.game_over {
        return fail("遊戲已結束。");
    }
    let cost = shop_item_cost(state, config, kind);
    if !can_afford(state, &cost) {
        return fail(&format!(
            "資源不足（各需 {:.0}：糧 {:.0}、水 {:.0}、木 {:.0}、石 {:.0}、藥 {:.0}）",
            cost.food,
            state.resources.food,
            state.resources.water,
            state.resources.wood,
            state.resources.stone,
            state.inventory.herbs,
        ));
    }
    pay_cost(state, &cost);
    kind.increment(&mut state.camp_upgrades);
    match kind {
        ShopItemKind::MeditationOrb => {
            for a in &mut state.agents {
                if !a.alive {
                    continue;
                }
                a.sp_max = a.sp_max.saturating_add(3);
                a.sp = a.sp.saturating_add(3).min(a.sp_max);
            }
        }
        ShopItemKind::RecoveryOrb => {
            for a in &mut state.agents {
                if !a.alive {
                    continue;
                }
                a.max_hp += 10.0;
                a.hp = (a.hp + 10.0).min(a.max_hp);
            }
        }
        ShopItemKind::StabilityOrb => {}
        _ => {
            if let Some(axis) = kind.stat_axis() {
                bump_stat_all(state, axis, config);
            }
        }
    }
    state.floor_economy();
    let n = kind.count_in(&state.camp_upgrades);
    ok(&format!(
        "購買 {} ×{}：{}",
        kind.label(),
        n,
        kind.effect_hint()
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
    use crate::models::Agent;

    #[test]
    fn shop_cost_scales_with_count() {
        let cfg = GameConfig::default();
        let mut s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        s.resources.food = 1000.0;
        s.resources.water = 1000.0;
        s.resources.wood = 1000.0;
        s.resources.stone = 1000.0;
        s.inventory.herbs = 1000.0;
        let c0 = shop_item_cost(&s, &cfg, ShopItemKind::MeditationOrb);
        assert_eq!(c0.food, 100.0);
        s.camp_upgrades.meditation_orbs = 2;
        let c2 = shop_item_cost(&s, &cfg, ShopItemKind::MeditationOrb);
        assert!((c2.food - 400.0).abs() < 0.01);
        let crystal = shop_item_cost(&s, &cfg, ShopItemKind::StrCrystal);
        assert_eq!(crystal.food, 50.0);
    }

    #[test]
    fn purchase_meditation_orb_boosts_all_sp() {
        let cfg = GameConfig::default();
        let mut s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        s.resources.food = 200.0;
        s.resources.water = 200.0;
        s.resources.wood = 200.0;
        s.resources.stone = 200.0;
        s.inventory.herbs = 200.0;
        let before = s.agents[0].sp_max;
        let r = purchase_shop_item(&mut s, &cfg, ShopItemKind::MeditationOrb);
        assert!(r.ok);
        assert_eq!(s.agents[0].sp_max, before + 3);
        assert_eq!(s.camp_upgrades.meditation_orbs, 1);
    }

    #[test]
    fn purchase_stability_orb_no_immediate_mental() {
        let cfg = GameConfig::default();
        let mut s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        s.agents[0].mental = 50.0;
        s.resources.food = 200.0;
        s.resources.water = 200.0;
        s.resources.wood = 200.0;
        s.resources.stone = 200.0;
        s.inventory.herbs = 200.0;
        let before = s.agents[0].mental;
        let r = purchase_shop_item(&mut s, &cfg, ShopItemKind::StabilityOrb);
        assert!(r.ok);
        assert!((s.agents[0].mental - before).abs() < 1e-6);
        assert_eq!(s.camp_upgrades.stability_orbs, 1);
    }

    #[test]
    fn purchase_crystal_raises_max_beyond_tier_cap() {
        let cfg = GameConfig::default();
        let mut s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        let tier_cap = s.agents[0].stat_cap(&cfg);
        s.agents[0].stats.str = tier_cap;
        s.agents[0].max_stats.str = tier_cap;
        s.resources.food = 200.0;
        s.resources.water = 200.0;
        s.resources.wood = 200.0;
        s.resources.stone = 200.0;
        s.inventory.herbs = 200.0;
        let r = purchase_shop_item(&mut s, &cfg, ShopItemKind::StrCrystal);
        assert!(r.ok);
        assert_eq!(s.agents[0].stats.str, tier_cap + 1);
        assert_eq!(s.agents[0].max_stats.str, tier_cap + 1);
    }
}
