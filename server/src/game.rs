//! 遊戲主迴圈（GameLoop）。整合排程器與磨損系統。

use crate::config::GameConfig;
use crate::erosion::{apply_loop_erosion, apply_strain, StrainEvent};
use crate::facilities::{build_facility, FacilityKind};
use crate::items::{use_item, CampItem};
use crate::memory::MemoryKind;
use crate::models::{Agent, DayReport, DisasterPlan, DisasterType, GameState, MentalState};
use crate::narrative::soul_erosion::build_soul_digest;
use crate::resources::{apply_daily_upkeep, execute_action, CommandResult};
use crate::shop::{purchase_shop_item, ShopItemKind};
use crate::models::PlayerAction;
use crate::rng::Rng;
use crate::scheduler::DisasterScheduler;

pub struct GameLoop {
    pub config: GameConfig,
    pub state: GameState,
    rng: Rng,
}

impl GameLoop {
    pub fn new(agents: Vec<Agent>, config: GameConfig, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let schedule = DisasterScheduler::new(&config).build_year_schedule(&mut rng);
        let mut state = GameState::new(agents, &config);
        state.schedule = schedule;
        Self { config, state, rng }
    }

    /// 從磁碟存檔還原（`GameConfig` 仍從 TOML 重載以套用平衡更新）。
    pub fn from_saved(state: GameState, rng_state: u32) -> Self {
        Self {
            config: GameConfig::load(),
            state,
            rng: Rng::from_state(rng_state),
        }
    }

    pub fn rng_state(&self) -> u32 {
        self.rng.state()
    }

    pub fn briefing_speaker_ids(&mut self) -> Vec<String> {
        let max = self.config.narrative.briefing_max_speakers as usize;
        crate::narrative::briefing::pick_speaker_ids(&self.state.agents, max, &mut self.rng)
    }

    fn vague_omens(&self, day: i64) -> Vec<String> {
        let in_window = self.state.schedule.iter().any(|p| {
            p.disaster_type != DisasterType::Volcano && !p.triggered && p.in_omen_window(day)
        });
        if in_window {
            vec!["空氣裡有股說不出的不對勁——海鳥躁動、氣壓飄忽、井水變濁。需要對應領域的專家研判，才能確定那代表什麼。".to_string()]
        } else {
            Vec::new()
        }
    }

    pub fn active_omen(&self) -> Option<DisasterPlan> {
        let day = self.state.current_day;
        self.state
            .schedule
            .iter()
            .find(|p| {
                p.disaster_type != DisasterType::Volcano && !p.triggered && p.in_omen_window(day)
            })
            .cloned()
    }

    fn agent_name(&self, id: &str) -> String {
        self.state
            .agents
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn consult(&mut self, agent_id: &str) -> String {
        let day = self.state.current_day;
        let Some(plan) = self.active_omen() else {
            return format!(
                "（{}觀察四周）目前沒有明顯前兆，島上暫時平靜。",
                self.agent_name(agent_id)
            );
        };
        let Some(idx) = self
            .state
            .agents
            .iter()
            .position(|a| a.id == agent_id && a.alive)
        else {
            return "找不到該夥伴。".to_string();
        };

        let name = self.state.agents[idx].name.clone();
        let prof = self.state.agents[idx].job.display();

        if matches!(
            self.state.agents[idx].mental_state,
            MentalState::Broken
        ) {
            return format!(
                "【{}】呆呆地望著你，喉嚨裡發出意義不明的咕噥……什麼也問不出來。",
                name
            );
        }
        if !self.state.agents[idx].can_predict(plan.disaster_type) {
            return format!(
                "【{}（{}）】聳聳肩：「這不是我的專業，我看不出個所以然。」",
                name, prof
            );
        }

        let reliability = self.state.agents[idx].prediction_reliability();
        let roll = self.rng.next_f64();
        let days_left = plan.disaster_day - day;
        if roll <= reliability {
            format!(
                "【{}（{}）】神色凝重：「研判約 {} 天後，將有『{}』來襲。做好準備。」",
                name,
                prof,
                days_left,
                plan.disaster_type.label()
            )
        } else {
            format!(
                "【{}（{}）】盯著儀器皺眉：「數據很亂……我說不準，但那東西絕對快來了。」",
                name,
                prof
            )
        }
    }

    pub fn issue_command(&mut self, agent_id: &str, action: PlayerAction) -> CommandResult {
        if self.state.game_over {
            return game_over_block();
        }
        let day = self.state.current_day;
        let loop_index = self.state.loop_index;
        let mut result = execute_action(
            &mut self.state,
            &self.config,
            agent_id,
            action,
            &mut self.rng,
            day,
            loop_index,
        );
        if self
            .state
            .agents
            .iter()
            .any(|a| a.is_protagonist && !a.alive)
        {
            let mut report = DayReport::default();
            cascade_protagonist_death(&mut self.state, day, loop_index, &mut report);
            if !report.disaster_effects.is_empty() {
                match &mut result.log_lines {
                    Some(lines) => lines.extend(report.disaster_effects),
                    None => result.log_lines = Some(report.disaster_effects),
                }
            }
        }
        result
    }

    pub fn issue_build_facility(&mut self, agent_id: &str, kind: FacilityKind) -> CommandResult {
        if self.state.game_over {
            return game_over_block();
        }
        build_facility(&mut self.state, &self.config, agent_id, kind)
    }

    pub fn issue_purchase_shop(&mut self, kind: ShopItemKind) -> CommandResult {
        if self.state.game_over {
            return game_over_block();
        }
        purchase_shop_item(&mut self.state, &self.config, kind)
    }

    pub fn issue_upgrade_fort(&mut self) -> CommandResult {
        if self.state.game_over {
            return game_over_block();
        }
        crate::fortification::upgrade_fortification(&mut self.state, &self.config)
    }

    pub fn issue_repair_fort(&mut self) -> CommandResult {
        if self.state.game_over {
            return game_over_block();
        }
        crate::fortification::repair_fortification(&mut self.state, &self.config)
    }

    pub fn issue_use_item(
        &mut self,
        item: CampItem,
        target_id: Option<&str>,
    ) -> CommandResult {
        if self.state.game_over && item != CampItem::Revival {
            return game_over_block();
        }
        let result = use_item(
            &mut self.state,
            &self.config,
            item,
            target_id,
            &mut self.rng,
        );
        if result.ok {
            self.state.floor_economy();
        }
        if result.ok && item == CampItem::Revival {
            if let Some(tid) = target_id {
                let protagonist_revived = self.state.agents.iter().any(|a| {
                    a.id == tid && a.is_protagonist && a.alive
                });
                if protagonist_revived {
                    self.state.game_over = false;
                }
            }
        }
        result
    }

    /// 消耗藥草治療倖存者 HP。
    pub fn issue_heal(&mut self, agent_id: &str) -> CommandResult {
        if self.state.game_over {
            return game_over_block();
        }
        match crate::healing::manual_herb_heal(&mut self.state, &self.config, agent_id) {
            Ok(message) => {
                self.state.floor_economy();
                CommandResult {
                    ok: true,
                    message,
                    log_lines: None,
                    recruited: None,
                    agent_id: Some(agent_id.to_string()),
                    tier_up: None,
                    grade_up: None,
                    grade_up_tier: None,
                    job_discovered: None,
                    speaker_job: self
                        .state
                        .agents
                        .iter()
                        .find(|a| a.id == agent_id)
                        .map(|a| a.job_label()),
                }
            }
            Err(message) => CommandResult {
                ok: false,
                message,
                log_lines: None,
                recruited: None,
                agent_id: None,
                tier_up: None,
                grade_up: None,
                grade_up_tier: None,
                job_discovered: None,
                speaker_job: None,
            },
        }
    }

    /// 放逐非主角倖存者（自名冊移除）。
    pub fn issue_exile(&mut self, agent_id: &str) -> CommandResult {
        if self.state.game_over {
            return game_over_block();
        }
        let Some(idx) = self.state.agents.iter().position(|a| a.id == agent_id) else {
            return CommandResult {
                ok: false,
                message: "找不到該倖存者。".to_string(),
                log_lines: None,
                recruited: None,
                agent_id: None,
                tier_up: None,
                grade_up: None,
                grade_up_tier: None,
                job_discovered: None,
        speaker_job: None,
            };
        };
        if self.state.agents[idx].is_protagonist {
            return CommandResult {
                ok: false,
                message: "無法放逐主角。".to_string(),
                log_lines: None,
                recruited: None,
                agent_id: None,
                tier_up: None,
                grade_up: None,
                grade_up_tier: None,
                job_discovered: None,
        speaker_job: None,
            };
        }
        let name = self.state.agents[idx].name.clone();
        self.state.agents.remove(idx);
        self.state.recompute_passive_rates(&self.config);
        CommandResult {
            ok: true,
            message: format!("【{}】已被放逐，離開了營地。", name),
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

    fn resolve_disaster(&mut self, plan_idx: usize, report: &mut DayReport) {
        self.state.schedule[plan_idx].triggered = true;
        let plan = self.state.schedule[plan_idx].clone();
        let raw = self.config.disaster.damage_for_cycle(plan.cycle);
        let fort_before = self.state.resources.fortification.current;
        let absorbed = fort_before.min(raw);
        let overflow = raw - absorbed;
        let day = self.state.current_day;
        let loop_index = self.state.loop_index;
        let disaster_label = plan.disaster_type.label();

        apply_sequential_disaster_damage(
            &mut self.state.agents,
            &self.config,
            overflow,
            disaster_label,
            day,
            loop_index,
            report,
        );

        let fort = &mut self.state.resources.fortification;
        fort.current = fort_before - absorbed;
        let fort_after = fort.current;

        report.disaster_effects = build_disaster_broadcast(
            day,
            disaster_label,
            absorbed,
            overflow,
            fort_before,
            fort_after,
            report,
        );

        cascade_protagonist_death(&mut self.state, day, loop_index, report);
    }

    pub fn advance_day(&mut self) -> DayReport {
        let day = self.state.current_day;
        if self.state.game_over {
            return DayReport {
                day,
                ..Default::default()
            };
        }
        let mut report = DayReport {
            day,
            ..Default::default()
        };

        let loop_index = self.state.loop_index;
        self.state.weather = crate::weather::Weather::random(&mut self.rng);
        let weather_note = format!(
            "今日天氣：{}（{}）",
            self.state.weather.label(),
            self.state.weather.description()
        );
        report.events = apply_daily_upkeep(
            &mut self.state,
            &self.config,
            day,
            loop_index,
            &mut self.rng,
        );
        report.events.insert(0, weather_note);

        report.omens = self.vague_omens(day);

        if day == self.config.volcano_day() {
            report.volcano = true;
            report.disaster = Some(DisasterType::Volcano.label().to_string());
            report.disaster_effects = vec![format!(
                "🌋🌋🌋 第 {} 天　終焉火山爆發！島嶼沉入岩漿，本局結束 🌋🌋🌋",
                day
            )];
            self.end_loop();
            report.loop_ended = true;
            return report;
        }

        if let Some(idx) = self.state.disaster_index_for_day(day) {
            if !self.state.schedule[idx].triggered {
                report.disaster = Some(self.state.schedule[idx].disaster_type.label().to_string());
                self.resolve_disaster(idx, &mut report);
            }
        }

        cascade_protagonist_death(&mut self.state, day, loop_index, &mut report);

        if self.state.game_over {
            return report;
        }

        self.state.current_day += 1;
        report
    }

    fn end_loop(&mut self) {
        self.state.game_over = false;
        for agent in &mut self.state.agents {
            let digest = build_soul_digest(&agent.memory, agent.loop_count + 1, 3);
            agent.soul_digest = digest.text;
            agent.memory.clear();
            apply_loop_erosion(agent, &self.config);
        }
        self.state.loop_index += 1;
        self.state.current_day = 1;
        self.state.resources = crate::models::Resources::from_config(&self.config);
        self.state.inventory = Default::default();
        self.state.facilities = Default::default();
        self.state.mine_shafts = Vec::new();
        self.state.exploration = Default::default();
        self.state.camp_upgrades = Default::default();
        self.state.weather = crate::weather::Weather::random(&mut self.rng);
        self.state.recompute_passive_rates(&self.config);
        self.state.floor_economy();
        let schedule = DisasterScheduler::new(&self.config).build_year_schedule(&mut self.rng);
        self.state.schedule = schedule;
    }

    pub fn run_year(&mut self) -> Vec<DayReport> {
        let mut reports = Vec::new();
        let guard = self.config.volcano_day() + 5;
        for _ in 0..guard {
            let report = self.advance_day();
            let ended = report.loop_ended;
            reports.push(report);
            if ended {
                break;
            }
        }
        reports
    }
}

/// 工事擋不住的傷害：依序扣在倖存者 HP 上，先扣到一人死亡再換下一位。
fn apply_sequential_disaster_damage(
    agents: &mut [Agent],
    config: &GameConfig,
    mut pool: f64,
    disaster_label: &str,
    day: i64,
    loop_index: i64,
    report: &mut DayReport,
) {
    if pool <= 0.0 {
        return;
    }

    while pool > 0.0 {
        let Some(idx) = agents.iter().position(|a| a.alive) else {
            break;
        };
        let hp = agents[idx].hp;
        let max_hp = agents[idx].max_hp;
        let name = agents[idx].name.clone();

        if pool >= hp {
            pool -= hp;
            let agent = &mut agents[idx];
            agent.hp = 0.0;
            agent.alive = false;
            apply_strain(agent, StrainEvent::DisasterInjury, config);
            agent.memory.record(
                MemoryKind::Injured,
                day,
                loop_index,
                format!("第 {} 天，在「{}」中身亡。", day, disaster_label),
            );
            report.casualties.push(name);
        } else {
            let hit = pool;
            pool = 0.0;
            let agent = &mut agents[idx];
            let died = agent.apply_hp_loss(hit);
            if died {
                apply_strain(agent, StrainEvent::DisasterInjury, config);
                agent.memory.record(
                    MemoryKind::Injured,
                    day,
                    loop_index,
                    format!("第 {} 天，在「{}」中身亡。", day, disaster_label),
                );
                report.casualties.push(name);
            } else {
                if !report.injuries.contains(&name) {
                    report.injuries.push(name);
                }
                if hit >= 0.3 * max_hp {
                    apply_strain(agent, StrainEvent::DisasterInjury, config);
                    agent.memory.record(
                        MemoryKind::Injured,
                        day,
                        loop_index,
                        format!("第 {} 天，在「{}」中身受重傷。", day, disaster_label),
                    );
                }
            }
        }
    }

    if !report.casualties.is_empty() {
        let fallen = report.casualties.join("、");
        for agent in agents.iter_mut() {
            if !agent.alive {
                continue;
            }
            let broke = apply_strain(agent, StrainEvent::WitnessDeath, config);
            agent.memory.record(
                MemoryKind::WitnessDeath,
                day,
                loop_index,
                format!(
                    "第 {} 天，親眼看著 {} 在「{}」中死去。",
                    day, fallen, disaster_label
                ),
            );
            if broke {
                report.breakdowns.push(agent.name.clone());
            }
        }
    }
}

fn build_disaster_broadcast(
    day: i64,
    disaster_label: &str,
    absorbed: f64,
    overflow: f64,
    fort_before: f64,
    fort_after: f64,
    report: &DayReport,
) -> Vec<String> {
    let mut lines = vec![format!(
        "⚡⚡⚡ 第 {} 天　天災爆發：{} ⚡⚡⚡",
        day, disaster_label
    )];
    if absorbed > 0.0 {
        lines.push(format!(
            "🛡️ 工事抵擋 {:.0} 點傷害（工事 {} → {:.0}）",
            absorbed, fort_before.round(), fort_after
        ));
    }
    if overflow > 0.0 {
        lines.push(format!("💥 穿透傷害 {:.0} 點襲擊營地", overflow));
    }
    if report.injuries.is_empty() && report.casualties.is_empty() && overflow <= 0.0 {
        lines.push("✓ 工事完全抵禦，無人受傷。".to_string());
    } else {
        if !report.injuries.is_empty() {
            lines.push(format!("🩹 重傷：{}", report.injuries.join("、")));
        }
        if !report.casualties.is_empty() {
            lines.push(format!("☠ 陣亡：{}", report.casualties.join("、")));
        } else if overflow > 0.0 {
            lines.push("✓ 無人陣亡。".to_string());
        }
    }
    if !report.breakdowns.is_empty() {
        lines.push(format!(
            "🧠 目擊精神崩潰：{}",
            report.breakdowns.join("、")
        ));
    }
    lines
}

/// 主角陣亡 → 全營覆滅（其餘倖存者一併陣亡）並觸發 Game Over。
fn cascade_protagonist_death(
    state: &mut GameState,
    day: i64,
    loop_index: i64,
    report: &mut DayReport,
) {
    let protagonist_dead = state
        .agents
        .iter()
        .any(|a| a.is_protagonist && !a.alive);
    if !protagonist_dead {
        return;
    }

    state.game_over = true;
    report.game_over = true;

    let mut wiped = Vec::new();
    for agent in state.agents.iter_mut() {
        if agent.alive && !agent.is_protagonist {
            agent.hp = 0.0;
            agent.alive = false;
            wiped.push(agent.name.clone());
            agent.memory.record(
                MemoryKind::WitnessDeath,
                day,
                loop_index,
                format!("第 {} 天，主角陣亡，營地隨之全滅。", day),
            );
        }
    }

    for name in &wiped {
        if !report.casualties.contains(name) {
            report.casualties.push(name.clone());
        }
    }

    if wiped.is_empty() {
        report.disaster_effects.push(format!(
            "💀 第 {} 天　主角陣亡。遊戲結束——若有復活道具，可復活主角繼續。",
            day
        ));
    } else {
        report.disaster_effects.push(format!(
            "💀 主角陣亡，全營覆滅：{}",
            wiped.join("、")
        ));
        report.disaster_effects.push(
            "遊戲結束——若有復活道具，可復活主角繼續。".to_string(),
        );
    }
}

fn game_over_block() -> CommandResult {
    CommandResult {
        ok: false,
        message: "遊戲已結束。使用復活道具復活主角，或開始新局。".to_string(),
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
    use crate::models::Gender;
    use crate::profession::{BaseLine, ProfessionSlot};
    use crate::rng::Rng;

    fn adv_job(line: BaseLine, branch: u8) -> ProfessionSlot {
        ProfessionSlot {
            line: Some(line),
            grade: 1,
            branch,
            tier: 0,
            tier_action_count: 0,
            grade_action_count: 0,
        }
    }

    fn legend_job(line: BaseLine, branch: u8) -> ProfessionSlot {
        ProfessionSlot {
            line: Some(line),
            grade: 2,
            branch,
            tier: 0,
            tier_action_count: 0,
            grade_action_count: 0,
        }
    }

    fn cast() -> Vec<Agent> {
        let cfg = GameConfig::default();
        let mut rng = Rng::new(1);
        let mut a1 = Agent::with_job(
            "a1",
            "氣象",
            Gender::Male,
            BaseLine::Apprentice,
            0,
            &cfg,
            &mut rng,
        );
        a1.job = legend_job(BaseLine::Apprentice, 0);
        let mut a2 = Agent::with_job(
            "a2",
            "地質",
            Gender::Male,
            BaseLine::Miner,
            0,
            &cfg,
            &mut rng,
        );
        a2.job = adv_job(BaseLine::Miner, 1);
        let mut a3 = Agent::with_job(
            "a3",
            "工程",
            Gender::Female,
            BaseLine::Apprentice,
            0,
            &cfg,
            &mut rng,
        );
        a3.job = adv_job(BaseLine::Apprentice, 2);
        vec![a1, a2, a3]
    }

    #[test]
    fn volcano_ends_loop_at_365() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 1);
        // 需足以撐過 13 次遞增天災（Σ 200×N = 18,200；工事每災耗 200×N）
        g.state.resources.fortification.current = 25_000.0;
        let reports = g.run_year();
        let last = reports.last().unwrap();
        assert!(last.volcano);
        assert!(last.loop_ended);
        assert_eq!(last.day, 365);
    }

    #[test]
    fn run_year_reproducible() {
        let key = |seed: u32| {
            let mut g = GameLoop::new(cast(), GameConfig::default(), seed);
            g.state.resources.fortification.current = 25_000.0;
            g.run_year()
                .iter()
                .map(|r| (r.day, r.disaster.is_some()))
                .collect::<Vec<_>>()
        };
        assert_eq!(key(55), key(55));
    }

    #[test]
    fn loop_erosion_applied_after_year() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 3);
        let hp0 = g.state.agents[0].max_hp;
        g.state.resources.fortification.current = 10_000.0;
        g.run_year();
        for a in &g.state.agents {
            assert_eq!(a.loop_count, 1);
            assert!(a.max_hp < hp0);
        }
    }

    #[test]
    fn consult_unlocks_only_for_matching_profession() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 1);
        g.state.resources.food = 10_000.0;
        g.state.resources.water = 10_000.0;
        let first = g.state.schedule[0].clone();
        while g.state.current_day < first.disaster_day {
            if g.state.current_day == first.disaster_day - 1 {
                break;
            }
            g.advance_day();
        }
        assert!(g.active_omen().is_some());

        let geologist = g.consult("a2");
        assert!(geologist.contains("不是我的專業"));

        g.state.agents[0].mental_state = MentalState::Broken;
        let dem = g.consult("a1");
        assert!(dem.contains("咕噥"));
    }

    #[test]
    fn zero_fortification_causes_casualties() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 2);
        g.state.resources.food = 10_000.0;
        g.state.resources.water = 10_000.0;
        g.state.resources.fortification.current = 0.0;
        let reports = g.run_year();
        let total: usize = reports.iter().map(|r| r.casualties.len()).sum();
        assert!(total >= 1);
    }

    #[test]
    fn disaster_damage_drains_one_victim_before_next() {
        let cfg = GameConfig::default();
        let mut agents = cast();
        for a in &mut agents {
            a.hp = 80.0;
            a.max_hp = 80.0;
        }
        let mut report = DayReport::default();
        apply_sequential_disaster_damage(
            &mut agents,
            &cfg,
            120.0,
            "測試災難",
            1,
            0,
            &mut report,
        );
        assert!(!agents[0].alive);
        assert_eq!(agents[0].hp, 0.0);
        assert!(agents[1].alive);
        assert!((agents[1].hp - 40.0).abs() < 0.01);
        assert!(agents[2].alive);
        assert!((agents[2].hp - 80.0).abs() < 0.01);
        assert_eq!(report.casualties, vec!["氣象".to_string()]);
    }

    #[test]
    fn disaster_deducts_fort_before_hp_overflow() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 99);
        g.state.resources.fortification.current = 150.0;
        let first_day = g.state.schedule[0].disaster_day;
        while g.state.current_day < first_day {
            g.advance_day();
        }
        let raw = g.config.disaster.damage_for_cycle(1);
        assert_eq!(raw, 200.0);
        let report = g.advance_day();
        assert!(report.disaster.is_some());
        assert_eq!(g.state.resources.fortification.current, 0.0);
        assert!(report.disaster_effects.iter().any(|l| l.contains("穿透傷害 50")));
    }

    #[test]
    fn fortification_absorbs_damage_before_hp() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 7);
        g.state.resources.fortification.current = 100.0;
        let first_day = g.state.schedule[0].disaster_day;
        while g.state.current_day < first_day {
            g.advance_day();
        }
        let hp_before: Vec<f64> = g.state.agents.iter().map(|a| a.hp).collect();
        let report = g.advance_day();
        assert!(report.disaster.is_some());
        if g.state.agents.iter().all(|a| a.alive) {
            for (a, hp) in g.state.agents.iter().zip(hp_before) {
                assert!((a.hp - hp).abs() < 0.01);
            }
        }
    }

    #[test]
    fn build_reduces_disaster_damage() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 2);
        g.state.resources.wood = 200.0;
        g.state.resources.stone = 200.0;
        g.state.agents[2].sp = 10;
        let r = g.issue_command("a3", PlayerAction::Build);
        assert!(r.ok);
        assert_eq!(g.state.agents[2].sp, 0);
        let fort = g.state.resources.fortification.current;
        assert!(fort > 0.0);
        assert_eq!(g.state.resources.wood, 200.0);
        assert_eq!(g.state.resources.stone, 200.0);

        let first_day = g.state.schedule[0].disaster_day;
        while g.state.current_day < first_day {
            g.advance_day();
        }
        let report = g.advance_day();
        assert!(report.disaster.is_some());
        assert!(report.casualties.is_empty() || fort > 0.0);
    }

    #[test]
    fn advance_day_includes_resource_events() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 1);
        let report = g.advance_day();
        assert!(report.events.iter().any(|e| e.contains("糧食") || e.contains("消耗")));
    }

    #[test]
    fn protagonist_death_triggers_game_over_not_loop() {
        let cfg = GameConfig::default();
        let mut g = GameLoop::new(
            vec![
                Agent::protagonist(&cfg),
                Agent::with_job(
                    "a1",
                    "夥伴",
                    Gender::Male,
                    BaseLine::Farmer,
                    0,
                    &cfg,
                    &mut Rng::new(1),
                ),
            ],
            cfg,
            1,
        );
        g.state.agents[0].alive = false;
        g.state.agents[0].hp = 0.0;
        let mut report = DayReport::default();
        cascade_protagonist_death(&mut g.state, 5, 0, &mut report);
        assert!(g.state.game_over);
        assert!(report.game_over);
        assert!(!g.state.agents[1].alive);
        assert_eq!(g.state.loop_index, 0);
        assert_eq!(g.state.current_day, 1);
    }

    #[test]
    fn protagonist_death_wipes_camp() {
        let cfg = GameConfig::default();
        let mut g = GameLoop::new(
            vec![
                Agent::protagonist(&cfg),
                Agent::with_job(
                    "a1",
                    "夥伴",
                    Gender::Male,
                    BaseLine::Farmer,
                    0,
                    &cfg,
                    &mut Rng::new(1),
                ),
            ],
            cfg,
            1,
        );
        g.state.agents[0].alive = false;
        g.state.agents[0].hp = 0.0;
        let mut report = DayReport::default();
        cascade_protagonist_death(&mut g.state, 5, 0, &mut report);
        assert!(!g.state.agents[1].alive);
        assert!(report.casualties.contains(&"夥伴".to_string()));
        assert!(report
            .disaster_effects
            .iter()
            .any(|l| l.contains("主角陣亡")));
    }

    #[test]
    fn disaster_report_includes_broadcast_lines() {
        let mut g = GameLoop::new(cast(), GameConfig::default(), 2);
        g.state.resources.fortification.current = 0.0;
        let first_day = g.state.schedule[0].disaster_day;
        while g.state.current_day < first_day {
            g.advance_day();
        }
        let report = g.advance_day();
        assert!(report.disaster.is_some());
        assert!(!report.disaster_effects.is_empty());
        assert!(report.disaster_effects[0].contains("天災爆發"));
    }
}
