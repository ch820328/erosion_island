//! 資源與生存系統：每日消耗、玩家指令、被動產出。

use crate::config::GameConfig;
use crate::erosion::{apply_strain, StrainEvent};
use crate::items::CampItem;
use crate::memory::MemoryKind;
use crate::models::{Agent, GameState, PlayerAction, ProfessionSlot};
use crate::profession::{after_counterpart_work, after_protagonist_work, BaseLine, PostActionRoll};
use crate::profession::roll_self_discover_job;
use crate::shop::{apply_camp_bonuses_to_agent, ensure_crystal_stat_floors};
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
    /// 行動完成當下職業標籤（供日誌名稱右側顯示）。
    #[serde(rename = "speakerJob", skip_serializing_if = "Option::is_none")]
    pub speaker_job: Option<String>,
}

fn efficiency(agent: &Agent, config: &GameConfig) -> f64 {
    agent.efficiency(config)
}

fn work_efficiency(
    agent: &Agent,
    config: &GameConfig,
    weather: Weather,
    action: PlayerAction,
) -> f64 {
    efficiency(agent, config) * weather.work_multiplier(&config.weather, action)
}

fn scaled_work_gain(
    state: &GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent: &Agent,
    eff: f64,
    line: BaseLine,
    boost_level: u32,
    herbs: bool,
) -> f64 {
    let raw = if herbs {
        medical_work_gain(rng, agent, config, eff)
    } else {
        resource_work_gain(rng, agent, config, eff)
    };
    let mul = state.resource_output_multiplier(config, line, boost_level);
    finalize_work_gain(raw * mul)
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

/// `(基礎 + 能力/25) × 幸運倍率 × 效率`。
fn ability_scaled_gain(
    rng: &mut Rng,
    base: f64,
    ability: u16,
    luk: u8,
    eff: f64,
) -> f64 {
    (base + ability as f64 / 25.0) * luck_output_multiplier(rng, luk) * eff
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

/// 探索資源：基礎 × 職業總和 × 強化設施，最後 ÷2 無條件進位。
fn explore_resource_amount(
    state: &GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent: &Agent,
    line: BaseLine,
    boost_level: u32,
    herbs: bool,
) -> f64 {
    let raw = if herbs {
        medical_work_gain(rng, agent, config, 1.0)
    } else {
        resource_work_gain(rng, agent, config, 1.0)
    };
    let mul = state.resource_output_multiplier(config, line, boost_level);
    let gain = raw * mul;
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
    if result.ok {
        result.speaker_job = Some(state.agents[idx].job_label());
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
        speaker_job: None,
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
    let gain = scaled_work_gain(
        state,
        config,
        rng,
        agent,
        eff,
        BaseLine::Farmer,
        state.facilities.food_boosts,
        false,
    );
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
    let gain = scaled_work_gain(
        state,
        config,
        rng,
        agent,
        eff,
        BaseLine::Lumberjack,
        state.facilities.wood_boosts,
        false,
    );
    state.resources.wood += gain;
    ok_msg(&format!("【{}】伐木歸來，+{:.0} 木材", name, gain))
}

/// 修繕工作產量：與資源生產同公式，再 ÷2 無條件進位。
fn build_work_fort_gain(
    state: &GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent: &Agent,
    eff: f64,
) -> f64 {
    let production = scaled_work_gain(
        state,
        config,
        rng,
        agent,
        eff,
        BaseLine::Apprentice,
        state.facilities.wood_boosts,
        false,
    );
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
    let gain = build_work_fort_gain(state, config, rng, agent, eff);
    if gain <= 0.0 {
        return fail(&format!("【{}】修繕無成效。", name));
    }
    let fort = &mut state.resources.fortification;
    fort.repair(gain);
    ok_msg(&format!(
        "【{}】修繕勞動 +{:.0} 工事，{}/{}",
        name, gain, fort.current, fort.max
    ))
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
    let gain = scaled_work_gain(
        state,
        config,
        rng,
        agent,
        eff,
        BaseLine::Medical,
        state.facilities.herb_boosts,
        true,
    );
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
    let gain = scaled_work_gain(
        state,
        config,
        rng,
        agent,
        eff,
        BaseLine::Miner,
        state.facilities.stone_boosts,
        false,
    );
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
    let water_boosts = state.facilities.water_boosts;
    let gain = scaled_work_gain(
        state,
        config,
        rng,
        agent,
        eff,
        BaseLine::Water,
        water_boosts,
        false,
    );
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

fn parse_resource_gain(detail: &str, label: &str) -> Option<f64> {
    if !detail.contains(label) {
        return None;
    }
    for part in detail.split('+') {
        if !part.contains(label) {
            continue;
        }
        let num_str: String = part
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if let Ok(n) = num_str.parse::<f64>() {
            return Some(n);
        }
    }
    None
}

/// 多趟工作細節加總（資源合併；遭遇／失敗等非資源訊息保留）。
fn summarize_work_details(details: &[String]) -> Vec<String> {
    if details.is_empty() {
        return vec!["無成效".to_string()];
    }

    let mut food = 0.0;
    let mut wood = 0.0;
    let mut stone = 0.0;
    let mut water = 0.0;
    let mut herbs = 0.0;
    let mut fort = 0.0;
    let mut other: Vec<String> = Vec::new();

    for d in details {
        if let Some(n) = parse_resource_gain(d, "食物") {
            food += n;
        } else if let Some(n) = parse_resource_gain(d, "木材") {
            wood += n;
        } else if let Some(n) = parse_resource_gain(d, "石材") {
            stone += n;
        } else if let Some(n) = parse_resource_gain(d, "水源") {
            water += n;
        } else if let Some(n) = parse_resource_gain(d, "藥草") {
            herbs += n;
        } else if let Some(n) = parse_resource_gain(d, "工事") {
            fort += n;
        } else if !other.contains(d) {
            other.push(d.clone());
        }
    }

    let mut out = Vec::new();
    if food > 0.0 {
        out.push(format!("+{food:.0} 食物"));
    }
    if wood > 0.0 {
        out.push(format!("+{wood:.0} 木材"));
    }
    if stone > 0.0 {
        out.push(format!("+{stone:.0} 石材"));
    }
    if water > 0.0 {
        out.push(format!("+{water:.0} 水源"));
    }
    if herbs > 0.0 {
        out.push(format!("+{herbs:.0} 藥草"));
    }
    if fort > 0.0 {
        out.push(format!("+{fort:.0} 工事"));
    }
    out.extend(other);

    if out.is_empty() {
        out.push("無成效".to_string());
    }
    out
}

fn merge_sp_action_log(name: &str, head: &str, detail_parts: &[String], tier_msgs: &[String]) -> String {
    let mut parts = vec![head.to_string()];
    for d in detail_parts {
        parts.push(format!("「{d}」"));
    }
    for m in tier_msgs {
        parts.push(m.clone());
    }
    format!("【{name}】{}", parts.join(""))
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
    let mut turn_details: Vec<String> = Vec::with_capacity(attempts as usize);
    let mut recruited = None;
    let mut tier_msgs: Vec<String> = Vec::new();
    let mut job_discovered = None;
    let mut tier_up_msg = None;
    let mut grade_up_msg = None;
    let mut grade_up_tier = None;

    for _ in 1..=attempts {
        if !state.agents[agent_idx].alive {
            break;
        }
        let single = dispatch_work_once(state, agent_idx, config, rng, action, &name);
        let mut detail = work_log_detail(&name, &single.message);
        if single.ok {
            if let Some(msg) =
                try_recruit_encounter(state, config, rng, agent_idx, &mut recruited)
            {
                detail = format!("{detail}、{msg}");
            }
            if let Some(msg) = try_self_discover_profession(
                state,
                config,
                rng,
                agent_idx,
                &mut job_discovered,
            ) {
                detail = format!("{detail}、{msg}");
            }
        }
        turn_details.push(detail);

        if !single.ok {
            continue;
        }

        if let Some(injury) = try_field_injury(
            state,
            config,
            agent_idx,
            rng,
            state.current_day,
            state.loop_index,
            config.weather.work_injury_chance,
            action_label,
        ) {
            turn_details.push(injury.log_line);
            if injury.died {
                break;
            }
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
        if roll.tier_up_msg.is_some() || roll.grade_up_msg.is_some() {
            ensure_crystal_stat_floors(agent, &state.camp_upgrades, config);
        }
        if let Some(m) = roll.tier_up_msg {
            tier_up_msg = Some(m.clone());
            grade_up_tier = Some(agent.job.tier);
            tier_msgs.push(m);
        }
        if let Some(m) = roll.grade_up_msg {
            grade_up_msg = Some(m.clone());
            grade_up_tier = Some(agent.job.tier);
            tier_msgs.push(m);
        }
    }

    state.agents[agent_idx].sp = 0;

    let summaries = summarize_work_details(&turn_details);
    let head = format!("{action_label} {attempts} 次");
    let single = merge_sp_action_log(&name, &head, &summaries, &tier_msgs);

    let agent_id = state.agents[agent_idx].id.clone();
    CommandResult {
        ok: true,
        message: single.clone(),
        log_lines: Some(vec![single]),
        recruited,
        agent_id: Some(agent_id),
        tier_up: tier_up_msg,
        grade_up: grade_up_msg,
        grade_up_tier,
        job_discovered,
        speaker_job: None,
    }
}

/// 工作／探索共用：名額未滿時野外遭遇徵人（遇人必為無職業）。
fn try_recruit_encounter(
    state: &mut GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent_idx: usize,
    recruited: &mut Option<Agent>,
) -> Option<String> {
    if !state.can_recruit_companion(config.character.max_survivors) {
        return None;
    }
    let chance = field_encounter_chance(state.living_count(), config);
    if rng.next_f64() >= chance {
        return None;
    }
    let luk = state.agents[agent_idx].stats.luk;
    let recruit = random_recruit(state, config, rng, luk);
    let rname = recruit.name.clone();
    state.agents.push(recruit.clone());
    *recruited = Some(recruit);
    Some(format!("發現倖存者「{rname}」"))
}

/// 工作／探索共用：無職業夥伴每次 SP 獨立 roll 悟職率（`self_discover_chance`）。
fn try_self_discover_profession(
    state: &mut GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent_idx: usize,
    job_discovered: &mut Option<String>,
) -> Option<String> {
    let agent = &state.agents[agent_idx];
    if agent.is_protagonist || agent.job.line.is_some() {
        return None;
    }
    let Some(job) = roll_self_discover_job(&state.agents, rng, &config.profession) else {
        return None;
    };
    let line = job.line.expect("self discover always has line");
    let msg = format!("悟得職業：{}", line.label());
    let agent = &mut state.agents[agent_idx];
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
    let mut all_discoveries: Vec<String> = Vec::new();
    let mut recruited = None;
    let mut tier_msgs: Vec<String> = Vec::new();
    let mut job_discovered = None;
    let mut tier_up_msg = None;
    let mut grade_up_msg = None;
    let mut grade_up_tier = None;
    let mut sp_potion_consumed_in_run = false;

    for _ in 1..=attempts {
        if !state.agents[agent_idx].alive {
            break;
        }
        let turn = explore_single_turn(state, config, agent_idx, rng, day, loop_index);
        all_discoveries.extend(turn.discoveries);
        if turn.sp_potion_consumed {
            sp_potion_consumed_in_run = true;
        }
        if turn.agent_died {
            break;
        }
        if let Some(msg) = try_recruit_encounter(state, config, rng, agent_idx, &mut recruited) {
            all_discoveries.push(msg);
        }
        if let Some(msg) = try_self_discover_profession(
            state,
            config,
            rng,
            agent_idx,
            &mut job_discovered,
        ) {
            all_discoveries.push(msg);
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
                PlayerAction::Explore,
                config,
                rng,
            )
        };
        apply_promotion_rewards(agent, &roll);
        if roll.tier_up_msg.is_some() || roll.grade_up_msg.is_some() {
            ensure_crystal_stat_floors(agent, &state.camp_upgrades, config);
        }
        if let Some(m) = roll.tier_up_msg {
            tier_up_msg = Some(m.clone());
            grade_up_tier = Some(agent.job.tier);
            tier_msgs.push(m);
        }
        if let Some(m) = roll.grade_up_msg {
            grade_up_msg = Some(m.clone());
            grade_up_tier = Some(agent.job.tier);
            tier_msgs.push(m);
        }
    }

    state.agents[agent_idx].sp = 0;
    if sp_potion_consumed_in_run {
        state.agents[agent_idx].sp = state.agents[agent_idx].sp_max;
    }

    let detail_parts = if all_discoveries.is_empty() {
        vec!["一無所獲".to_string()]
    } else {
        all_discoveries
    };
    let head = format!("探索 {attempts} 次");
    let single = merge_sp_action_log(&name, &head, &detail_parts, &tier_msgs);

    let agent_id = state.agents[agent_idx].id.clone();

    CommandResult {
        ok: true,
        message: single.clone(),
        log_lines: Some(vec![single]),
        recruited,
        agent_id: Some(agent_id),
        tier_up: tier_up_msg,
        grade_up: grade_up_msg,
        grade_up_tier,
        job_discovered,
        speaker_job: None,
    }
}

struct ExploreTurnOutcome {
    discoveries: Vec<String>,
    sp_potion_consumed: bool,
    agent_died: bool,
}

struct FieldInjuryOutcome {
    died: bool,
    log_line: String,
}

/// 工作／探索受傷判定；回傳 log 播報（含扣血量或身亡）。
fn try_field_injury(
    state: &mut GameState,
    config: &GameConfig,
    agent_idx: usize,
    rng: &mut Rng,
    day: i64,
    loop_index: i64,
    injury_chance: f64,
    context: &str,
) -> Option<FieldInjuryOutcome> {
    let luk = state.agents[agent_idx].stats.luk;
    if !rng.roll_luck_bad(injury_chance, luk) {
        return None;
    }
    let wc = &config.weather;
    let pct = rng.biased_float(wc.field_injury_pct_min, wc.field_injury_pct_max, luk);
    let day_mult = config.field_injury_day_multiplier(day);
    let agent = &mut state.agents[agent_idx];
    let loss = agent.max_hp * pct * day_mult;
    let died = agent.apply_hp_loss(loss);
    apply_strain(agent, StrainEvent::DisasterInjury, config);
    let mem = if died {
        format!("第 {} 天，在{}時身亡。", day, context)
    } else {
        format!("第 {} 天，在{}時受傷。", day, context)
    };
    agent.memory.record(MemoryKind::Injured, day, loop_index, mem);
    let log_line = if died {
        format!("☠ {context}意外身亡（-{loss:.0} HP）")
    } else {
        format!("⚠ {context}受傷（-{loss:.0} HP）")
    };
    Some(FieldInjuryOutcome { died, log_line })
}

/// 單次探索判定（受傷／空手／解鎖／道具／資源；徵人見 `try_explore_recruit`）。
fn explore_single_turn(
    state: &mut GameState,
    config: &GameConfig,
    agent_idx: usize,
    rng: &mut Rng,
    day: i64,
    loop_index: i64,
) -> ExploreTurnOutcome {
    let luk = state.agents[agent_idx].stats.luk;
    let wc = &config.weather;
    let mut discoveries: Vec<String> = Vec::new();

    if let Some(injury) = try_field_injury(
        state,
        config,
        agent_idx,
        rng,
        day,
        loop_index,
        wc.explore_injury_chance,
        "迷霧森林探索",
    ) {
        discoveries.push(injury.log_line);
        return ExploreTurnOutcome {
            discoveries,
            sp_potion_consumed: false,
            agent_died: injury.died,
        };
    }

    if rng.roll_luck_bad(wc.explore_empty_chance, luk) {
        return ExploreTurnOutcome {
            discoveries,
            sp_potion_consumed: false,
            agent_died: false,
        };
    }

    if rng.roll_luck_good(wc.explore_river_chance, luk) {
        state.exploration.rivers_unlocked += 1;
        discoveries.push("發現河流！".to_string());
    }

    if rng.roll_luck_good(wc.explore_mine_chance, luk) {
        state.exploration.mines_unlocked += 1;
        discoveries.push("發現礦坑！".to_string());
    }

    let mut sp_potion_consumed = false;
    if rng.roll_luck_good(wc.explore_item_chance, luk) {
        let loot = explore_item_loot(state, config, rng, agent_idx);
        discoveries.push(loot.message);
        sp_potion_consumed = loot.sp_potion_consumed;
    }

    discoveries.extend(explore_resource_pool(state, config, agent_idx, rng));

    ExploreTurnOutcome {
        discoveries,
        sp_potion_consumed,
        agent_died: false,
    }
}

/// 野外遭遇觸發率：首人 20%，之後 `first_pct / 存活人數`，下限 `min_pct`。
fn field_encounter_chance(living_count: usize, config: &GameConfig) -> f64 {
    let wc = &config.weather;
    let n = living_count.max(1) as f64;
    (wc.explore_recruit_first_pct / n).max(wc.explore_recruit_min_pct)
}

struct ExploreItemLoot {
    message: String,
    sp_potion_consumed: bool,
}

#[derive(Clone, Copy)]
enum ExploreSalvage {
    Herbs,
    Stone,
}

/// 道具無法當場使用時，依探索資源公式折成營地資源（÷2 進位）。
fn explore_item_salvage(
    state: &mut GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent: &Agent,
    kind: ExploreSalvage,
) -> String {
    let f = &state.facilities;
    let (line, boost, herbs, label) = match kind {
        ExploreSalvage::Herbs => (BaseLine::Medical, f.herb_boosts, true, "藥草"),
        ExploreSalvage::Stone => (BaseLine::Miner, f.stone_boosts, false, "石材"),
    };
    let n = explore_resource_amount(state, config, rng, agent, line, boost, herbs);
    if n <= 0.0 {
        return format!("{label} +0");
    }
    match kind {
        ExploreSalvage::Herbs => state.inventory.herbs += n,
        ExploreSalvage::Stone => state.resources.stone += n,
    }
    format!("{label} +{:.0}", n)
}

fn resolve_explore_camp_item(
    state: &mut GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent_idx: usize,
    item: CampItem,
    found_label: &str,
) -> ExploreItemLoot {
    let agent = &mut state.agents[agent_idx];
    let agent_snap = agent.clone();
    match item {
        CampItem::Revival => {
            CampItem::Revival.add_one(&mut state.inventory);
            ExploreItemLoot {
                message: found_label.to_string(),
                sp_potion_consumed: false,
            }
        }
        CampItem::HpPotion => {
            if let Some(gain) = crate::items::apply_hp_potion_to_agent(agent) {
                ExploreItemLoot {
                    message: format!("{found_label}，HP 補滿（+{gain:.0}）"),
                    sp_potion_consumed: false,
                }
            } else {
                let salvage = explore_item_salvage(state, config, rng, &agent_snap, ExploreSalvage::Herbs);
                ExploreItemLoot {
                    message: format!("{found_label}（HP 已滿，化作{salvage}）"),
                    sp_potion_consumed: false,
                }
            }
        }
        CampItem::SpPotion => {
            if let Some(gain) = crate::items::apply_sp_potion_to_agent(agent) {
                ExploreItemLoot {
                    message: format!("{found_label}，SP 補滿（+{gain}）"),
                    sp_potion_consumed: true,
                }
            } else {
                ExploreItemLoot {
                    message: format!("{found_label}（SP 已滿）"),
                    sp_potion_consumed: false,
                }
            }
        }
        CampItem::Enhancement => {
            if let Some((axis, gained)) =
                crate::items::apply_enhancement_to_agent(agent, config, rng)
            {
                let label = crate::items::stat_axis_label(axis);
                ExploreItemLoot {
                    message: format!("{found_label}（+{gained}{label}）"),
                    sp_potion_consumed: false,
                }
            } else {
                let salvage = explore_item_salvage(state, config, rng, &agent_snap, ExploreSalvage::Stone);
                ExploreItemLoot {
                    message: format!("{found_label}（五維已滿，化作{salvage}）"),
                    sp_potion_consumed: false,
                }
            }
        }
        CampItem::StabilityPotion => {
            if let Some(gain) = crate::items::apply_stability_potion_to_agent(agent, config) {
                ExploreItemLoot {
                    message: format!("{found_label}，精神補滿（+{gain:.0}）"),
                    sp_potion_consumed: false,
                }
            } else {
                let salvage = explore_item_salvage(state, config, rng, &agent_snap, ExploreSalvage::Herbs);
                ExploreItemLoot {
                    message: format!("{found_label}（精神已滿，化作{salvage}）"),
                    sp_potion_consumed: false,
                }
            }
        }
    }
}

fn explore_item_loot(
    state: &mut GameState,
    config: &GameConfig,
    rng: &mut Rng,
    agent_idx: usize,
) -> ExploreItemLoot {
    let w = &config.weather;
    let revival = w.explore_item_revival_weight;
    let hp = w.explore_item_hp_weight;
    let sp = w.explore_item_sp_weight;
    let enh = w.explore_item_enhancement_weight;
    let stability = w.explore_item_stability_weight;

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
            return resolve_explore_camp_item(state, config, rng, agent_idx, item, msg);
        }
    }
    resolve_explore_camp_item(
        state,
        config,
        rng,
        agent_idx,
        CampItem::StabilityPotion,
        "找到安定藥",
    )
}

fn explore_resource_pool(
    state: &mut GameState,
    config: &GameConfig,
    agent_idx: usize,
    rng: &mut Rng,
) -> Vec<String> {
    let wc = &config.weather;
    let base_ch = wc.explore_resource_chance;
    let agent = state.agents[agent_idx].clone();
    let luk = agent.stats.luk;
    let f = &state.facilities;
    let mut parts = Vec::new();

    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(
            state,
            config,
            rng,
            &agent,
            BaseLine::Farmer,
            f.food_boosts,
            false,
        );
        state.resources.food += n;
        parts.push(format!("食物 +{:.0}", n));
    }
    if state.exploration.rivers_unlocked > 0 && rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(
            state,
            config,
            rng,
            &agent,
            BaseLine::Water,
            f.water_boosts,
            false,
        );
        state.resources.water += n;
        parts.push(format!("水源 +{:.0}", n));
    }
    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(
            state,
            config,
            rng,
            &agent,
            BaseLine::Lumberjack,
            f.wood_boosts,
            false,
        );
        state.resources.wood += n;
        parts.push(format!("木材 +{:.0}", n));
    }
    if state.exploration.mines_unlocked > 0 && rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(
            state,
            config,
            rng,
            &agent,
            BaseLine::Miner,
            f.stone_boosts,
            false,
        );
        state.resources.stone += n;
        parts.push(format!("石材 +{:.0}", n));
    }
    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(
            state,
            config,
            rng,
            &agent,
            BaseLine::Medical,
            f.herb_boosts,
            true,
        );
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
    let agent = state.agents[agent_idx].clone();
    let f = &state.facilities;
    match pick {
        ForcedResource::Food => {
            let n = explore_resource_amount(
                state,
                config,
                rng,
                &agent,
                BaseLine::Farmer,
                f.food_boosts,
                false,
            );
            state.resources.food += n;
            format!("食物 +{:.0}", n)
        }
        ForcedResource::Water => {
            let n = explore_resource_amount(
                state,
                config,
                rng,
                &agent,
                BaseLine::Water,
                f.water_boosts,
                false,
            );
            state.resources.water += n;
            format!("水源 +{:.0}", n)
        }
        ForcedResource::Wood => {
            let n = explore_resource_amount(
                state,
                config,
                rng,
                &agent,
                BaseLine::Lumberjack,
                f.wood_boosts,
                false,
            );
            state.resources.wood += n;
            format!("木材 +{:.0}", n)
        }
        ForcedResource::Stone => {
            let n = explore_resource_amount(
                state,
                config,
                rng,
                &agent,
                BaseLine::Miner,
                f.stone_boosts,
                false,
            );
            state.resources.stone += n;
            format!("石材 +{:.0}", n)
        }
        ForcedResource::Herbs => {
            let n = explore_resource_amount(
                state,
                config,
                rng,
                &agent,
                BaseLine::Medical,
                f.herb_boosts,
                true,
            );
            state.inventory.herbs += n;
            format!("藥草 +{:.0}", n)
        }
    }
}

/// 前端詳情：對口工作名稱與單次 SP 產量區間（含幸運浮動；不含探索命中機率）。
#[derive(Clone, Debug, serde::Serialize)]
pub struct WorkOutputPreview {
    #[serde(rename = "actionLabel")]
    pub action_label: String,
    pub resource: String,
    pub min: u32,
    pub max: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

struct OutputParams {
    line: BaseLine,
    herbs: bool,
    resource: &'static str,
}

fn output_params(action: PlayerAction) -> Option<OutputParams> {
    Some(match action {
        PlayerAction::Gather => OutputParams {
            line: BaseLine::Farmer,
            herbs: false,
            resource: "食物",
        },
        PlayerAction::ChopWood => OutputParams {
            line: BaseLine::Lumberjack,
            herbs: false,
            resource: "木材",
        },
        PlayerAction::Mine => OutputParams {
            line: BaseLine::Miner,
            herbs: false,
            resource: "石材",
        },
        PlayerAction::DrawWater => OutputParams {
            line: BaseLine::Water,
            herbs: false,
            resource: "水源",
        },
        PlayerAction::Herbalism => OutputParams {
            line: BaseLine::Medical,
            herbs: true,
            resource: "藥草",
        },
        PlayerAction::Build => OutputParams {
            line: BaseLine::Apprentice,
            herbs: false,
            resource: "工事",
        },
        PlayerAction::Explore => OutputParams {
            line: BaseLine::Farmer,
            herbs: false,
            resource: "野外資源（單項）",
        },
    })
}

fn scaled_raw_bounds(agent: &Agent, config: &GameConfig, eff: f64, herbs: bool) -> (f64, f64) {
    let grade = work_grade(agent);
    let base = config.economy.work_grade_base(grade);
    let ability = if herbs {
        agent.stats.sta as u16
    } else {
        physical_ability(&agent.stats, grade)
    };
    let core = base + ability as f64 / 25.0;
    let luk = agent.stats.luk as f64;
    let min = core * eff;
    let max = core * (1.0 + luk / 100.0) * eff;
    (min, max)
}

fn work_gain_bounds(
    state: &GameState,
    config: &GameConfig,
    agent: &Agent,
    action: PlayerAction,
    eff: f64,
) -> (u32, u32) {
    let params = output_params(action).expect("work action");
    let boost = facility_boost_level(state, params.line);
    let (raw_min, raw_max) = scaled_raw_bounds(agent, config, eff, params.herbs);
    let mul = state.resource_output_multiplier(config, params.line, boost);
    (
        finalize_work_gain(raw_min * mul) as u32,
        finalize_work_gain(raw_max * mul) as u32,
    )
}

fn explore_item_bounds(
    state: &GameState,
    config: &GameConfig,
    agent: &Agent,
    line: BaseLine,
    boost: u32,
    herbs: bool,
) -> (u32, u32) {
    let (raw_min, raw_max) = scaled_raw_bounds(agent, config, 1.0, herbs);
    let mul = state.resource_output_multiplier(config, line, boost);
    let min_raw = raw_min * mul;
    let max_raw = raw_max * mul;
    let min = if min_raw <= 0.0 {
        0.0
    } else {
        (min_raw / 2.0).ceil()
    };
    let max = if max_raw <= 0.0 {
        0.0
    } else {
        (max_raw / 2.0).ceil()
    };
    (min as u32, max as u32)
}

fn facility_boost_level(state: &GameState, line: BaseLine) -> u32 {
    let f = &state.facilities;
    match line {
        BaseLine::Farmer => f.food_boosts,
        BaseLine::Lumberjack => f.wood_boosts,
        BaseLine::Miner => f.stone_boosts,
        BaseLine::Water => f.water_boosts,
        BaseLine::Medical => f.herb_boosts,
        BaseLine::Apprentice => f.wood_boosts,
        BaseLine::Wanderer => 0,
    }
}

fn explore_resource_bounds(state: &GameState, config: &GameConfig, agent: &Agent) -> (u32, u32) {
    let f = &state.facilities;
    let mut mins = Vec::new();
    let mut maxs = Vec::new();
    let mut push = |line: BaseLine, boost: u32, herbs: bool, available: bool| {
        if !available {
            return;
        }
        let (a, b) = explore_item_bounds(state, config, agent, line, boost, herbs);
        if b > 0 {
            mins.push(a.max(1));
            maxs.push(b);
        }
    };
    push(
        BaseLine::Farmer,
        f.food_boosts,
        false,
        true,
    );
    push(
        BaseLine::Water,
        f.water_boosts,
        false,
        state.exploration.rivers_unlocked > 0,
    );
    push(
        BaseLine::Lumberjack,
        f.wood_boosts,
        false,
        true,
    );
    push(
        BaseLine::Miner,
        f.stone_boosts,
        false,
        state.exploration.mines_unlocked > 0,
    );
    push(
        BaseLine::Medical,
        f.herb_boosts,
        true,
        true,
    );
    if maxs.is_empty() {
        return (0, 0);
    }
    (*mins.iter().min().unwrap(), *maxs.iter().max().unwrap())
}

fn build_gain_bounds(
    state: &GameState,
    config: &GameConfig,
    agent: &Agent,
    eff: f64,
) -> (u32, u32) {
    let (prod_min, prod_max) = work_gain_bounds(
        state,
        config,
        agent,
        PlayerAction::Build,
        eff,
    );
    let min = if prod_min == 0 {
        0
    } else {
        ((prod_min as f64) / 2.0).ceil() as u32
    };
    let max = if prod_max == 0 {
        0
    } else {
        ((prod_max as f64) / 2.0).ceil() as u32
    };
    (min, max)
}

pub fn work_output_preview(
    state: &GameState,
    config: &GameConfig,
    agent: &Agent,
) -> Option<WorkOutputPreview> {
    if agent.is_protagonist {
        return None;
    }
    let action = if agent.job.line.is_none() {
        PlayerAction::Explore
    } else {
        agent.job.counterpart_action()?
    };
    let eff = work_efficiency(agent, config, state.weather, action);
    let action_label = agent.action_label(action).to_string();
    let params = output_params(action)?;

    match action {
        PlayerAction::Explore => {
            let (min, max) = explore_resource_bounds(state, config, agent);
            Some(WorkOutputPreview {
                action_label,
                resource: params.resource.to_string(),
                min,
                max,
                note: Some(
                    "每次 SP 各資源獨立判定命中；含道具掉落".to_string(),
                ),
            })
        }
        PlayerAction::Build => {
            let mut note = None;
            if state.resources.fortification.current >= state.resources.fortification.max {
                note = Some("工事已滿時自動改探索".to_string());
            }
            let (min, max) = build_gain_bounds(state, config, agent, eff);
            Some(WorkOutputPreview {
                action_label,
                resource: params.resource.to_string(),
                min,
                max,
                note,
            })
        }
        PlayerAction::Mine => {
            let note = if state.exploration.mines_unlocked == 0 {
                Some("需先探索解鎖礦坑".to_string())
            } else {
                None
            };
            let (min, max) = work_gain_bounds(state, config, agent, action, eff);
            Some(WorkOutputPreview {
                action_label,
                resource: params.resource.to_string(),
                min,
                max,
                note,
            })
        }
        _ => {
            let (min, max) = work_gain_bounds(state, config, agent, action, eff);
            Some(WorkOutputPreview {
                action_label,
                resource: params.resource.to_string(),
                min,
                max,
                note: None,
            })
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
        speaker_job: None,
    }
}

fn random_recruit(state: &mut GameState, config: &GameConfig, rng: &mut Rng, _explorer_luk: u8) -> Agent {
    let (name, gender) = crate::names::roll_unique_name(&state.used_names, rng)
        .unwrap_or_else(|| crate::names::fallback_name(&state.used_names, state.agents.len(), rng));
    state.register_name(name.clone());
    let id = crate::models::new_agent_id();
    let mut a = Agent::random(id, name, gender, config, rng);
    a.job = ProfessionSlot::none();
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
    fn gather_consumes_all_sp_and_reports_merged_summary() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        let job = ProfessionSlot::with_line(BaseLine::Farmer, 0);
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
        assert_eq!(r.log_lines.as_ref().unwrap().len(), 1);
        assert!(s.resources.food > food_before);
        assert!(r.message.contains("3 次"));
        assert!(!r.message.contains("第1次"));
        assert!(r.message.contains("食物"));
    }

    #[test]
    fn explore_consumes_all_sp_and_reports_discoveries_after_run() {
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
        assert!(r.message.contains("探索 3 次"));
        assert!(!r.message.contains("第1次："));
        let lines = r.log_lines.expect("explore log_lines");
        assert_eq!(lines.len(), 1, "explore should emit one merged log line");
        assert!(lines[0].contains("探索 3 次"));
        assert!(
            lines[0].contains('「') && lines[0].contains('」'),
            "expected quoted discoveries in merged line"
        );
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
        // base 1 + agi/25 = 3.0, luck mult 1.0
        assert!((gain - 3.0).abs() < 1e-6);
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
        let n = super::explore_resource_amount(
            &s,
            &cfg,
            &mut rng,
            agent,
            BaseLine::Farmer,
            0,
            false,
        );
        // raw gain 3.0 → ceil(3/2) = 2
        assert!((n - 2.0).abs() < 1e-6);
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

    #[test]
    fn self_discover_each_sp_without_encounter_gate_when_roster_full() {
        let mut cfg = GameConfig::default();
        cfg.profession.self_discover_chance = 1.0;
        cfg.character.max_survivors = 1;
        let mut s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        s.agents.push(Agent::random(
            "c0",
            "夥伴0",
            Gender::Male,
            &cfg,
            &mut Rng::new(1),
        ));
        let mut jobless = Agent::random(
            "w0",
            "流浪者",
            Gender::Female,
            &cfg,
            &mut Rng::new(2),
        );
        jobless.job = ProfessionSlot::none();
        jobless.sp = 5;
        s.agents.push(jobless);
        assert!(!s.can_recruit_companion(cfg.character.max_survivors));

        let mut rng = Rng::new(42);
        let r = execute_action(
            &mut s,
            &cfg,
            "w0",
            PlayerAction::Explore,
            &mut rng,
            1,
            0,
        );
        assert!(r.ok);
        let agent = s.agents.iter().find(|a| a.id == "w0").unwrap();
        assert!(agent.job.line.is_some(), "100% self discover on first SP");
        assert!(r.message.contains("悟得職業"));
    }

    #[test]
    fn protagonist_explore_can_recruit_first_companion() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_recruit_first_pct = 1.0;
        cfg.weather.explore_recruit_min_pct = 1.0;
        let mut s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        let pid = s.agents[0].id.clone();
        s.agents[0].sp = 1;
        assert!(s.can_recruit_companion(cfg.character.max_survivors));
        assert_eq!(s.companion_count(), 0);

        let mut rng = Rng::new(7);
        let r = execute_action(
            &mut s,
            &cfg,
            &pid,
            PlayerAction::Explore,
            &mut rng,
            1,
            0,
        );
        assert!(r.ok, "{}", r.message);
        assert_eq!(s.companion_count(), 1, "protagonist explore should recruit");
        assert!(r.recruited.is_some());
        assert!(r.message.contains("發現倖存者"));
        assert!(
            r.recruited.as_ref().unwrap().job.line.is_none(),
            "explore recruit must be jobless"
        );
    }

    #[test]
    fn explore_sp_potion_refills_sp_after_run() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_empty_chance = 0.0;
        cfg.weather.explore_item_chance = 1.0;
        cfg.weather.explore_item_revival_weight = 0.0;
        cfg.weather.explore_item_hp_weight = 0.0;
        cfg.weather.explore_item_sp_weight = 1.0;
        cfg.weather.explore_item_enhancement_weight = 0.0;
        cfg.weather.explore_item_stability_weight = 0.0;
        let mut s = state_with(1);
        s.agents[0].sp = 5;
        s.agents[0].sp_max = 10;
        let mut rng = Rng::new(123);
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
        assert_eq!(s.agents[0].sp, 10, "SP potion found during explore should leave SP full");
        assert_eq!(s.inventory.sp_potions, 0, "explore SP potion is consumed on the spot");
        assert!(r.message.contains("SP 補滿"));
    }

    #[test]
    fn explore_enhancement_potion_consumed_on_find() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_empty_chance = 0.0;
        cfg.weather.explore_item_chance = 1.0;
        cfg.weather.explore_item_revival_weight = 0.0;
        cfg.weather.explore_item_hp_weight = 0.0;
        cfg.weather.explore_item_sp_weight = 0.0;
        cfg.weather.explore_item_enhancement_weight = 1.0;
        cfg.weather.explore_item_stability_weight = 0.0;
        let mut s = state_with(1);
        let before = s.agents[0].stats.clone();
        let mut rng = Rng::new(456);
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
        assert_eq!(s.inventory.enhancement_potions, 0);
        let after = &s.agents[0].stats;
        assert!(
            after.str > before.str
                || after.agi > before.agi
                || after.wis > before.wis
                || after.sta > before.sta
                || after.luk > before.luk,
            "enhancement should boost a stat on the spot"
        );
        assert!(r.message.contains("找到增強藥水（+"));
        assert!(r.message.contains("力量")
            || r.message.contains("敏捷")
            || r.message.contains("智慧")
            || r.message.contains("體力")
            || r.message.contains("運氣"));
    }

    #[test]
    fn explore_enhancement_salvages_when_stats_capped() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_empty_chance = 0.0;
        cfg.weather.explore_item_chance = 1.0;
        cfg.weather.explore_item_enhancement_weight = 1.0;
        cfg.weather.explore_item_revival_weight = 0.0;
        cfg.weather.explore_item_hp_weight = 0.0;
        cfg.weather.explore_item_sp_weight = 0.0;
        cfg.weather.explore_item_stability_weight = 0.0;
        let mut s = state_with(1);
        let cap = cfg.character.max_stat_cap();
        s.agents[0].stats = crate::stats::Stats {
            str: cap,
            agi: cap,
            wis: cap,
            sta: cap,
            luk: cap,
        };
        s.agents[0].max_stats = s.agents[0].stats;
        s.agents[0].job.tier = 10;
        let stone_before = s.resources.stone;
        let mut rng = Rng::new(789);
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
        assert_eq!(s.inventory.enhancement_potions, 0);
        assert!(s.resources.stone > stone_before);
        assert!(r.message.contains("化作石材"));
    }

    #[test]
    fn explore_sp_potion_no_salvage_when_sp_full() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_empty_chance = 0.0;
        cfg.weather.explore_item_chance = 1.0;
        cfg.weather.explore_item_sp_weight = 1.0;
        cfg.weather.explore_item_revival_weight = 0.0;
        cfg.weather.explore_item_hp_weight = 0.0;
        cfg.weather.explore_item_enhancement_weight = 0.0;
        cfg.weather.explore_item_stability_weight = 0.0;
        cfg.weather.explore_resource_chance = 0.0;
        let mut s = state_with(1);
        s.agents[0].sp = s.agents[0].sp_max;
        let mut rng = Rng::new(321);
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
        assert_eq!(s.inventory.sp_potions, 0);
        assert!(r.message.contains("SP 已滿"));
        assert!(!r.message.contains("化作"));
    }

    #[test]
    fn work_can_recruit_when_encounter_hits() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_recruit_first_pct = 1.0;
        cfg.weather.explore_recruit_min_pct = 1.0;
        let mut s = GameState::new(vec![Agent::protagonist(&cfg)], &cfg);
        let pid = s.agents[0].id.clone();
        s.agents[0].sp = 1;
        let mut rng = Rng::new(11);
        let r = execute_action(
            &mut s,
            &cfg,
            &pid,
            PlayerAction::Gather,
            &mut rng,
            1,
            0,
        );
        assert!(r.ok);
        assert_eq!(s.companion_count(), 1);
        assert!(r.recruited.is_some());
        assert!(r.recruited.as_ref().unwrap().job.line.is_none());
    }

    #[test]
    fn work_output_preview_shows_action_and_bounds() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.agents[0].job = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        s.agents[0].stats.luk = 0;
        let preview = super::work_output_preview(&s, &cfg, &s.agents[0]).unwrap();
        assert_eq!(preview.action_label, "採集");
        assert_eq!(preview.resource, "食物");
        assert!(preview.max >= preview.min);
        assert!(preview.min >= 1);
    }

    #[test]
    fn explore_injury_can_kill() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_injury_chance = 1.0;
        cfg.weather.explore_empty_chance = 1.0;
        let mut s = state_with(1);
        s.agents[0].hp = 5.0;
        s.agents[0].max_hp = 100.0;
        let mut rng = Rng::new(1);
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
        assert!(!s.agents[0].alive);
        assert_eq!(s.agents[0].hp, 0.0);
    }

    #[test]
    fn revival_items_have_no_cap() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_empty_chance = 0.0;
        cfg.weather.explore_item_chance = 1.0;
        cfg.weather.explore_item_revival_weight = 1.0;
        cfg.weather.explore_item_hp_weight = 0.0;
        cfg.weather.explore_item_sp_weight = 0.0;
        cfg.weather.explore_item_enhancement_weight = 0.0;
        cfg.weather.explore_item_stability_weight = 0.0;
        let mut s = state_with(1);
        s.agents[0].sp = 1;
        s.inventory.revival_items = 5;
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
        assert_eq!(s.inventory.revival_items, 6);
        assert!(!r.message.contains("化作"));
    }

    #[test]
    fn work_injury_can_kill() {
        let mut cfg = GameConfig::default();
        cfg.weather.work_injury_chance = 1.0;
        let mut s = state_with(1);
        s.agents[0].job = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        s.agents[0].sp = 1;
        s.agents[0].hp = 1.0;
        s.agents[0].max_hp = 100.0;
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
        assert!(!s.agents[0].alive);
    }

    #[test]
    fn field_injury_damage_scales_with_day() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_injury_chance = 1.0;
        cfg.weather.explore_empty_chance = 1.0;
        cfg.weather.field_injury_day_bonus_max = 1.0;

        let mut early = state_with(1);
        early.agents[0].hp = 1000.0;
        early.agents[0].max_hp = 1000.0;
        early.agents[0].sp = 1;
        let mut late = early.clone();
        let mut rng = Rng::new(99);
        execute_action(
            &mut early,
            &cfg,
            "a0",
            PlayerAction::Explore,
            &mut rng,
            1,
            0,
        );
        execute_action(
            &mut late,
            &cfg,
            "a0",
            PlayerAction::Explore,
            &mut Rng::new(99),
            365,
            0,
        );
        assert!(late.agents[0].hp < early.agents[0].hp);
    }

    #[test]
    fn field_injury_appears_in_action_log() {
        let mut cfg = GameConfig::default();
        cfg.weather.explore_injury_chance = 1.0;
        cfg.weather.explore_empty_chance = 1.0;
        let mut s = state_with(1);
        s.agents[0].sp = 1;
        let r = execute_action(
            &mut s,
            &cfg,
            "a0",
            PlayerAction::Explore,
            &mut Rng::new(5),
            1,
            0,
        );
        assert!(r.ok);
        let log = r.log_lines.unwrap().join("");
        assert!(log.contains("受傷") || log.contains("身亡"));
    }

    #[test]
    fn self_discover_respects_profession_line_cap() {
        let mut cfg = GameConfig::default();
        cfg.profession.self_discover_chance = 1.0;
        cfg.profession.max_per_profession_line = 7;
        let mut s = state_with(1);
        for i in 0..7 {
            let mut a = Agent::random(
                format!("f{i}"),
                format!("農{i}"),
                Gender::Male,
                &cfg,
                &mut Rng::new(i as u32 + 100),
            );
            a.job = ProfessionSlot::with_line(BaseLine::Farmer, 0);
            s.agents.push(a);
        }
        assert_eq!(s.alive_count_on_line(BaseLine::Farmer), 7);
        s.agents[0].sp = 1;
        let mut rng = Rng::new(1);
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
        assert_eq!(s.alive_count_on_line(BaseLine::Farmer), 7);
        if let Some(line) = s.agents[0].job.line {
            assert_ne!(line, BaseLine::Farmer);
        }
    }
}
