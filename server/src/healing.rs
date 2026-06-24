//! 醫師治療與生活技能（docs/05 §6）。

use crate::config::GameConfig;
use crate::models::{Agent, GameState};
use crate::resources::CommandResult;
use crate::rng::Rng;

pub fn execute_heal(
    state: &mut GameState,
    config: &GameConfig,
    doctor_id: &str,
    target_id: &str,
    rng: &mut Rng,
) -> CommandResult {
    let Some(doc_idx) = state
        .agents
        .iter()
        .position(|a| a.id == doctor_id && a.alive)
    else {
        return fail("找不到該醫師。");
    };
    if !state.agents[doc_idx].is_protagonist && !state.agents[doc_idx].job.is_medical_healer() {
        return fail("只有醫師能發起治療。");
    }
    if state.agents[doc_idx].heals_used_today >= 1 {
        return fail("該醫師今日已用過治療名額。");
    }
    let Some(tgt_idx) = state
        .agents
        .iter()
        .position(|a| a.id == target_id && a.alive)
    else {
        return fail("找不到治療對象。");
    };
    if tgt_idx == doc_idx {
        return fail("醫師不能治療自己（請由其他醫師或休整）。");
    }
    if state.agents[tgt_idx].hp >= state.agents[tgt_idx].max_hp {
        return fail("對象 HP 已滿，無需治療。");
    }

    let doc_name = state.agents[doc_idx].name.clone();
    let tgt_name = state.agents[tgt_idx].name.clone();

    let initiating = &state.agents[doc_idx];
    let wis = initiating.stats.wis as f64;
    let tier_mult = 1.0 + config.healing.doctor_tier_heal_bonus * initiating.job.tier as f64;
    let skill_lv = state.medical_skill_effective();
    let skill_mult = 1.0 + config.healing.medical_skill_per_level * skill_lv as f64;
    let roll = rng.float(config.healing.heal_roll_min, config.healing.heal_roll_max);
    let amount = (wis.sqrt() * roll * tier_mult * skill_mult).ceil();

    let target = &mut state.agents[tgt_idx];
    let before = target.hp;
    target.hp = (target.hp + amount).min(target.max_hp);
    let healed = target.hp - before;

    state.agents[doc_idx].heals_used_today += 1;

    CommandResult {
        ok: true,
        message: format!(
            "【{}】治療【{}】，恢復 {:.0} HP（生活技能 Lv{}）",
            doc_name, tgt_name, healed, skill_lv
        ),
        log_lines: None,
        recruited: None,
        tier_up: None,
        job_discovered: None,
    }
}

pub fn heal_candidates(state: &GameState) -> Vec<&Agent> {
    state
        .agents
        .iter()
        .filter(|a| a.alive && a.hp < a.max_hp)
        .collect()
}

/// 中醫診所每日自動治療：每位醫師消耗 1 藥草、恢復 1 HP（需已建診所）。
pub fn apply_tcm_daily_heal(state: &mut GameState) -> Option<String> {
    if state.facilities.tcm_clinics == 0 {
        return None;
    }
    let slots = state.tcm_daily_heal_slots();
    if slots == 0 {
        return None;
    }

    let mut herbs_used = 0.0;
    let mut hp_healed = 0.0;
    for _ in 0..slots {
        if state.inventory.herbs < 1.0 {
            break;
        }
        let Some(idx) = neediest_healable_index(state) else {
            break;
        };
        state.inventory.herbs -= 1.0;
        herbs_used += 1.0;
        let agent = &mut state.agents[idx];
        let before = agent.hp;
        agent.hp = (agent.hp + 1.0).min(agent.max_hp);
        hp_healed += agent.hp - before;
    }

    if herbs_used > 0.0 {
        Some(format!(
            "中醫診所：消耗 {:.0} 藥草，治療 {:.0} HP",
            herbs_used, hp_healed
        ))
    } else {
        None
    }
}

fn neediest_healable_index(state: &GameState) -> Option<usize> {
    state
        .agents
        .iter()
        .enumerate()
        .filter(|(_, a)| a.alive && a.hp < a.max_hp)
        .min_by(|(_, a), (_, b)| {
            let ra = a.hp / a.max_hp;
            let rb = b.hp / b.max_hp;
            ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(i, _)| i)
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
