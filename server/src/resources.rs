//! 資源與生存系統：每日消耗、玩家指令、被動產出。

use crate::config::GameConfig;
use crate::erosion::{apply_strain, StrainEvent};
use crate::items::CampItem;
use crate::memory::MemoryKind;
use crate::models::{Agent, GameState, PlayerAction};
use crate::profession::{after_counterpart_work, after_protagonist_work};
use crate::profession::roll_recruit_job;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier_up: Option<String>,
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

/// 工作產出：base × U(0.5, 1 + 5%×能力)，幸運偏向區間。
fn work_resource_gain(
    rng: &mut Rng,
    base: f64,
    stat: u8,
    luk: u8,
    eff: f64,
) -> f64 {
    let hi = 1.0 + 0.05 * stat as f64;
    let factor = rng.biased_float(0.5, hi, luk);
    base * factor * eff
}

/// 工作資源入庫：向下取整；有產出時至少 +1（與探索一致，避免取整後顯示 +0）。
fn finalize_work_gain(gain: f64) -> f64 {
    if gain <= 0.0 {
        return 0.0;
    }
    gain.floor().max(1.0)
}

/// 探索資源：對口 base × scale × U(0.5,1)，命中時至少 1。
fn explore_resource_amount(
    rng: &mut Rng,
    work_base: f64,
    scale: f64,
    luk: u8,
) -> f64 {
    let factor = rng.biased_float(0.5, 1.0, luk);
    (work_base * scale * factor).max(1.0).round()
}

fn explore_herb_amount(rng: &mut Rng, scale: f64, luk: u8) -> f64 {
    let factor = rng.biased_float(0.5, 1.0, luk);
    (scale * factor).max(0.5).round().max(1.0)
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

    let food_need = pop * config.economy.food_per_capita * state.weather.food_consumption_mult(&config.weather);
    let farm_water = state.facilities.farms as f64 * config.economy.farm_water_per_day;
    let water_need = pop * config.economy.water_per_capita * state.weather.water_consumption_mult(&config.weather)
        + farm_water;
    state.resources.food -= food_need;
    state.resources.water -= water_need;

    state.resources.wood *= state.weather.wood_stock_mult(&config.weather);
    state.resources.stone *= state.weather.stone_stock_mult(&config.weather);

    let decay = config.economy.wood_decay_per_day;
    state.resources.wood = (state.resources.wood - decay).max(0.0);
    if decay > 0.0 && state.resources.wood > 0.0 {
        events.push(format!("木材受潮腐朽 -{:.0}", decay));
    }

    let fed = state.resources.food >= 0.0;
    let watered = state.resources.water >= 0.0;
    if !fed {
        state.resources.food = 0.0;
    }
    if !watered {
        state.resources.water = 0.0;
    }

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

    for i in 0..state.agents.len() {
        if !state.agents[i].alive {
            continue;
        }
        let agent = &mut state.agents[i];

        if !fed {
            agent.days_starving += 1;
            let mult = config
                .erosion
                .mental_hp_mult(agent.mental, &config.character);
            let loss = config.erosion.unfed_max_hp_loss * mult;
            agent.max_hp = (agent.max_hp - loss).max(config.erosion.max_hp_floor);
            agent.hp = agent.hp.min(agent.max_hp);
            if agent.days_starving >= config.character.starvation_days {
                let broke = apply_strain(agent, StrainEvent::Starvation, config);
                agent.memory.record(
                    MemoryKind::Starved,
                    day,
                    loop_index,
                    format!("第 {} 天，已連纓挨餓 {} 天。", day, agent.days_starving),
                );
                if broke {
                    events.push(format!("🧠 {} 因長期挨餓精神崩潰", agent.name));
                }
            }
        }

        if !watered {
            agent.days_thirsty += 1;
            if agent.days_thirsty >= config.character.thirst_breakdown_days {
                let broke = apply_strain(agent, StrainEvent::Starvation, config);
                if broke {
                    events.push(format!("🧠 {} 因脫水精神崩潰", agent.name));
                }
            }
        }
    }

    // 新一天 SP 恢復：3 + 隨機(0～體力/5)，不超過 sp_max
    for a in &mut state.agents {
        if a.alive {
            a.regen_sp(config, rng);
        }
    }

    state.floor_economy();
    events
}

fn pre_action_check(agent: &Agent, action: PlayerAction, config: &GameConfig) -> Option<String> {
    if !agent.can_work() && action != PlayerAction::Rest {
        return Some("精神崩潰，無法工作。".to_string());
    }
    if action.costs_sp() && agent.sp == 0 {
        return Some("SP 不足，今日無法再工作。".to_string());
    }
    if action == PlayerAction::Rest {
        if agent.worked_today {
            return Some("今日已工作過，無法休整。".to_string());
        }
        if agent.rested_today {
            return Some("今日已休整過。".to_string());
        }
    } else if agent.rested_today {
        return Some("今日已休整，無法再工作。".to_string());
    }
    if !agent.can_do_action(action) {
        return Some(format!("職業限制，無法執行「{}」。", agent.action_label(action)));
    }
    if action != PlayerAction::Rest && agent.efficiency(config) <= 0.0 {
        return Some(format!(
            "精神狀態為「{}」，無法有效工作（請休整或服用安定藥）。",
            agent.mental_state.label()
        ));
    }
    if matches!(action, PlayerAction::Intel)
        && matches!(
            agent.mental_state,
            crate::models::MentalState::Paranoid | crate::models::MentalState::Broken
        )
    {
        return Some("精神狀態無法進行情報工作。".to_string());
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

    let name = state.agents[idx].name.clone();
    let mut result = match action {
        PlayerAction::Gather => cmd_gather(state, idx, config, rng, &name),
        PlayerAction::Hunt => cmd_hunt(state, idx, config, rng, &name),
        PlayerAction::ChopWood => cmd_chop(state, idx, config, rng, &name),
        PlayerAction::Build => cmd_build(state, idx, config, &name),
        PlayerAction::Rest => cmd_rest(state, idx, config, &name),
        PlayerAction::Explore => cmd_explore(state, config, idx, rng, day, loop_index),
        PlayerAction::Mine => cmd_mine(state, idx, config, rng, &name),
        PlayerAction::CarryWater => cmd_carry_water(state, idx, config, rng, &name),
        PlayerAction::DrawWater => cmd_draw_water(state, idx, config, rng, &name),
        PlayerAction::Intel => cmd_intel(state, idx, config, &name),
        PlayerAction::Repair => cmd_repair(state, idx, config, &name),
    };

    if result.ok {
        let agent = &mut state.agents[idx];
        if action == PlayerAction::Explore {
            agent.worked_today = true;
        } else if action.costs_sp() {
            agent.sp = agent.sp.saturating_sub(1);
            agent.worked_today = true;
        } else if action == PlayerAction::Rest {
            agent.rested_today = true;
        }

        if action != PlayerAction::Explore {
            let cap = config.character.stat_cap;
            let is_protagonist = agent.is_protagonist;
            let roll = if is_protagonist {
                after_protagonist_work(
                    &mut agent.job,
                    &mut agent.stats,
                    &mut agent.max_stats,
                    config,
                    rng,
                    cap,
                )
            } else {
                after_counterpart_work(
                    &mut agent.job,
                    &mut agent.stats,
                    &mut agent.max_stats,
                    action,
                    config,
                    rng,
                    cap,
                )
            };
            if let Some(m) = roll.tier_up_msg {
                result.tier_up = Some(m.clone());
                result.message.push_str(&format!("｜{}", m));
            }
            if let Some(m) = roll.grade_up_msg {
                result.tier_up = Some(m.clone());
                result.message.push_str(&format!("｜{}", m));
            }
            if let Some(m) = roll.discover_msg {
                result.job_discovered = Some(m.clone());
                result.message.push_str(&format!("｜{}", m));
            }
        }
        state.recompute_passive_rates(config);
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
        tier_up: None,
        job_discovered: None,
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
    let gain = finalize_work_gain(work_resource_gain(
        rng,
        config.economy.gather_food_base,
        agent.stats.agi,
        agent.stats.luk,
        eff,
    ));
    state.resources.food += gain;
    ok_msg(&format!("【{}】採集歸來，+{:.0} 食物", name, gain))
}

fn cmd_hunt(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    name: &str,
) -> CommandResult {
    let agent = &state.agents[idx];
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::Hunt);
    let gain = finalize_work_gain(work_resource_gain(
        rng,
        config.economy.hunt_food_base,
        agent.stats.str,
        agent.stats.luk,
        eff,
    ));
    state.resources.food += gain;
    ok_msg(&format!("【{}】狩獵歸來，+{:.0} 食物", name, gain))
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
    let gain = finalize_work_gain(work_resource_gain(
        rng,
        config.economy.chop_wood_base,
        agent.stats.str,
        agent.stats.luk,
        eff,
    ));
    state.resources.wood += gain;
    ok_msg(&format!("【{}】伐木歸來，+{:.0} 木材", name, gain))
}

fn cmd_build(state: &mut GameState, idx: usize, config: &GameConfig, name: &str) -> CommandResult {
    let agent = &state.agents[idx];
    let cost = config.economy.build_wood_cost;
    if state.resources.wood < cost {
        return fail(&format!(
            "【{}】木材不足（需 {:.0}，現有 {:.0}）",
            name, cost, state.resources.wood
        ));
    }
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::Build);
    let mut gain = config.economy.build_fort_gain * eff;
    if agent.job.is_engineer_build() {
        gain *= config.economy.engineer_fort_multiplier;
    }
    gain *= 0.5 + agent.stats.wis as f64 / 20.0;
    state.resources.wood -= cost;
    let fort = &mut state.resources.fortification;
    fort.add(gain);
    ok_msg(&format!(
        "【{}】修繕工事，-{:.0} 木材、工事 {}/{}",
        name, cost, fort.current, fort.max
    ))
}

fn cmd_rest(state: &mut GameState, idx: usize, config: &GameConfig, name: &str) -> CommandResult {
    let agent = &mut state.agents[idx];
    agent.apply_rest(config);
    ok_msg(&format!("【{}】休整一日，恢復體力與精神", name))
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
    let gain = finalize_work_gain(work_resource_gain(
        rng,
        config.economy.mine_stone_base,
        agent.stats.str,
        agent.stats.luk,
        eff,
    ));
    state.resources.stone += gain;
    ok_msg(&format!("【{}】挖礦歸來，+{:.0} 石材", name, gain))
}

fn cmd_carry_water(
    state: &mut GameState,
    idx: usize,
    config: &GameConfig,
    rng: &mut Rng,
    name: &str,
) -> CommandResult {
    let agent = &state.agents[idx];
    if state.exploration.rivers_unlocked == 0 {
        return fail("尚未探索到河流，無法運水。");
    }
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::CarryWater);
    let gain = finalize_work_gain(work_resource_gain(
        rng,
        config.economy.carry_water_base,
        agent.stats.sta,
        agent.stats.luk,
        eff,
    ));
    state.resources.water += gain;
    ok_msg(&format!("【{}】採水歸來，+{:.0} 水源", name, gain))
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
    let gain = finalize_work_gain(work_resource_gain(
        rng,
        config.economy.draw_water_base,
        agent.stats.wis,
        agent.stats.luk,
        eff,
    ));
    state.resources.water += gain;
    ok_msg(&format!("【{}】引水入營，+{:.0} 水源", name, gain))
}

fn cmd_intel(state: &mut GameState, idx: usize, config: &GameConfig, name: &str) -> CommandResult {
    let agent = &mut state.agents[idx];
    let mult = state
        .weather
        .work_multiplier(&config.weather, PlayerAction::Intel);
    agent.mental = (agent.mental + 2.0 * mult).min(100.0);
    ok_msg(&format!("【{}】整理情報，精神略為安定", name))
}

fn cmd_repair(state: &mut GameState, idx: usize, config: &GameConfig, name: &str) -> CommandResult {
    let agent = &state.agents[idx];
    let cost = config.economy.build_wood_cost * 0.5;
    if state.resources.wood < cost {
        return fail(&format!("【{}】木材不足修繕", name));
    }
    state.resources.wood -= cost;
    let eff = work_efficiency(agent, config, state.weather, PlayerAction::Repair);
    let gain = config.economy.build_fort_gain * 0.6 * eff;
    let fort = &mut state.resources.fortification;
    fort.add(gain);
    ok_msg(&format!(
        "【{}】修繕工事 +{:.0}（{}/{}）",
        name, gain, fort.current, fort.max
    ))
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
    let cap = config.character.stat_cap;

    for i in 1..=attempts {
        let summary =
            explore_single_turn(state, config, agent_idx, rng, day, loop_index, &mut recruited);
        log_lines.push(format!("【{}】探索 第{}次：{}", name, i, summary));

        let agent = &mut state.agents[agent_idx];
        let is_protagonist = agent.is_protagonist;
        let roll = if is_protagonist {
            after_protagonist_work(
                &mut agent.job,
                &mut agent.stats,
                &mut agent.max_stats,
                config,
                rng,
                cap,
            )
        } else {
            after_counterpart_work(
                &mut agent.job,
                &mut agent.stats,
                &mut agent.max_stats,
                PlayerAction::Explore,
                config,
                rng,
                cap,
            )
        };
        if let Some(m) = roll.tier_up_msg {
            tier_msgs.push(m);
        }
        if let Some(m) = roll.grade_up_msg {
            tier_msgs.push(m);
        }
        if let Some(m) = roll.discover_msg {
            job_discovered = Some(m.clone());
            tier_msgs.push(m);
        }
    }

    state.agents[agent_idx].sp = 0;

    for m in &tier_msgs {
        log_lines.push(format!("【{}】{}", name, m));
    }

    let message = log_lines.join("\n");

    CommandResult {
        ok: true,
        message,
        log_lines: Some(log_lines),
        recruited,
        tier_up: tier_msgs.last().cloned(),
        job_discovered,
    }
}

/// 單次探索判定（受傷／空手／徵召／解鎖／道具／資源）。
fn explore_single_turn(
    state: &mut GameState,
    config: &GameConfig,
    agent_idx: usize,
    rng: &mut Rng,
    day: i64,
    loop_index: i64,
    recruited: &mut Option<Agent>,
) -> String {
    let luk = state.agents[agent_idx].stats.luk;
    let agent_snapshot = state.agents[agent_idx].clone();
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

    let recruit_chance = explore_recruit_chance(&agent_snapshot, config);
    if rng.next_f64() < recruit_chance.clamp(0.01, 0.20)
        && state.can_recruit_companion(config.character.max_survivors)
    {
        let recruit = random_recruit(state, state.agents.len(), config, rng, luk);
        let rname = recruit.name.clone();
        state.agents.push(recruit.clone());
        *recruited = Some(recruit);
        parts.push(format!("發現倖存者「{}」", rname));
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

    parts.extend(explore_resource_pool(state, config, rng, luk));

    if parts.is_empty() {
        parts.push("沒有額外收穫".to_string());
    }

    parts.join("、")
}

fn explore_recruit_chance(agent: &Agent, config: &GameConfig) -> f64 {
    // 徵召「遇到人」機率：只看探索者等級與五維，不套用幸運。
    let wc = &config.weather;
    let tier = agent.job.tier as f64;
    let stat_avg = (agent.stats.str
        + agent.stats.agi
        + agent.stats.wis
        + agent.stats.sta
        + agent.stats.luk) as f64
        / 5.0;
    let tier_bonus = tier * 0.01;
    let stat_bonus = (stat_avg - 10.0) * 0.003;
    wc.explore_recruit_base + tier_bonus + stat_bonus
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
    rng: &mut Rng,
    luk: u8,
) -> Vec<String> {
    let wc = &config.weather;
    let e = &config.economy;
    let scale = e.explore_resource_scale;
    let base_ch = wc.explore_resource_chance;
    let mut parts = Vec::new();

    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, e.gather_food_base, scale, luk);
        state.resources.food += n;
        parts.push(format!("食物 +{:.0}", n));
    }
    if state.exploration.rivers_unlocked > 0 && rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, e.carry_water_base, scale, luk);
        state.resources.water += n;
        parts.push(format!("水源 +{:.0}", n));
    }
    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, e.chop_wood_base, scale, luk);
        state.resources.wood += n;
        parts.push(format!("木材 +{:.0}", n));
    }
    if state.exploration.mines_unlocked > 0 && rng.roll_luck_good(base_ch, luk) {
        let n = explore_resource_amount(rng, e.mine_stone_base, scale, luk);
        state.resources.stone += n;
        parts.push(format!("石材 +{:.0}", n));
    }
    if rng.roll_luck_good(base_ch, luk) {
        let n = explore_herb_amount(rng, scale, luk);
        state.inventory.herbs += n;
        parts.push(format!("藥草 +{:.0}", n));
    }

    if parts.is_empty() {
        parts.push(grant_forced_resource(state, config, rng, luk));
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
    rng: &mut Rng,
    luk: u8,
) -> String {
    let pool = available_forced_resources(state);
    let pick = *rng.choice(&pool);
    let e = &config.economy;
    let scale = e.explore_resource_scale;
    match pick {
        ForcedResource::Food => {
            let n = explore_resource_amount(rng, e.gather_food_base, scale, luk);
            state.resources.food += n;
            format!("食物 +{:.0}", n)
        }
        ForcedResource::Water => {
            let n = explore_resource_amount(rng, e.carry_water_base, scale, luk);
            state.resources.water += n;
            format!("水源 +{:.0}", n)
        }
        ForcedResource::Wood => {
            let n = explore_resource_amount(rng, e.chop_wood_base, scale, luk);
            state.resources.wood += n;
            format!("木材 +{:.0}", n)
        }
        ForcedResource::Stone => {
            let n = explore_resource_amount(rng, e.mine_stone_base, scale, luk);
            state.resources.stone += n;
            format!("石材 +{:.0}", n)
        }
        ForcedResource::Herbs => {
            let n = explore_herb_amount(rng, scale, luk);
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
        tier_up: None,
        job_discovered: None,
    }
}

fn random_recruit(state: &mut GameState, seq: usize, config: &GameConfig, rng: &mut Rng, explorer_luk: u8) -> Agent {
    let (name, gender) = crate::names::roll_unique_name(&state.used_names, rng)
        .unwrap_or_else(|| crate::names::fallback_name(&state.used_names, seq, rng));
    state.register_name(name.clone());
    let id = format!("r{seq}");
    // 五維／HP／SP 純隨機，不看探索者幸運；僅職業階級看 explorer_luk。
    let mut a = Agent::random(id, name, gender, config, rng);
    a.job = roll_recruit_job(rng, &config.profession, explorer_luk);
    a.persona_seed = format!("從迷霧森林被救回的倖存者。");
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GameState, Gender, ProfessionSlot};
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
        let mut rng = Rng::new(2);
        for _ in 0..3 {
            apply_daily_upkeep(&mut s, &cfg, 1, 0, &mut rng);
        }
        assert!(s.agents[0].days_starving >= 3);
    }

    #[test]
    fn build_costs_wood_adds_fort() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.resources.wood = 50.0;
        let mut job = ProfessionSlot::with_line(BaseLine::Apprentice, 0);
        job.grade = 1;
        job.branch = 2;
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
        assert!(s.resources.fortification.current > 0.0);
        assert!(s.resources.wood < 50.0);
    }

    #[test]
    fn build_fails_without_wood() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.resources.wood = 0.0;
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
        assert!(!r.ok);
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
        let mut rng = Rng::new(1);
        execute_action(&mut s, &cfg, "a0", PlayerAction::Gather, &mut rng, 1, 0);
        assert_eq!(s.agents[0].sp, 1);
    }

    #[test]
    fn sp_regen_base_plus_sta_random_capped() {
        let cfg = GameConfig::default();
        let mut s = state_with(1);
        s.agents[0].sp = 0;
        s.agents[0].stats.sta = 15;
        s.agents[0].sp_max = 10;
        let mut rng = Rng::new(99);
        apply_daily_upkeep(&mut s, &cfg, 1, 0, &mut rng);
        // 3 + rand(0..3) => 3~6
        assert!(s.agents[0].sp >= 3);
        assert!(s.agents[0].sp <= 6);
        assert!(s.agents[0].sp <= s.agents[0].sp_max);
    }

    #[test]
    fn explore_resource_pool_always_grants_at_least_one() {
        let cfg = GameConfig::default();
        for seed in 0..100u32 {
            let mut s = state_with(1);
            let mut rng = Rng::new(seed);
            let parts = explore_resource_pool(&mut s, &cfg, &mut rng, 10);
            assert!(!parts.is_empty(), "seed {seed}");
        }
    }
}
