//! 朝會發言者挑選：不必每位倖存者都呼叫 LLM。

use crate::models::{Agent, MentalState};
use crate::rng::Rng;

/// 依狀態優先度挑選朝會發言者（主角必含；其餘取最有「消息」者）。
pub fn pick_speaker_ids(agents: &[Agent], max: usize, rng: &mut Rng) -> Vec<String> {
    let alive: Vec<&Agent> = agents.iter().filter(|a| a.alive).collect();
    if alive.is_empty() {
        return vec![];
    }
    let cap = max.max(1).min(alive.len());

    let mut picked: Vec<String> = Vec::with_capacity(cap);
    let mut pool: Vec<&Agent> = alive;

    if let Some(i) = pool.iter().position(|a| a.is_protagonist) {
        picked.push(pool[i].id.clone());
        pool.remove(i);
    }

    let mut scored: Vec<(i32, &Agent)> = pool
        .iter()
        .map(|a| (priority_score(a) + rng.int(0, 7) as i32, *a))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, agent) in scored.into_iter().take(cap.saturating_sub(picked.len())) {
        picked.push(agent.id.clone());
    }
    picked
}

fn priority_score(agent: &Agent) -> i32 {
    let mut score = 0;
    let hp_ratio = agent.hp / agent.max_hp.max(1.0);
    if hp_ratio < 0.5 {
        score += 30;
    } else if hp_ratio < 0.85 {
        score += 12;
    }

    score += match agent.mental_state {
        MentalState::Broken => 40,
        MentalState::Paranoid => 24,
        MentalState::Shaken => 14,
        MentalState::Strained => 6,
        MentalState::Stable => 0,
    };

    if agent.worked_today {
        score += 8;
    }
    if agent.job.tier >= 3 {
        score += 5;
    }
    if agent.loop_count > 0 {
        score += 4;
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GameConfig;
    use crate::models::Gender;

    #[test]
    fn protagonist_always_speaks_when_alive() {
        let cfg = GameConfig::default();
        let mut rng = Rng::new(7);
        let mut hero = Agent::protagonist(&cfg);
        hero.id = "player".into();
        let mut other = Agent::random("a1", "甲", Gender::Male, &cfg, &mut rng);
        other.hp = 20.0;
        other.max_hp = 100.0;
        let agents = vec![other, hero];
        let ids = pick_speaker_ids(&agents, 1, &mut rng);
        assert_eq!(ids, vec!["player"]);
    }

    #[test]
    fn caps_speaker_count() {
        let cfg = GameConfig::default();
        let mut rng = Rng::new(3);
        let agents: Vec<Agent> = (0..6)
            .map(|i| Agent::random(format!("a{i}"), format!("N{i}"), Gender::Male, &cfg, &mut rng))
            .collect();
        let ids = pick_speaker_ids(&agents, 3, &mut rng);
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn injured_agent_more_likely_than_full_hp() {
        let cfg = GameConfig::default();
        let mut rng = Rng::new(99);
        let mut injured = Agent::random("hurt", "傷員", Gender::Female, &cfg, &mut rng);
        injured.hp = 10.0;
        injured.max_hp = 100.0;
        let mut healthy = Agent::random("ok", "健康", Gender::Male, &cfg, &mut rng);
        healthy.hp = 100.0;
        healthy.max_hp = 100.0;
        let agents = vec![healthy.clone(), injured.clone()];
        let ids = pick_speaker_ids(&agents, 1, &mut rng);
        assert_eq!(ids, vec!["hurt"]);
    }
}
