//! 醫師每日自動治療、藥聖每日祝福、手動藥草治療。

use crate::config::GameConfig;
use crate::models::GameState;
use crate::rng::Rng;
use crate::stats::StatAxis;

/// 消耗藥草為指定倖存者回復 HP。
pub fn manual_herb_heal(
    state: &mut GameState,
    config: &GameConfig,
    agent_id: &str,
) -> Result<String, String> {
    let h = &config.healing;
    if state.inventory.herbs < h.herb_heal_cost {
        return Err(format!(
            "藥草不足（需 {:.0}，現有 {:.0}）。",
            h.herb_heal_cost, state.inventory.herbs
        ));
    }
    let Some(idx) = state
        .agents
        .iter()
        .position(|a| a.id == agent_id && a.alive)
    else {
        return Err("找不到該倖存者，或已陣亡。".to_string());
    };
    let agent = &mut state.agents[idx];
    if agent.hp >= agent.max_hp {
        return Err(format!("{} HP 已滿，無需治療。", agent.name));
    }
    state.inventory.herbs -= h.herb_heal_cost;
    let before = agent.hp;
    agent.hp = (agent.hp + h.herb_heal_amount).min(agent.max_hp);
    let gained = agent.hp - before;
    Ok(format!(
        "以 {:.0} 藥草治療【{}】，HP +{:.0}（{:.0}/{:.0}）。",
        h.herb_heal_cost, agent.name, gained, agent.hp, agent.max_hp
    ))
}

/// 每日開始：每位醫師依階級隨機治療 1～6 人；回復量看智慧、幸運、生等。
pub fn apply_doctor_daily_heal(
    state: &mut GameState,
    config: &GameConfig,
    rng: &mut Rng,
) -> Option<String> {
    let doctor_indices: Vec<usize> = state
        .agents
        .iter()
        .enumerate()
        .filter(|(_, a)| a.alive && a.job.is_doctor())
        .map(|(i, _)| i)
        .collect();
    if doctor_indices.is_empty() {
        return None;
    }

    let mut total_healed = 0.0;
    let mut patient_count = 0u32;
    let mut lines: Vec<String> = Vec::new();

    for &doc_idx in &doctor_indices {
        let slots = state.agents[doc_idx].job.tier as u32 + 1;
        let doc_name = state.agents[doc_idx].name.clone();
        let mut doc_healed = 0.0;
        let mut doc_patients = 0u32;

        for _ in 0..slots {
            let Some(tgt_idx) = random_healable_index(state, rng) else {
                break;
            };
            let amount = doctor_heal_amount(&state.agents[doc_idx], config, rng);
            let target = &mut state.agents[tgt_idx];
            let before = target.hp;
            target.hp = (target.hp + amount).min(target.max_hp);
            let gained = target.hp - before;
            if gained > 0.0 {
                doc_healed += gained;
                doc_patients += 1;
            }
        }

        if doc_patients > 0 {
            total_healed += doc_healed;
            patient_count += doc_patients;
            lines.push(format!(
                "【{}】治療 {} 人、共 +{:.0} HP",
                doc_name, doc_patients, doc_healed
            ));
        }
    }

    if patient_count == 0 {
        return None;
    }
    Some(format!(
        "醫師晨療：{}（合計 {:.0} HP）",
        lines.join("；"),
        total_healed
    ))
}

/// 每日開始：神職者依階級祝福 1～6 人，隨機屬性 +N（生等 1/2/3）。
pub fn apply_clergy_daily_bless(
    state: &mut GameState,
    config: &GameConfig,
    rng: &mut Rng,
) -> Option<String> {
    let clergy_indices: Vec<usize> = state
        .agents
        .iter()
        .enumerate()
        .filter(|(_, a)| a.alive && a.job.is_clergy())
        .map(|(i, _)| i)
        .collect();
    if clergy_indices.is_empty() {
        return None;
    }

    let axes = [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ];
    let mut lines: Vec<String> = Vec::new();
    let mut bless_count = 0u32;

    for &cl_idx in &clergy_indices {
        let slots = state.agents[cl_idx].job.tier as u32 + 1;
        let boost = state.agents[cl_idx].job.grade_enum().as_u8() + 1;
        let cl_name = state.agents[cl_idx].name.clone();
        let mut cl_lines: Vec<String> = Vec::new();

        for _ in 0..slots {
            let Some(tgt_idx) = random_living_index(state, rng) else {
                break;
            };
            let axis = axes[rng.int(0, (axes.len() - 1) as i64) as usize];
            let target = &mut state.agents[tgt_idx];
            let cap = target.stat_cap(config);
            let before = target.stats.get(axis);
            let v = before.saturating_add(boost).min(cap);
            target.stats.set(axis, v);
            let mv = target.max_stats.get(axis).saturating_add(boost).min(cap);
            target.max_stats.set(axis, mv);
            bless_count += 1;
            cl_lines.push(format!(
                "【{}】{}+{}",
                target.name,
                axis_label(axis),
                boost
            ));
        }

        if !cl_lines.is_empty() {
            lines.push(format!("【{}】{}", cl_name, cl_lines.join("、")));
        }
    }

    if bless_count == 0 {
        return None;
    }
    Some(format!("神職祝福：{}", lines.join("；")))
}

fn doctor_heal_amount(doctor: &crate::models::Agent, config: &GameConfig, rng: &mut Rng) -> f64 {
    let h = &config.healing;
    let wis = doctor.stats.wis as f64;
    let grade_bonus = (doctor.job.grade_enum().as_u8() + 1) as f64;
    let roll = rng.float(h.heal_roll_min, h.heal_roll_max);
    let luck = Rng::luck_multiplier(doctor.stats.luk);
    (wis.sqrt() * roll * luck * grade_bonus).ceil().max(1.0)
}

fn axis_label(axis: StatAxis) -> &'static str {
    match axis {
        StatAxis::Str => "力",
        StatAxis::Agi => "敏",
        StatAxis::Wis => "智",
        StatAxis::Sta => "體",
        StatAxis::Luk => "運",
    }
}

fn random_healable_index(state: &GameState, rng: &mut Rng) -> Option<usize> {
    let candidates: Vec<usize> = state
        .agents
        .iter()
        .enumerate()
        .filter(|(_, a)| a.alive && a.hp < a.max_hp)
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let pick = rng.int(0, (candidates.len() - 1) as i64) as usize;
    Some(candidates[pick])
}

fn random_living_index(state: &GameState, rng: &mut Rng) -> Option<usize> {
    let candidates: Vec<usize> = state
        .agents
        .iter()
        .enumerate()
        .filter(|(_, a)| a.alive)
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let pick = rng.int(0, (candidates.len() - 1) as i64) as usize;
    Some(candidates[pick])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Agent, GameState, Gender};
    use crate::profession::{BaseLine, ProfessionSlot};

    fn doctor(tier: u8, grade: u8, branch: u8) -> Agent {
        let cfg = GameConfig::default();
        let mut a = Agent::random("d", "醫", Gender::Female, &cfg, &mut Rng::new(1));
        let mut job = ProfessionSlot::with_line(BaseLine::Medical, tier);
        job.grade = grade;
        job.branch = branch;
        a.job = job;
        a.stats.wis = 16;
        a.stats.luk = 10;
        a.hp = 50.0;
        a.max_hp = 100.0;
        a
    }

    #[test]
    fn doctor_daily_heals_by_tier() {
        let cfg = GameConfig::default();
        let mut s = GameState::new(vec![doctor(2, 1, 1)], &cfg);
        s.agents.push({
            let mut p = Agent::random("p", "傷", Gender::Male, &cfg, &mut Rng::new(2));
            p.hp = 40.0;
            p
        });
        let before = s.agents[1].hp;
        let msg = apply_doctor_daily_heal(&mut s, &cfg, &mut Rng::new(99));
        assert!(msg.is_some());
        assert!(s.agents[1].hp > before);
    }

    #[test]
    fn manual_herb_heal_restores_hp() {
        let cfg = GameConfig::default();
        let mut s = GameState::new(
            vec![Agent::random("a", "傷", Gender::Male, &cfg, &mut Rng::new(1))],
            &cfg,
        );
        s.agents[0].hp = 40.0;
        s.inventory.herbs = 5.0;
        let msg = manual_herb_heal(&mut s, &cfg, "a").unwrap();
        assert!(msg.contains("HP +"));
        assert!(s.agents[0].hp > 40.0);
        assert_eq!(s.inventory.herbs, 4.0);
    }

    #[test]
    fn clergy_daily_blesses_stat() {
        let cfg = GameConfig::default();
        let mut clergy = doctor(1, 2, 0);
        clergy.job.grade = 2;
        clergy.job.branch = 0;
        let mut s = GameState::new(vec![clergy], &cfg);
        s.agents.push(Agent::random("p", "民", Gender::Male, &cfg, &mut Rng::new(3)));
        let before_str = s.agents[1].stats.str;
        let msg = apply_clergy_daily_bless(&mut s, &cfg, &mut Rng::new(88));
        assert!(msg.is_some());
        assert!(s.agents[1].stats.str >= before_str);
    }
}
