//! 夥伴自動派工：對口工作優先，無效修繕改探索。

use crate::game::GameLoop;
use crate::models::{Agent, GameState, MentalState, PlayerAction};
use crate::resources::CommandResult;

/// 工事已滿時，學徒修繕勞動無效。
pub fn build_work_blocked(state: &GameState) -> bool {
    state.resources.fortification.current >= state.resources.fortification.max
}

/// 與前端 `autoExecuteAction` 對齊。
pub fn auto_companion_action(agent: &Agent, state: &GameState) -> Option<PlayerAction> {
    if !agent.alive || agent.is_protagonist {
        return None;
    }
    if matches!(
        agent.mental_state,
        MentalState::Broken | MentalState::Paranoid
    ) {
        return None;
    }
    if agent.rested_today || agent.sp == 0 {
        return None;
    }

    if agent.job.line.is_none() {
        return Some(PlayerAction::Explore);
    }

    if let Some(cp) = agent.job.counterpart_action() {
        if agent.can_do_action(cp) {
            if cp == PlayerAction::Build && build_work_blocked(state) {
                return Some(PlayerAction::Explore);
            }
            return Some(cp);
        }
    }

    if agent.can_do_action(PlayerAction::Explore) {
        return Some(PlayerAction::Explore);
    }

    None
}

/// 是否可納入夥伴自動佇列。
pub fn can_auto_companion(agent: &Agent, state: &GameState) -> bool {
    auto_companion_action(agent, state).is_some()
}

/// 新一天開始後：依序對所有可派工夥伴各下達一次指令（後端會耗盡 SP）。
pub fn auto_execute_all_companions(game: &mut GameLoop) -> Vec<CommandResult> {
    if game.state.game_over {
        return Vec::new();
    }
    let ids: Vec<String> = game
        .state
        .agents
        .iter()
        .filter(|a| !a.is_protagonist && a.alive)
        .map(|a| a.id.clone())
        .collect();
    let mut results = Vec::new();
    for id in ids {
        let Some(idx) = game.state.agents.iter().position(|a| a.id == id) else {
            continue;
        };
        let Some(action) = auto_companion_action(&game.state.agents[idx], &game.state) else {
            continue;
        };
        let result = game.issue_command(&id, action);
        if result.ok {
            results.push(result);
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GameConfig;
    use crate::models::GameState;
    use crate::profession::{BaseLine, ProfessionSlot};
    use crate::rng::Rng;

    fn apprentice() -> Agent {
        let cfg = GameConfig::default();
        let mut a = Agent::random("a1", "學徒", crate::models::Gender::Male, &cfg, &mut Rng::new(1));
        a.job = ProfessionSlot::with_line(BaseLine::Apprentice, 0);
        a.sp = 3;
        a
    }

    #[test]
    fn apprentice_build_when_fort_not_full() {
        let cfg = GameConfig::default();
        let mut state = GameState::new(vec![apprentice()], &cfg);
        state.resources.fortification.current = 0.0;
        let a = &state.agents[0];
        assert_eq!(auto_companion_action(a, &state), Some(PlayerAction::Build));
    }

    #[test]
    fn apprentice_falls_back_to_explore_when_fort_full() {
        let cfg = GameConfig::default();
        let mut state = GameState::new(vec![apprentice()], &cfg);
        state.resources.fortification.current = state.resources.fortification.max;
        let a = &state.agents[0];
        assert_eq!(
            auto_companion_action(a, &state),
            Some(PlayerAction::Explore)
        );
    }

    #[test]
    fn auto_execute_all_companions_after_sp_regen() {
        use crate::game::GameLoop;
        use crate::models::Agent;

        let cfg = GameConfig::default();
        let mut protagonist = Agent::protagonist(&cfg);
        protagonist.is_protagonist = true;
        let mut jobless = Agent::random(
            "c1",
            "無職",
            crate::models::Gender::Male,
            &cfg,
            &mut Rng::new(1),
        );
        jobless.is_protagonist = false;
        jobless.job = ProfessionSlot::none();
        jobless.sp = 0;
        let mut game = GameLoop::new(vec![protagonist, jobless], cfg, 9);
        for a in &mut game.state.agents {
            if !a.is_protagonist {
                a.regen_sp(&game.config, &mut Rng::new(2));
            }
        }
        let results = auto_execute_all_companions(&mut game);
        assert_eq!(results.len(), 1);
        assert!(results[0].ok);
        assert_eq!(game.state.agents[1].sp, 0);
    }
}
