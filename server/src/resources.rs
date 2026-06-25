//! 資源與生存系統：每日消耗、玩家指令、被動產出。

use crate::config::GameConfig;
use crate::erosion::{apply_strain, StrainEvent};
use crate::items::CampItem;
use crate::memory::MemoryKind;
use crate::models::{Agent, GameState, PlayerAction};
use crate::profession::{after_counterpart_work, after_protagonist_work, BaseLine, PostActionRoll};
use crate::profession::roll_recruit_job;
use crate::shop::apply_camp_bonuses_to_agent;
use crate::rng::Rng;
use crate::weather::Weather;

#[derive(Clone, Debug, serde::Serialize)]
pub struct CommandResult {
    pub ok: bool,
    pub message: String,
    /// 多行播報（探索等）；前端逐條顯示於聊天區。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_lines: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recruited: Option<Agent>,
    #[serde(rename = "agentId", skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier_up: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grade_up: Option<String>,
    /// 升等當下職業階（0～10），供前端光暈強度。
    #[serde(rename = "gradeUpTier", skip_serializing_if = "Option::is_none")]
    pub grade_up_tier: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_discovered: Option<String>,
}

fn efficiency(agent: &Agent, config: &GameConfig) -> f64 {
    agent.efficiency(config)
}

fn job_bonus(agent: &Agent, config: &GameConfig, action: PlayerAction) -> f64 {
    if !agent.job.job_bonus_applies(action) {
        return 1.0;
    }
    let tier = agent.job.tier as f64;
    let grade = agent.job.grade as f64;
    1.0 + config.profession.tier_output_bonus_per_level * (tier + 1.0 + grade * 2.0)
}

fn work_efficiency(
    agent: &Agent,
    config: &GameConfig,
    weather: Weather,
    action: PlayerAction,
) -> f64 {
    efficiency(agent, config)
        * weather.work_multiplier(&config.weather, action)
        * job_bonus(agent, config, action)
}

/// 品級 0→1→2：敏捷 → 敏+力 → 敏+力+體。
fn physical_ability(stats: &crate::stats::Stats, grade: u8) -> u16 {
    let g = grade.min(2);
    let mut sum = stats.agi as u16;
    if g >= 1 {
        sum += stats.str as u16;
    }
    if g >= 2 {
        sum += stats.sta as u16;
    }
    sum
}

fn work_grade(agent: &Agent) -> u8 {
    agent.job.grade.min(2)
}

/// `U(1, 1 + 幸運/100)`，高幸運偏向區間上緣。
fn luck_output_multiplier(rng: &mut Rng, luk: u8) -> f64 {
    let hi = 1.0 + luk as f64 / 100.0;
    rng.biased_float(1.0, hi, luk)
}

/// `(基礎 + 能力/50) × 幸運倍率 × 效率`。
fn ability_scaled_gain(
    rng: &mut Rng,
    base: f64,
    ability: u16,
    luk: u8,
    eff: f64,
) -> f64 {
    (base + ability as f64 / 50.0) * luck_output_multiplier(rng, luk) * eff
}

/// 採集／伐木／挖礦／引水等資源工作。
fn resource_work_gain(
    rng: &mut Rng,
    agent: &Agent,
    config: &GameConfig,
    eff: f64,
) -> f64 {
    let grade = work_grade(agent);
    let base = config.economy.work_grade_base(grade);
    let ability = physical_ability(&agent.stats, grade);
    ability_scaled_gain(rng, base, ability, agent.stats.luk, eff)
}

/// 採藥（醫療線）：純體力。
fn medical_work_gain(rng: &mut Rng, agent: &Agent, config: &GameConfig, eff: f64) -> f64 {
    let grade = work_grade(agent);
    let base = config.economy.work_grade_base(grade);
    ability_scaled_gain(
        rng,
        base,
        agent.stats.sta as u16,
        agent.stats.luk,
        eff,
    )
}

/// 工作資源入庫：向下取整；有產出時至少 +1（避免取整後顯示 +0）。
fn finalize_work_gain(gain: f64) -> f64 {
    if gain <= 0.0 {
        return 0.0;
    }
    gain.floor().max(1.0)
}

/// 探索資源：與工作相同公式（不疊職業／天氣效率），最後 ÷2 無條件進位至個位。
fn explore_resource_amount(
    rng: &mut Rng,
    agent: &Agent,
    config: &GameConfig,
    herbs: bool,
) -> f64 {
    let gain = if herbs {
        medical_work_gain(rng, agent, config, 1.0)
    } else {
        resource_work_gain(rng, agent, config, 1.0)
    };
    if gain <= 0.0 {
        return 0.0;
    }
    (gain / 2.0).ceil()
}

fn apply_promotion_rewards(agent: &mut Agent, roll: &PostActionRoll) {
    if roll.tier_up_msg.is_some() {
        agent.apply_tier_promotion_boost();
    }
    if roll.grade_up_msg.is_some() {
        agent.apply_grade_promotion_boost();
    }
}

/// 每日結算：糧食／水源消耗、被動產出、HP 侵蝕、挨餓／脫水。
pub fn apply_daily_upkeep(
    state: &mut GameState,
    config: &GameConfig,
    day: i64,
    loop_index: i64,
    rng: &mut Rng,
) -> Vec<String> {
    let mut events = Vec::new();
    let pop = state.living_count() as f64;
    if pop == 0.0 {
        return events;
    }

    // 被動產出
    state.recompute_passive_rates(config);
    let pr = state.passive_rates.clone();
    state.resources.food += pr.food;
    state.resources.water += pr.water;
    state.resources.wood += pr.wood;
    state.resources.stone += pr.stone;
    let herb_passive = state.passive_herb_rate(config);
    state.inventory.herbs += herb_passive;
    if herb_passive > 0.0 || pr.food > 0.0 || pr.water > 0.0 || pr.wood > 0.0 || pr.stone > 0.0 {
        events.push(format!(
            "被動產出：食物 +{:.0}、水 +{:.0}、木 +{:.0}、石 +{:.0}、藥 +{:.0}",
            pr.food, pr.water, pr.wood, pr.stone, herb_passive
        ));
    }

    let tcm_msg = crate::healing::apply_tcm_daily_heal(state);
    if let Some(msg) = tcm_msg {
        events.push(msg);
    }

    if let Some(msg) = crate::healing::apply_doctor_daily_heal(state, config, rng) {
        events.push(msg);
    }
    if let Some(msg) = crate::healing::apply_clergy_daily_bless(state, config, rng) {
        events.push(msg);
    }

    let food_need = pop * config.economy.food_per_capita * state.weather.food_consumption_mult(&config.weather);
    let farm_water = state.facilities.farms as f64 * config.economy.farm_water_per_day;
    let water_need = pop * config.economy.water_per_capita * state.weather.water_consumption_mult(&config.weather)
        + farm_water;
    let food_before = state.resources.food;
    let water_before = state.resources.water;
    state.resources.food = (state.resources.food - food_need).max(0.0);
    state.resources.water = (state.resources.water - water_need).max(0.0);

    state.resources.wood *= state.weather.wood_stock_mult(&config.weather);
    state.resources.stone *= state.weather.stone_stock_mult(&config.weather);

    let decay = config.economy.wood_decay_per_day;
    state.resources.wood = (state.resources.wood - decay).max(0.0);
    if decay > 0.0 && state.resources.wood > 0.0 {
        events.push(format!("木材受潮腐朽 -{:.0}", decay));
    }

    let fed = food_before >= food_need;
    let watered = water_before >= water_need;

    if fed && watered {
        let mut consume = format!(
            "全隊消耗糧食 {:.0}、水源 {:.0}",
            food_need, water_need
        );
        if farm_water > 0.0 {
            consume.push_str(&format!(
                "（含農田灌溉 {:.0}）",
                farm_water
            ));
        }
        events.push(consume);
        for a in &mut state.agents {
            if a.alive {
                a.days_starving = 0;
                a.days_thirsty = 0;
            }
        }
    } else {
        if !fed {
            events.push(format!("⚠ 糧食不足！（需 {:.0}）", food_need));
        }
        if !watered {
            events.push(format!("⚠ 水源不足！（需 {:.0}）", water_need));
        }
    }

    let hp_loss = config.character.deprivation_hp_loss;
    let mut deprivation_hit = false;
    for i in 0..state.agents.len() {
        if !state.agents[i].alive {
            continue;
        }
        let agent = &mut state.agents[i];
        let starving = !fed;
        let thirsty = !watered;

        if starving {
            agent.days_starving += 1;
        }
        if thirsty {
            agent.days_thirsty += 1;
        }

        if starving || thirsty {
            deprivation_hit = true;
            agent.mental = 0.0;
            agent.sync_mental_state(config);
            agent.rested_today = true;
            agent.worked_today = false;
            agent.apply_hp_loss(hp_loss);
            if starving {
                agent.memory.record(
                    MemoryKind::Starved,
                    day,
                    loop_index,
                    format!("第 {} 天，糧食不足（已挨餓 {} 天）。", day, agent.days_starving),
                );
            }
        }
    }
    if deprivation_hit {
        let mut parts = Vec::new();
        if !fed {
            parts.push("糧食不足");
        }
        if !watered {
            parts.push("水源不足");
        }
        events.push(format!(
            "⚠ {}：全隊精神歸零、每人 HP -{:.0}",
            parts.join("、"),
            hp_loss
        ));
    }

    // 新一天 SP 恢復
    let meditation_sp = state.camp_upgrades.meditation_orbs as u8;
    for a in &mut state.agents {
        if a.alive {
            a.regen_sp(config, rng);
            if meditation_sp > 0 {
                a.sp = a.sp.saturating_add(meditation_sp).min(a.sp_max);
            }
        }
    }

    let game_rooms = state.facilities.game_rooms;
    if game_rooms > 0 {
        let mental_gain = game_rooms as f64 * config.economy.game_room_mental_per_day;
        for a in &mut state.agents {
            if a.alive {
                a.mental = (a.mental + mental_gain).min(100.0);
                a.sync_mental_state(config);
            }
        }
        events.push(format!("精神科診所：全隊精神 +{:.0}", mental_gain));
    }

    let recovery_heal = state.camp_upgrades.recovery_orbs as f64 * 5.0;
    if recovery_heal > 0.0 {
        for a in &mut state.agents {
            if a.alive {
                a.hp = (a.hp + recovery_heal).min(a.max_hp);
            }
        }
        events.push(format!("回復球：全隊 HP +{:.0}", recovery_heal));
    }

    let orbs = state.camp_upgrades.stability_orbs;
    if orbs > 0 {
        let per = config.shop.stability_orb_mental_per_day;
        let gain = orbs as f64 * per;
        for a in &mut state.agents {
            if a.alive {
                a.mental = (a.mental + gain).min(100.0);
                a.sync_mental_state(config);
            }
        }
        events.push(format!("安定球：全隊精神 +{:.0}", gain));
    }

    state.floor_economy();
    events
}

fn pre_action_check(agent: &Agent, action: PlayerAction, config: &GameConfig) -> Option<String> {
    if matches!(
        agent.mental_state,
        crate::models::MentalState::Broken | crate::models::MentalState::Paranoid
    ) {
        return Some(format!(
            "精神狀態為「{}」，無法安排工作。",
            agent.mental_state.label()
        ));
    }
    if action.costs_sp() && agent.sp == 0 {
        return Some("SP 不足，今日無法再工作。".to_string());
    }
    if agent.rested_today {
        return Some("今日已強制休息，無法工作。".to_string());
    }
    if !agent.can_do_action(action) {
        return Some(format!("職業限制，無法執行「{}」。", agent.action_label(action)));
    }
    if agent.efficiency(config) <= 0.0 {
        return Some(format!(
            "精神狀態為「{}」，無法有效工作（請服用安定藥）。",
            agent.mental_state.label()
        ));
    }
    let _ = config;
    None
}

pub fn execute_action(
    state: &mut GameState,
    config: &GameConfig,
    agent_id: &str,
    action: PlayerAction,
    rng: &mut Rng,
    day: i64,
    loop_index: i64,
) -> CommandResult {
    let Some(idx) = state.agents.iter().position(|a| a.id == agent_id && a.alive) else {
        return fail("找不到該夥伴，或已陣亡。");
    };

    if let Some(msg) = pre_action_check(&state.agents[idx], action, config) {
        return fail(&msg);
    }

    let mut result = match action {
        PlayerAction::Explore => cmd_explore(state, config, idx, rng, day, loop_index),
        _ if action.costs_sp() => cmd_sp_work_loop(state, idx, config, rng, action),
        _ => fail("無效工作。"),
    };

    if result.ok {
        let agent = &mut state.agents[idx];
        if action.costs_sp() {
            agent.worked_today = true;
            agent.rested_today = false;
        }
        state.recompute_passive_rates(config);
    }

    if result.ok && result.agent_id.is_none() {
        result.agent_id = Some(agent_id.to_string());
    }

    state.floor_economy();
    result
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
    }
}

fn gather_result_phrase(grade: u8) -> &'static str {
    match grade.min(2) {
        0 => "採集歸來",
        1 => "狩獵歸來",
        _ => "牧場收穫",
    }
}

fn cmd_gather(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    name: &str,
) -> CommandResult {
    let agent = &state.agents[idx];
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::Gather);
    let gain = finalize_work_gain(resource_work_gain(rng, agent, config, eff));
    state.resources.food += gain;
    let phrase = gather_result_phrase(agent.job.grade);
    ok_msg(&format!("【{}】{phrase}，+{:.0} 食物", name, gain))
}

fn cmd_chop(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    name: &str,
) -> CommandResult {
    let agent = &state.agents[idx];
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::ChopWood);
    let gain = finalize_work_gain(resource_work_gain(rng, agent, config, eff));
    state.resources.wood += gain;
    ok_msg(&format!("【{}】伐木歸來，+{:.0} 木材", name, gain))
}

/// 修繕工作產量：與資源生產同公式，再 ÷2 無條件進位。
fn build_work_fort_gain(rng: &mut Rng, agent: &Agent, config: &GameConfig, eff: f64) -> f64 {
    let production = finalize_work_gain(resource_work_gain(rng, agent, config, eff));
    if production <= 0.0 {
        return 0.0;
    }
    (production / 2.0).ceil()
}

fn cmd_build(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    name: &str,
) -> CommandResult {
    let agent = &state.agents[idx];
    let is_apprentice = matches!(agent.job.line, Some(BaseLine::Apprentice));
    if !agent.is_protagonist && !is_apprentice {
        return fail(&format!("【{}】無法修繕工事。", name));
    }
    if state.resources.fortification.current >= state.resources.fortification.max {
        return fail(&format!("【{}】工事已滿，無需修繕。", name));
    }
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::Build);
    let gain = build_work_fort_gain(rng, agent, config, eff);
    if gain <= 0.0 {
        return fail(&format!("【{}】修繕無成效。", name));
    }
    let fort = &mut state.resources.fortification;
    fort.repair(gain);
    ok_msg(&format!(
        "【{}】修繕工事 +{:.0}，工事 {}/{}",
        name, gain, fort.current, fort.max
    ))
}

/// 工事區「修理」：木材、石材各 `base × 2^level`，恢復同值（與修繕工作無關）。
pub fn repair_fortification(state: &mut GameState, config: &GameConfig) -> CommandResult {
    let fort = &state.resources.fortification;
    if fort.current >= fort.max {
        return fail("工事已滿，無需修理。");
    }
    let unit = fort_repair_unit(config, fort.level);
    if state.resources.wood < unit || state.resources.stone < unit {
        return fail(&format!(
            "資源不足（修理需木材、石材各 {:.0}；現有 {:.0}/{:.0}）",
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
            "工事修理 +{:.0}（木 {:.0}、石 {:.0}），工事 {}/{}",
            unit, unit, unit, fort.current, fort.max
        ),
        log_lines: None,
        recruited: None,
        agent_id: None,
        tier_up: None,
        grade_up: None,
        grade_up_tier: None,
        job_discovered: None,
    }
}

/// 工事修理單次：木材、石材各 `base × 2^level`，恢復同值。
pub fn fort_repair_unit(config: &GameConfig, level: u32) -> f64 {
    config.economy.fort_repair_base * 2f64.powi(level as i32)
}

/// 升級工事上限：四資源各 `base × 2^level`，上限與當前血量翻倍。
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
        return CommandResult {
            ok: false,
            message: format!(
                "資源不足（升級至 Lv.{} 需糧水木石各 {:.0}；現有 {:.0}/{:.0}/{:.0}/{:.0}）",
                level + 1, unit, food, water, wood, stone
            ),
            log_lines: None,
            recruited: None,
            agent_id: None,
            tier_up: None,
            grade_up: None,
            grade_up_tier: None,
            job_discovered: None,
        };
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
    }
}

pub fn fort_upgrade_unit_cost(config: &GameConfig, level: u32) -> f64 {
    config.economy.fort_upgrade_base_cost * 2f64.powi(level as i32)
}

fn cmd_herbalism(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    name: &str,
) -> CommandResult {
    let agent = &state.agents[idx];
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::Herbalism);
    let gain = finalize_work_gain(medical_work_gain(rng, agent, config, eff));
    state.inventory.herbs += gain;
    ok_msg(&format!("【{}】採藥歸來，+{:.0} 藥草", name, gain))
}

fn cmd_mine(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    name: &str,
) -> CommandResult {
    let agent = &state.agents[idx];
    if state.exploration.mines_unlocked == 0 {
        return fail("尚未探索到礦坑，無法挖礦。");
    }
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::Mine);
    let gain = finalize_work_gain(resource_work_gain(rng, agent, config, eff));
    state.resources.stone += gain;
    ok_msg(&format!("【{}】挖礦歸來，+{:.0} 石材", name, gain))
}

fn cmd_draw_water(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    name: &str,
) -> CommandResult {
    let agent = &state.agents[idx];
    if state.exploration.rivers_unlocked == 0 {
        return fail("尚未探索到河流，無法引水。");
    }
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::DrawWater);
    let gain = finalize_work_gain(resource_work_gain(rng, agent, config, eff));
    state.resources.water += gain;
    ok_msg(&format!("【{}】引水入營，+{:.0} 水源", name, gain))
}

fn dispatch_work_once(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    action: PlayerAction,
    name: &str,
) -> CommandResult {
    match action {
        PlayerAction::Gather => cmd_gather(state, idx, config, rng, name),
        PlayerAction::ChopWood => cmd_chop(state, idx, config, rng, name),
        PlayerAction::Build => cmd_build(state, idx, config, rng, name),
        PlayerAction::Mine => cmd_mine(state, idx, config, rng, name),
        PlayerAction::DrawWater => cmd_draw_water(state, idx, config, rng, name),
        PlayerAction::Herbalism => cmd_herbalism(state, idx, config, rng, name),
        _ => fail("不支援的工作。"),
    }
}

fn work_log_detail(name: &str, message: &str) -> String {
    let prefix = format!("【{name}】");
    message
        .strip_prefix(&prefix)
        .unwrap_or(message)
        .to_string()
}

/// 耗盡當日 SP，逐次執行同一工作（與探索相同節奏）。
fn cmd_sp_work_loop(
    state: &mut GameState,
    agent_idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    action: PlayerAction,
) -> CommandResult {
    let name = state.agents[agent_idx].name.clone();
    let action_label = state.agents[agent_idx].action_label(action);
    let attempts = state.agents[agent_idx].sp;
    let mut log_lines = Vec::with_capacity(attempts as usize);
    let mut recruited = None;
    let mut tier_msgs: Vec<String> = Vec::new();
    let mut job_discovered = None;
    let mut tier_up_msg = None;
    let mut grade_up_msg = None;
    let mut grade_up_tier = None;

    for i in 1..=attempts {
        let single = dispatch_work_once(state, agent_idx, config, rng, action, &name);
        let mut detail = work_log_detail(&name, &single.message);
        if single.ok {
            if let Some(msg) =
                try_field_encounter(state, config, rng, agent_idx, &mut recruited, &mut job_discovered)
            {
                detail = format!("{detail}、{msg}");
                if msg.starts_with("悟得職業") {
                    tier_msgs.push(msg);
                }
            }
        }
        log_lines.push(format!(
            "【{name}】{action_label} 第{i}次：{detail}"
        ));

        if !single.ok {
            continue;
        }

        let agent = &mut state.agents[agent_idx];
        let roll = if agent.is_protagonist {
            after_protagonist_work(
                &mut agent.job,
                &mut agent.stats,
                &mut agent.max_stats,
                config,
                rng,
            )
        } else {
            after_counterpart_work(
                &mut agent.job,
                &mut agent.stats,
                &mut agent.max_stats,
                action,
                config,
                rng,
            )
        };
        apply_promotion_rewards(agent, &roll);
        if let Some(m) = roll.tier_up_msg {
            tier_up_msg = Some(m.clone());
            tier_msgs.push(m);
        }
        if let Some(m) = roll.grade_up_msg {
            grade_up_msg = Some(m.clone());
            grade_up_tier = Some(agent.job.tier);
            tier_msgs.push(m);
        }
    }

    state.agents[agent_idx].sp = 0;

    for m in &tier_msgs {
        log_lines.push(format!("【{name}】{m}"));
    }

    let agent_id = state.agents[agent_idx].id.clone();
    let message = log_lines.join("\n");
    CommandResult {
        ok: true,
        message,
        log_lines: Some(log_lines),
        recruited,
        agent_id: Some(agent_id),
        tier_up: tier_up_msg,
        grade_up: grade_up_msg,
        grade_up_tier,
        job_discovered,
    }
}

/// 野外遭遇：探索／工作共用觸發率；優先徵人，名額滿則無職業者可能悟職。
fn try_field_encounter(
    state: &mut GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent_idx: usize,
    recruited: &mut Option<Agent>,
    job_discovered: &mut Option<String>,
) -> Option<String> {
    let chance = field_encounter_chance(state.living_count(), config);
    if rng.next_f64() >= chance {
        return None;
    }

    if state.can_recruit_companion(config.character.max_survivors) {
        let luk = state.agents[agent_idx].stats.luk;
        let recruit = random_recruit(state, config, rng, luk);
        let rname = recruit.name.clone();
        state.agents.push(recruit.clone());
        *recruited = Some(recruit);
        return Some(format!("發現倖存者「{rname}」"));
    }

    let agent = &mut state.agents[agent_idx];
    if agent.is_protagonist || agent.job.line.is_some() {
        return None;
    }

    let job = roll_recruit_job(rng, &config.profession);
    let Some(line) = job.line else {
        return None;
    };
    let msg = format!("悟得職業：{}", line.label());
    agent.job = job;
    *job_discovered = Some(msg.clone());
    Some(msg)
}

fn cmd_explore(
    state: &mut GameState,
    config: &GameConfig,
    agent_idx: usize,
    rng: &mut Rng,
    day: i64,
    loop_index: i64,
) -> CommandResult {
    let name = state.agents[agent_idx].name.clone();
    let attempts = state.agents[agent_idx].sp;
    let mut log_lines = Vec::with_capacity(attempts as usize);
    let mut recruited = None;
    let mut tier_msgs: Vec<String> = Vec::new();
    let mut job_discovered = None;
    let mut tier_up_msg = None;
    let mut grade_up_msg = None;
    let mut grade_up_tier = None;

    for i in 1..=attempts {
        let summary = explore_single_turn(state, config, agent_idx, rng, day, loop_index);
        let mut line = format!("【{}】探索 第{}次：{}", name, i, summary);
        if let Some(msg) =
            try_field_encounter(state, config, rng, agent_idx, &mut recruited, &mut job_discovered)
        {
            line = format!("{line}、{msg}");
            if msg.starts_with("悟得職業") {
                tier_msgs.push(msg);
            }
        }
        log_lines.push(line);

        let agent = &mut state.agents[agent_idx];
        let roll = if agent.is_protagonist {
            after_protagonist_work(
                &mut agent.job,
                &mut agent.stats,
                &mut agent.max_stats,
                config,
                rng,
            )
        } else {
            after_counterpart_work(
                &mut agent.job,
                &mut agent.stats,
                &mut agent.max_stats,
                PlayerAction::Explore,
                config,
                rng,
            )
        };
        apply_promotion_rewards(agent, &roll);
        if let Some(m) = roll.tier_up_msg {
            tier_up_msg = Some(m.clone());
            tier_msgs.push(m);
        }
        if let Some(m) = roll.grade_up_msg {
            grade_up_msg = Some(m.clone());
            grade_up_tier = Some(agent.job.tier);
            tier_msgs.push(m);
        }
    }

    state.agents[agent_idx].sp = 0;

    for m in &tier_msgs {
        log_lines.push(format!("【{}】{}", name, m));
    }

    let agent_id = state.agents[agent_idx].id.clone();
    let message = log_lines.join("\n");

    CommandResult {
        ok: true,
        message,
        log_lines: Some(log_lines),
        recruited,
        agent_id: Some(agent_id),
        tier_up: tier_up_msg,
        grade_up: grade_up_msg,
        grade_up_tier,
        job_discovered,
    }
}

/// 單次探索判定（受傷／空手／解鎖／道具／資源；野外遭遇見 `try_field_encounter`）。
fn explore_single_turn(
    state: &mut GameState,
    config: &GameConfig,
    agent_idx: usize,
    rng: &mut Rng,
    day: i64,
    loop_index: i64,
) -> String {
    let luk = state.agents[agent_idx].stats.luk;
    let wc = &config.weather;
    let mut parts: Vec<String> = Vec::new();

    if rng.roll_luck_bad(wc.explore_injury_chance, luk) {
        let pct = rng.biased_float(0.05, 0.20, luk);
        let agent = &mut state.agents[agent_idx];
        let loss = agent.max_hp * pct;
        agent.hp = (agent.hp - loss).max(1.0);
        apply_strain(agent, StrainEvent::DisasterInjury, config);
        agent.memory.record(
            MemoryKind::Injured,
            day,
            loop_index,
            format!("第 {} 天，在迷霧森林探索時受傷。", day),
        );
        parts.push(format!("受傷 −{:.0}% HP", pct * 100.0));
    }

    if rng.roll_luck_bad(wc.explore_empty_chance, luk) {
        if parts.is_empty() {
            return "一無所獲".to_string();
        }
        return format!("{}，其餘一無所獲", parts.join("、"));
    }

    if rng.roll_luck_good(wc.explore_river_chance, luk) {
        state.exploration.rivers_unlocked += 1;
        parts.push("發現河流！".to_string());
    }

    if rng.roll_luck_good(wc.explore_mine_chance, luk) {
        state.exploration.mines_unlocked += 1;
        parts.push("發現礦坑！".to_string());
    }

    if rng.roll_luck_good(wc.explore_item_chance, luk) {
        parts.push(explore_item_loot(state, config, rng));
    }

    parts.extend(explore_resource_pool(state, config, agent_idx, rng));

    if parts.is_empty() {
        parts.push("沒有額外收穫".to_string());
    }

    parts.join("、")
}

/// 野外遭遇觸發率：首人 20%，之後 `first_pct / 存活人數`，下限 `min_pct`。
fn field_encounter_chance(living_count: usize, config: &GameConfig) -> f64 {
    let wc = &config.weather;
    let n = living_count.max(1) as f64;
    (wc.explore_recruit_first_pct / n).max(wc.explore_recruit_min_pct)
}

fn explore_item_loot(state: &mut GameState, config: &GameConfig, rng: &mut Rng) -> String {
    let w = &config.weather;
    let mut revival = w.explore_item_revival_weight;
    let hp = w.explore_item_hp_weight;
    let sp = w.explore_item_sp_weight;
    let enh = w.explore_item_enhancement_weight;
    let stability = w.explore_item_stability_weight;

    if state.inventory.revival_items >= 3 {
        revival = 0.0;
    }

    let buckets: [(CampItem, f64, &str); 5] = [
        (CampItem::Revival, revival, "找到復活道具"),
        (CampItem::HpPotion, hp, "找到 HP 藥水"),
        (CampItem::SpPotion, sp, "找到 SP 藥水"),
        (CampItem::Enhancement, enh, "找到增強藥水"),
        (CampItem::StabilityPotion, stability, "找到安定藥"),
    ];

    let sum: f64 = buckets.iter().map(|(_, w, _)| w).sum();
    let r = rng.next_f64() * sum;
    let mut acc = 0.0;
    for (item, weight, msg) in buckets {
        acc += weight;
        if r < acc {
            item.add_one(&mut state.inventory);
            return msg.to_string();
        }
    }
    CampItem::StabilityPotion.add_one(&mut state.inventory);
    "找到安定藥".to_string()
}

fn explore_resource_pool(
    state: &mut GameState,
    config: &GameConfig,
    agent_idx: usize,
    rng: &mut Rng,
) -> Vec<String> {
    let wc = &config.weather;
    let base_ch = wc.explore_resource_chance;
    let agent = &state.agents[agent_idx];
    let luk = agent.stats.luk;
    let mut parts = Vec::new();

    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, agent, config, false);
        state.resources.food += n;
        parts.push(format!("食物 +{:.0}", n));
    }
    if state.exploration.rivers_unlocked > 0 && rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, agent, config, false);
        state.resources.water += n;
        parts.push(format!("水源 +{:.0}", n));
    }
    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, agent, config, false);
        state.resources.wood += n;
        parts.push(format!("木材 +{:.0}", n));
    }
    if state.exploration.mines_unlocked > 0 && rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, agent, config, false);
        state.resources.stone += n;
        parts.push(format!("石材 +{:.0}", n));
    }
    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, agent, config, true);
        state.inventory.herbs += n;
        parts.push(format!("藥草 +{:.0}", n));
    }

    if parts.is_empty() {
        parts.push(grant_forced_resource(state, config, agent_idx, rng));
    }

    parts
}

#[derive(Clone, Copy)]
enum ForcedResource {
    Food,
    Water,
    Wood,
    Stone,
    Herbs,
}

fn available_forced_resources(state: &GameState) -> Vec<ForcedResource> {
    let mut pool = vec![
        ForcedResource::Food,
        ForcedResource::Wood,
        ForcedResource::Herbs,
    ];
    if state.exploration.rivers_unlocked > 0 {
        pool.push(ForcedResource::Water);
    }
    if state.exploration.mines_unlocked > 0 {
        pool.push(ForcedResource::Stone);
    }
    pool
}

fn grant_forced_resource(
    state: &mut GameState,
    config: &GameConfig,
    agent_idx: usize,
    rng: &mut Rng,
) -> String {
    let pool = available_forced_resources(state);
    let pick = *rng.choice(&pool);
    let agent = &state.agents[agent_idx];
    match pick {
        ForcedResource::Food => {
            let n = explore_resource_amount(rng, agent, config, false);
            state.resources.food += n;
            format!("食物 +{:.0}", n)
        }
        ForcedResource::Water => {
            let n = explore_resource_amount(rng, agent, config, false);
            state.resources.water += n;
            format!("水源 +{:.0}", n)
        }
        ForcedResource::Wood => {
            let n = explore_resource_amount(rng, agent, config, false);
            state.resources.wood += n;
            format!("木材 +{:.0}", n)
        }
        ForcedResource::Stone => {
            let n = explore_resource_amount(rng, agent, config, false);
            state.resources.stone += n;
            format!("石材 +{:.0}", n)
        }
        ForcedResource::Herbs => {
            let n = explore_resource_amount(rng, agent, config, true);
            state.inventory.herbs += n;
            format!("藥草 +{:.0}", n)
        }
    }
}

fn ok_msg(msg: &str) -> CommandResult {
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
    }
}

fn random_recruit(state: &mut GameState, config: &GameConfig, rng: &mut Rng, _explorer_luk: u8) -> Agent {
    let (name, gender) = crate::names::roll_unique_name(&state.used_names, rng)
        .unwrap_or_else(|| crate::names::fallback_name(&state.used_names, state.agents.len(), rng));
    state.register_name(name.clone());
    let id = crate::models::new_agent_id();
    let mut a = Agent::random(id, name, gender, config, rng);
    a.job = roll_recruit_job(rng, &config.profession);
    a.persona_seed = format!("從迷霧森林被救回的倖存者。");
    apply_camp_bonuses_to_agent(&mut a, &state.camp_upgrades, config);
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GameState, Gender, MentalState, ProfessionSlot};
    use crate::profession::BaseLine;

    fn state_with(n: usize) -> GameState {
        let cfg = GameConfig::default();
        let agents: Vec<Agent> = (0..n)
            .map(|i| {
                Agent::random(
                    format!("a{i}"),
                    format!("夥伴{i}"),
                    Gender::Male,
                    &cfg,
                    &mut Rng::new(i as u32),
                )
            })
            .collect();
        GameState::new(agents, &cfg)
    }

    #[test]
    fn farm_water_consumed_daily() {
        let cfg = GameConfig::default();
        let mut s = state_with(2);
        s.weather = crate::weather::Weather::Humid;
        s.facilities.farms = 2;
        s.resources.water = 100.0;
        s.resources.food = 100.0;
        let mut rng = Rng::new(1);
        apply_daily_upkeep(&mut s, &cfg, 1, 0, &mut rng);
        // 2 人 × 1 水 + 2 農田 × 1 灌溉 = 4
        assert!((s.resources.water - 96.0).abs() < 1e-6);
    }

    #[test]
    fn daily_food_consumption() {
        let cfg = GameConfig::default();
        let mut s = state_with(3);
        s.weather = Weather::Fog;
        s.resources.food = 100.0;
        s.resources.water = 100.0;
        let mut rng = Rng::new(1);
        let events = apply_daily_upkeep(&mut s, &cfg, 1, 0, &mut rng);
        assert!(events.iter().any(|e| e.contains("消耗糧食")));
        assert!((s.resources.food - 97.0).abs() < 1e-6);
        assert!((s.resources.water - 97.0).abs() < 1e-6);
    }

    #[test]
    fn starvation_when_no_food() {
        let cfg = GameConfig::default();
        let mut s = state_with(2);
        s.resources.food = 0.0;
        s.resources.water = 10.0;
        s.agents[0].mental = 80.0;
        s.agents[0].hp = 100.0;
        let mut rng = Rng::new(2);
        apply_daily_upkeep(&mut s, &cfg, 1, 0, &mut rng);
        assert_eq!(s.agents[0].mental, 0.0);
        assert_eq!(s.agents[0].mental_state, MentalState::Broken);
        assert!((s.agents[0].hp - 70.0).abs() < 1e-6);
        assert!(s.agents[0].alive);
        assert!(s.agents[0].days_starving >= 1);
        assert!(s.resources.food >= 0.0);
    }

    #[test]
    fn deprivation_kills_at_zero_hp() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.resources.food = 0.0;
        s.resources.water = 100.0;
        s.agents[0].hp = 20.0;
        let mut rng = Rng::new(4);
        apply_daily_upkeep(&mut s, &cfg, 1, 0, &mut rng);
        assert!(!s.agents[0].alive);
        assert_eq!(s.agents[0].hp, 0.0);
    }

    #[test]
    fn food_never_goes_negative() {
        let cfg = GameConfig::default();
        let mut s = state_with(5);
        s.resources.food = 2.0;
        s.resources.water = 100.0;
        let mut rng = Rng::new(3);
        apply_daily_upkeep(&mut s, &cfg, 1, 0, &mut rng);
        assert_eq!(s.resources.food, 0.0);
    }

    #[test]
    fn apprentice_build_free_uses_production_halved() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.resources.wood = 50.0;
        s.resources.stone = 50.0;
        let mut job = ProfessionSlot::with_line(BaseLine::Apprentice, 0);
        job.grade = 2;
        s.agents[0].job = job;
        s.agents[0].sp = 5;
        let mut rng = Rng::new(1);
        let r = execute_action(
            &mut s,
            &cfg,
            "a0",
            PlayerAction::Build,
            &mut rng,
            1,
            0,
        );
        assert!(r.ok);
        assert_eq!(s.resources.wood, 50.0);
        assert_eq!(s.resources.stone, 50.0);
        assert!(s.resources.fortification.current > 0.0);
        assert_eq!(s.agents[0].sp, 0);
    }

    #[test]
    fn repair_fortification_costs_wood_stone() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.resources.wood = 50.0;
        s.resources.stone = 50.0;
        let r = super::repair_fortification(&mut s, &cfg);
        assert!(r.ok);
        assert_eq!(s.resources.wood, 40.0);
        assert_eq!(s.resources.stone, 40.0);
        assert_eq!(s.resources.fortification.current, 10.0);
    }

    #[test]
    fn fort_repair_scales_with_level() {
        let cfg = GameConfig::default();
        assert_eq!(super::fort_repair_unit(&cfg, 0), 10.0);
        assert_eq!(super::fort_repair_unit(&cfg, 1), 20.0);
        assert_eq!(super::fort_repair_unit(&cfg, 2), 40.0);
    }

    #[test]
    fn fort_upgrade_doubles_max_and_costs_resources() {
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

    #[test]
    fn gather_consumes_all_sp_and_reports_each_attempt() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        let mut job = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        s.agents[0].job = job;
        s.agents[0].sp = 3;
        let food_before = s.resources.food;
        let mut rng = Rng::new(7);
        let r = execute_action(
            &mut s,
            &cfg,
            "a0",
            PlayerAction::Gather,
            &mut rng,
            1,
            0,
        );
        assert!(r.ok);
        assert_eq!(s.agents[0].sp, 0);
        assert_eq!(r.log_lines.as_ref().unwrap().len(), 3);
        assert!(s.resources.food > food_before);
        assert!(r.message.contains("第1次"));
        assert!(r.message.contains("第3次"));
    }

    #[test]
    fn explore_consumes_all_sp_and_reports_each_attempt() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.agents[0].sp = 3;
        let mut rng = Rng::new(42);
        let r = execute_action(
            &mut s,
            &cfg,
            "a0",
            PlayerAction::Explore,
            &mut rng,
            1,
            0,
        );
        assert!(r.ok);
        assert_eq!(s.agents[0].sp, 0);
        assert!(r.message.contains("第1次："));
        assert!(r.message.contains("第2次："));
        assert!(r.message.contains("第3次："));
        let lines = r.log_lines.expect("explore log_lines");
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("第1次："));
        assert!(lines[1].contains("第2次："));
        assert!(lines[2].contains("第3次："));
    }

    #[test]
    fn sp_consumed_on_action() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.agents[0].sp = 2;
        s.agents[0].job = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        let mut rng = Rng::new(1);
        execute_action(&mut s, &cfg, "a0", PlayerAction::Gather, &mut rng, 1, 0);
        assert_eq!(s.agents[0].sp, 0);
    }

    #[test]
    fn sp_regen_by_mental_state() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.agents[0].sp = 0;
        s.agents[0].sp_max = 10;
        s.agents[0].mental_state = MentalState::Stable;
        let mut rng = Rng::new(99);
        apply_daily_upkeep(&mut s, &cfg, 1, 0, &mut rng);
        assert_eq!(s.agents[0].sp, 10);

        s.agents[0].sp = 0;
        s.agents[0].mental_state = MentalState::Strained;
        apply_daily_upkeep(&mut s, &cfg, 2, 0, &mut rng);
        assert_eq!(s.agents[0].sp, 8);

        s.agents[0].sp = 0;
        s.agents[0].mental_state = MentalState::Shaken;
        apply_daily_upkeep(&mut s, &cfg, 3, 0, &mut rng);
        assert_eq!(s.agents[0].sp, 6);

        s.agents[0].sp = 0;
        s.agents[0].mental_state = MentalState::Paranoid;
        apply_daily_upkeep(&mut s, &cfg, 4, 0, &mut rng);
        assert_eq!(s.agents[0].sp, 4);

        s.agents[0].sp = 0;
        s.agents[0].mental_state = MentalState::Broken;
        apply_daily_upkeep(&mut s, &cfg, 5, 0, &mut rng);
        assert_eq!(s.agents[0].sp, 2);
    }

    #[test]
    fn explore_injury_breakdown_does_not_dual_lock_daily_flags() {
        let cfg = GameConfig::default();
        let mut found = false;
        for seed in 0..5000u32 {
            let mut s = state_with(1);
            s.agents[0].mental = 35.0;
            s.agents[0].sp = 3;
            s.agents[0].sync_mental_state(&cfg);
            let mut rng = Rng::new(seed);
            let r = execute_action(
                &mut s,
                &cfg,
                "a0",
                PlayerAction::Explore,
                &mut rng,
                1,
                0,
            );
            if !r.ok {
                continue;
            }
            if s.agents[0].rested_today && s.agents[0].worked_today {
                panic!("seed {seed}: both daily flags set");
            }
            if s.agents[0].worked_today {
                found = true;
                assert!(!s.agents[0].rested_today);
                break;
            }
        }
        assert!(found, "expected at least one explore to mark worked_today");
    }

    #[test]
    fn physical_ability_grows_with_grade() {
        use crate::stats::Stats;

        let stats = Stats {
            str: 10,
            agi: 10,
            wis: 10,
            sta: 10,
            luk: 10,
        };
        assert_eq!(super::physical_ability(&stats, 0), 10);
        assert_eq!(super::physical_ability(&stats, 1), 20);
        assert_eq!(super::physical_ability(&stats, 2), 30);
    }

    #[test]
    fn resource_gain_formula_uses_grade_base_and_ability_over_50() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.agents[0].stats = crate::stats::Stats {
            str: 0,
            agi: 50,
            wis: 0,
            sta: 0,
            luk: 0,
        };
        s.agents[0].job.grade = 0;
        let mut rng = Rng::new(1);
        let agent = &s.agents[0];
        let gain = super::resource_work_gain(&mut rng, agent, &cfg, 1.0);
        // base 1 + agi/50 = 2.0, luck mult 1.0
        assert!((gain - 2.0).abs() < 1e-6);
    }

    #[test]
    fn explore_resource_amount_halves_and_ceils() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.agents[0].stats = crate::stats::Stats {
            str: 0,
            agi: 50,
            wis: 0,
            sta: 0,
            luk: 0,
        };
        s.agents[0].job.grade = 0;
        let mut rng = Rng::new(1);
        let agent = &s.agents[0];
        let n = super::explore_resource_amount(&mut rng, agent, &cfg, false);
        // raw gain 2.0 → ceil(2/2) = 1
        assert!((n - 1.0).abs() < 1e-6);
    }

    #[test]
    fn explore_resource_pool_always_grants_at_least_one() {
        let cfg = GameConfig::default();
        for seed in 0..100u32 {
            let mut s = state_with(1);
            let mut rng = Rng::new(seed);
            let parts = explore_resource_pool(&mut s, &cfg, 0, &mut rng);
            assert!(!parts.is_empty(), "seed {seed}");
        }
    }

    #[test]
    fn new_agent_id_is_uuid_v7() {
        use uuid::Uuid;

        let id = crate::models::new_agent_id();
        let u = Uuid::parse_str(&id).unwrap();
        assert_eq!(u.get_version(), Some(uuid::Version::SortRand));
    }

    #[test]
    fn field_encounter_chance_scales_with_headcount() {
        let cfg = GameConfig::default();
        assert!((field_encounter_chance(1, &cfg) - 0.20).abs() < 1e-9);
        assert!((field_encounter_chance(2, &cfg) - 0.10).abs() < 1e-9);
        assert!((field_encounter_chance(3, &cfg) - 0.20 / 3.0).abs() < 1e-9);
        assert!((field_encounter_chance(4, &cfg) - 0.05).abs() < 1e-9);
        assert!((field_encounter_chance(20, &cfg) - 0.01).abs() < 1e-9);
        assert!((field_encounter_chance(50, &cfg) - 0.01).abs() < 1e-9);
    }

    #[test]
    fn recruit_ids_are_unique_after_exile() {
        use std::collections::HashSet;

        let cfg = GameConfig::default();
        let mut s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        let mut seen = HashSet::new();
        for seed in 0..3u32 {
            let recruit = random_recruit(&mut s, &cfg, &mut Rng::new(seed), 10);
            assert!(seen.insert(recruit.id.clone()));
            s.agents.push(recruit);
        }
        let exile_id = s.agents[1].id.clone();
        s.agents.retain(|a| a.id != exile_id);
        let recruit = random_recruit(&mut s, &cfg, &mut Rng::new(99), 10);
        assert!(!seen.contains(&recruit.id));
        s.agents.push(recruit.clone());
        assert_eq!(
            s.agents.iter().filter(|a| a.id == recruit.id).count(),
            1
        );
    }
}
