//! 職業體系：7 基本職 × 3 品級（一般／進階／傳奇）× 0～10 階。
//! 每職業僅一項對口工作（品級決定工作名稱等級）；探索全員可用。

use serde::{Deserialize, Serialize};

use crate::config::{GameConfig, ProfessionConfig};
use crate::models::{Agent, DisasterType, PlayerAction};
use crate::rng::Rng;
use crate::stats::{StatAxis, Stats};

/// 七種基本職業線（含獨立醫療系）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseLine {
    /// 農民系
    Farmer,
    /// 樵夫系
    Lumberjack,
    /// 礦工系
    Miner,
    /// 水系（担水人）
    Water,
    /// 流浪者系
    Wanderer,
    /// 學徒系
    Apprentice,
    /// 醫療系（药童）
    Medical,
}

/// 品級：一般 → 進階 → 傳奇（最多升等兩次）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfessionGrade {
    Basic,
    Advanced,
    Legend,
}

impl ProfessionGrade {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => ProfessionGrade::Advanced,
            2 => ProfessionGrade::Legend,
            _ => ProfessionGrade::Basic,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            ProfessionGrade::Basic => 0,
            ProfessionGrade::Advanced => 1,
            ProfessionGrade::Legend => 2,
        }
    }
}

/// 舊 API 相容：基本職名稱別名。
pub type JobKind = BaseLine;

impl BaseLine {
    pub const BASIC_POOL: [BaseLine; 7] = [
        BaseLine::Farmer,
        BaseLine::Lumberjack,
        BaseLine::Miner,
        BaseLine::Water,
        BaseLine::Wanderer,
        BaseLine::Apprentice,
        BaseLine::Medical,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BaseLine::Farmer => "農民",
            BaseLine::Lumberjack => "樵夫",
            BaseLine::Miner => "礦工",
            BaseLine::Water => "担水人",
            BaseLine::Wanderer => "流浪者",
            BaseLine::Apprentice => "學徒",
            BaseLine::Medical => "药童",
        }
    }

    pub fn primary_axis(self) -> StatAxis {
        match self {
            BaseLine::Farmer | BaseLine::Wanderer => StatAxis::Agi,
            BaseLine::Lumberjack | BaseLine::Miner => StatAxis::Str,
            BaseLine::Water | BaseLine::Medical => StatAxis::Sta,
            BaseLine::Apprentice => StatAxis::Wis,
        }
    }

    pub fn branch_count(self, _grade: ProfessionGrade) -> u8 {
        1
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ProfessionSlot {
    pub line: Option<BaseLine>,
    #[serde(default)]
    pub grade: u8,
    #[serde(default)]
    pub branch: u8,
    pub tier: u8,
    /// 自上次升階以來的對口工作次數（保底升階）。
    #[serde(default)]
    pub tier_action_count: u32,
    /// 自上次升品以來的對口工作次數（保底升品）。
    #[serde(default)]
    pub grade_action_count: u32,
}

impl ProfessionSlot {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn with_line(line: BaseLine, tier: u8) -> Self {
        Self {
            line: Some(line),
            grade: 0,
            branch: 0,
            tier,
            tier_action_count: 0,
            grade_action_count: 0,
        }
    }

    /// 舊 API：以基本職 + 階級建立。
    pub fn with_job(kind: BaseLine, tier: u8) -> Self {
        Self::with_line(kind, tier)
    }

    pub fn grade_enum(&self) -> ProfessionGrade {
        ProfessionGrade::from_u8(self.grade)
    }

    pub fn display(&self) -> String {
        match self.line {
            Some(line) => format!("{}階{}", self.tier, job_title(line, self.grade_enum())),
            None => "無職業".to_string(),
        }
    }

    pub fn counterpart_action(&self) -> Option<PlayerAction> {
        let line = self.line?;
        profession_work(line)
    }

    pub fn work_actions(&self) -> Vec<PlayerAction> {
        self.counterpart_action().into_iter().collect()
    }

    pub fn can_do_action(&self, action: PlayerAction) -> bool {
        if action == PlayerAction::Explore {
            return true;
        }
        self.work_actions().contains(&action)
    }

    pub fn expertise(&self) -> &'static [DisasterType] {
        let Some(line) = self.line else {
            return &[];
        };
        if self.grade_enum() == ProfessionGrade::Basic {
            return &[];
        }
        match line {
            BaseLine::Miner => &[
                DisasterType::Earthquake,
                DisasterType::Landslide,
                DisasterType::Volcano,
            ],
            BaseLine::Wanderer => &[DisasterType::ToxicFog, DisasterType::AcidRain],
            BaseLine::Apprentice if self.grade_enum() == ProfessionGrade::Legend => &[
                DisasterType::HeavyRain,
                DisasterType::AcidRain,
                DisasterType::Tornado,
            ],
            _ => &[],
        }
    }

    pub fn is_doctor(&self) -> bool {
        matches!(self.line, Some(BaseLine::Medical)) && self.grade >= 1
    }

    /// 醫療系傳奇（藥聖）：每日祝福加五維。
    pub fn is_clergy(&self) -> bool {
        matches!(self.line, Some(BaseLine::Medical)) && self.grade >= 2
    }

    #[deprecated(note = "use is_doctor or is_clergy")]
    pub fn is_medical_healer(&self) -> bool {
        self.is_clergy()
    }

    pub fn is_legend_apprentice(&self) -> bool {
        matches!(
            (self.line, self.grade_enum()),
            (Some(BaseLine::Apprentice), ProfessionGrade::Legend)
        )
    }

    pub fn job_bonus_applies(&self, action: PlayerAction) -> bool {
        self.counterpart_action() == Some(action)
    }

    pub fn passive_food_line(&self) -> bool {
        matches!(self.line, Some(BaseLine::Farmer))
    }

    pub fn passive_water_line(&self) -> bool {
        matches!(self.line, Some(BaseLine::Water))
    }

    pub fn passive_wood_line(&self) -> bool {
        matches!(self.line, Some(BaseLine::Lumberjack))
    }

    pub fn passive_stone_line(&self) -> bool {
        matches!(self.line, Some(BaseLine::Miner))
    }
}

/// 職業稱號（品級 0／1／2 各一條路線）。
pub fn job_title(line: BaseLine, grade: ProfessionGrade) -> &'static str {
    match (line, grade) {
        (BaseLine::Farmer, ProfessionGrade::Basic) => "農民",
        (BaseLine::Farmer, ProfessionGrade::Advanced) => "農師",
        (BaseLine::Farmer, ProfessionGrade::Legend) => "豐收使",

        (BaseLine::Lumberjack, ProfessionGrade::Basic) => "樵夫",
        (BaseLine::Lumberjack, ProfessionGrade::Advanced) => "木匠",
        (BaseLine::Lumberjack, ProfessionGrade::Legend) => "大匠",

        (BaseLine::Miner, ProfessionGrade::Basic) => "礦工",
        (BaseLine::Miner, ProfessionGrade::Advanced) => "工頭",
        (BaseLine::Miner, ProfessionGrade::Legend) => "礦山主",

        (BaseLine::Water, ProfessionGrade::Basic) => "担水人",
        (BaseLine::Water, ProfessionGrade::Advanced) => "引水师",
        (BaseLine::Water, ProfessionGrade::Legend) => "泉誓者",

        (BaseLine::Wanderer, ProfessionGrade::Basic) => "流浪者",
        (BaseLine::Wanderer, ProfessionGrade::Advanced) => "探險家",
        (BaseLine::Wanderer, ProfessionGrade::Legend) => "開拓者",

        (BaseLine::Apprentice, ProfessionGrade::Basic) => "學徒",
        (BaseLine::Apprentice, ProfessionGrade::Advanced) => "工匠",
        (BaseLine::Apprentice, ProfessionGrade::Legend) => "築城師",

        (BaseLine::Medical, ProfessionGrade::Basic) => "药童",
        (BaseLine::Medical, ProfessionGrade::Advanced) => "藥師",
        (BaseLine::Medical, ProfessionGrade::Legend) => "藥聖",
    }
}

/// 職業對口工作（品級只改按鈕文案，見 `PlayerAction::label_for_grade`）。
fn profession_work(line: BaseLine) -> Option<PlayerAction> {
    match line {
        BaseLine::Farmer => Some(PlayerAction::Gather),
        BaseLine::Lumberjack => Some(PlayerAction::ChopWood),
        BaseLine::Miner => Some(PlayerAction::Mine),
        BaseLine::Water => Some(PlayerAction::DrawWater),
        BaseLine::Wanderer => Some(PlayerAction::Explore),
        BaseLine::Apprentice => Some(PlayerAction::Build),
        BaseLine::Medical => Some(PlayerAction::Herbalism),
    }
}

pub struct PostActionRoll {
    pub tier_up_msg: Option<String>,
    pub grade_up_msg: Option<String>,
    pub discover_msg: Option<String>,
}

/// 主角五階段升等品階名稱。
pub fn protagonist_title(grade: u8) -> &'static str {
    match grade {
        1 => "英雄",
        2 => "傳奇",
        3 => "守島者",
        4 => "救世主",
        _ => "主角",
    }
}

/// 下一階段升等目標（已達頂點則 None）。
pub fn protagonist_next_title(grade: u8, max_grade: u8) -> Option<&'static str> {
    if grade >= max_grade {
        return None;
    }
    Some(protagonist_title(grade + 1))
}

pub fn protagonist_display(tier: u8, grade: u8) -> String {
    format!("{}階{}", tier, protagonist_title(grade))
}

/// 主角可執行全部生活／專業工作；晉階／升等走 `after_protagonist_work`。
pub fn protagonist_work_actions() -> Vec<PlayerAction> {
    vec![
        PlayerAction::Gather,
        PlayerAction::ChopWood,
        PlayerAction::Mine,
        PlayerAction::DrawWater,
        PlayerAction::Herbalism,
        PlayerAction::Build,
        PlayerAction::Explore,
    ]
}

/// 主角每次工作後的升階／升等（不依職業線；升等與升階獨立判定）。
pub fn after_protagonist_work(
    slot: &mut ProfessionSlot,
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &GameConfig,
    rng: &mut Rng,
) -> PostActionRoll {
    let cap = cfg.character.stat_cap_for_tier(slot.tier);
    let mut out = PostActionRoll {
        tier_up_msg: None,
        grade_up_msg: None,
        discover_msg: None,
    };

    slot.tier_action_count += 1;
    slot.grade_action_count += 1;
    try_grade_up_protagonist(slot, stats, max_stats, cfg, rng, cap, &mut out);
    try_tier_up_protagonist(slot, stats, max_stats, cfg, rng, cap, &mut out);
    out
}

fn tier_pity_hit(cfg: &ProfessionConfig, tier: u8, count: u32) -> bool {
    count >= cfg.tier_pity_threshold(tier)
}

fn grade_pity_hit(cfg: &ProfessionConfig, grade: u8, count: u32) -> bool {
    count >= cfg.grade_pity_threshold(grade)
}

fn try_tier_up_protagonist(
    slot: &mut ProfessionSlot,
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &GameConfig,
    rng: &mut Rng,
    _cap: u8,
    out: &mut PostActionRoll,
) {
    if slot.tier >= cfg.profession.max_tier {
        return;
    }
    let chance = cfg.profession.tier_up_roll_chance(slot.tier);
    let force = tier_pity_hit(&cfg.profession, slot.tier, slot.tier_action_count);
    if !force && (chance <= 0.0 || rng.next_f64() >= chance) {
        return;
    }
    slot.tier += 1;
    slot.tier_action_count = 0;
    let cap = cfg.character.stat_cap_for_tier(slot.tier);
    crate::stats::clamp_stats_pair(stats, max_stats, cap);
    apply_protagonist_tier_growth(stats, max_stats, &cfg.profession, rng, cap);
    out.tier_up_msg = Some(format!("晉升為 {}", protagonist_display(slot.tier, slot.grade)));
}

fn try_grade_up_protagonist(
    slot: &mut ProfessionSlot,
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &GameConfig,
    rng: &mut Rng,
    cap: u8,
    out: &mut PostActionRoll,
) {
    if slot.grade >= cfg.profession.protagonist_max_grade {
        return;
    }
    let chance = cfg.profession.grade_up_roll_chance(slot.tier);
    let force = grade_pity_hit(&cfg.profession, slot.grade, slot.grade_action_count);
    if !force && rng.next_f64() >= chance {
        return;
    }
    slot.grade += 1;
    slot.grade_action_count = 0;
    apply_protagonist_grade_growth(slot.grade, stats, max_stats, &cfg.profession, rng, cap);
    out.grade_up_msg = Some(format!("升格為 {}", protagonist_title(slot.grade)));
}

fn apply_protagonist_tier_growth(
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &ProfessionConfig,
    rng: &mut Rng,
    cap: u8,
) {
    for axis in [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ] {
        let p = rng.float(cfg.other_growth_min, cfg.other_growth_max);
        grow_axis(stats, max_stats, axis, p, cap);
    }
}

fn apply_protagonist_grade_growth(
    grade: u8,
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &ProfessionConfig,
    rng: &mut Rng,
    cap: u8,
) {
    let n = grade.max(1) as f64;
    for axis in [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ] {
        let lo = cfg.spec_growth_base_min * 0.5 + cfg.spec_growth_n_mul * n;
        let hi = cfg.spec_growth_base_max * 0.5 + cfg.spec_growth_n_mul * n + 15.0;
        let p = rng.float(lo, hi);
        grow_axis(stats, max_stats, axis, p, cap);
    }
}

pub fn after_counterpart_work(
    slot: &mut ProfessionSlot,
    stats: &mut Stats,
    max_stats: &mut Stats,
    action: PlayerAction,
    cfg: &GameConfig,
    rng: &mut Rng,
) -> PostActionRoll {
    let cap = cfg.character.stat_cap_for_tier(slot.tier);
    let mut out = PostActionRoll {
        tier_up_msg: None,
        grade_up_msg: None,
        discover_msg: None,
    };

    if slot.line.is_none() {
        return out;
    }

    if slot.counterpart_action() != Some(action) {
        return out;
    }

    slot.tier_action_count += 1;
    slot.grade_action_count += 1;
    try_grade_up(slot, stats, max_stats, action, cfg, rng, cap, &mut out);
    try_tier_up(slot, stats, max_stats, cfg, rng, cap, &mut out);

    out
}

fn try_tier_up(
    slot: &mut ProfessionSlot,
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &GameConfig,
    rng: &mut Rng,
    _cap: u8,
    out: &mut PostActionRoll,
) {
    if slot.tier >= cfg.profession.max_tier {
        return;
    }
    let chance = cfg.profession.tier_up_roll_chance(slot.tier);
    let force = tier_pity_hit(&cfg.profession, slot.tier, slot.tier_action_count);
    if !force && (chance <= 0.0 || rng.next_f64() >= chance) {
        return;
    }
    slot.tier += 1;
    slot.tier_action_count = 0;
    let line = slot.line.unwrap();
    let cap = cfg.character.stat_cap_for_tier(slot.tier);
    crate::stats::clamp_stats_pair(stats, max_stats, cap);
    apply_tier_growth(line, slot.tier, stats, max_stats, &cfg.profession, rng, cap);
    out.tier_up_msg = Some(format!("晉升為 {}", slot.display()));
}

fn try_grade_up(
    slot: &mut ProfessionSlot,
    stats: &mut Stats,
    max_stats: &mut Stats,
    _action: PlayerAction,
    cfg: &GameConfig,
    rng: &mut Rng,
    cap: u8,
    out: &mut PostActionRoll,
) {
    if slot.grade >= ProfessionGrade::Legend.as_u8() {
        return;
    }
    let chance = cfg.profession.grade_up_roll_chance(slot.tier);
    let force = grade_pity_hit(&cfg.profession, slot.grade, slot.grade_action_count);
    if !force && rng.next_f64() >= chance {
        return;
    }
    let line = slot.line.unwrap();
    slot.grade += 1;
    slot.grade_action_count = 0;
    slot.branch = 0;
    apply_grade_growth(line, slot.grade, stats, max_stats, &cfg.profession, rng, cap);
    let title = job_title(line, slot.grade_enum());
    out.grade_up_msg = Some(format!("職業升等：{}", title));
}

fn apply_tier_growth(
    line: BaseLine,
    tier: u8,
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &ProfessionConfig,
    rng: &mut Rng,
    cap: u8,
) {
    let (lo, hi) = cfg.spec_growth_range(tier.max(1));
    let primary = line.primary_axis();
    let pct = rng.float(lo, hi);
    grow_axis(stats, max_stats, primary, pct, cap);
    for axis in [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ] {
        if axis == primary {
            continue;
        }
        let p = rng.float(cfg.other_growth_min, cfg.other_growth_max);
        grow_axis(stats, max_stats, axis, p, cap);
    }
}

fn apply_grade_growth(
    line: BaseLine,
    grade: u8,
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &ProfessionConfig,
    rng: &mut Rng,
    cap: u8,
) {
    let n = grade.max(1) as f64;
    let (lo, hi) = (
        cfg.spec_growth_base_min + cfg.spec_growth_n_mul * n + 20.0,
        cfg.spec_growth_base_max + cfg.spec_growth_n_mul * n + 30.0,
    );
    let primary = line.primary_axis();
    let pct = rng.float(lo, hi);
    grow_axis(stats, max_stats, primary, pct, cap);
    for axis in [
        StatAxis::Str,
        StatAxis::Agi,
        StatAxis::Wis,
        StatAxis::Sta,
        StatAxis::Luk,
    ] {
        let p = rng.float(cfg.other_growth_min + 5.0, cfg.other_growth_max + 10.0);
        grow_axis(stats, max_stats, axis, p, cap);
    }
}

fn grow_axis(stats: &mut Stats, max_stats: &mut Stats, axis: StatAxis, pct: f64, cap: u8) {
    let cur = stats.get(axis) as f64;
    let grown = (cur * (1.0 + pct / 100.0)).ceil() as u8;
    let new_v = grown.min(cap);
    stats.set(axis, new_v);
    max_stats.set(axis, max_stats.get(axis).max(new_v));
}

fn alive_count_on_line(agents: &[Agent], line: BaseLine) -> usize {
    agents
        .iter()
        .filter(|a| a.alive && a.job.line == Some(line))
        .count()
}

fn profession_line_has_room(agents: &[Agent], line: BaseLine, max: u8) -> bool {
    alive_count_on_line(agents, line) < max as usize
}

fn available_profession_lines(agents: &[Agent], cfg: &ProfessionConfig) -> Vec<BaseLine> {
    BaseLine::BASIC_POOL
        .iter()
        .copied()
        .filter(|line| profession_line_has_room(agents, *line, cfg.max_per_profession_line))
        .collect()
}

/// 野外遭遇職業分佈：90% 無職業、9% tier0、0.5% tier1、0.5% tier2（徵得時 grade=0）。
pub fn roll_recruit_job(agents: &[Agent], rng: &mut Rng, cfg: &ProfessionConfig) -> ProfessionSlot {
    let raw: [(f64, Option<BaseLine>, u8); 4] = [
        (cfg.spawn_none, None, 0),
        (cfg.spawn_tier0, Some(*rng.choice(&BaseLine::BASIC_POOL)), 0),
        (cfg.spawn_tier1, Some(*rng.choice(&BaseLine::BASIC_POOL)), 1),
        (cfg.spawn_tier2, Some(*rng.choice(&BaseLine::BASIC_POOL)), 2),
    ];

    let sum: f64 = raw.iter().map(|(p, _, _)| p).sum();
    let r = rng.next_f64() * sum;
    let mut acc = 0.0;
    for (p, job_line, tier) in raw {
        acc += p;
        if r < acc {
            if let Some(line) = job_line {
                if !profession_line_has_room(agents, line, cfg.max_per_profession_line) {
                    return ProfessionSlot::none();
                }
                return ProfessionSlot {
                    line: Some(line),
                    grade: 0,
                    branch: 0,
                    tier,
                    tier_action_count: 0,
                    grade_action_count: 0,
                };
            }
            return ProfessionSlot {
                line: None,
                grade: 0,
                branch: 0,
                tier,
                tier_action_count: 0,
                grade_action_count: 0,
            };
        }
    }
    ProfessionSlot::none()
}

/// 名額滿時無職業者悟職：先過 `self_discover_chance`，再依 tier0/1/2 權重抽線與階。
pub fn roll_self_discover_job(
    agents: &[Agent],
    rng: &mut Rng,
    cfg: &ProfessionConfig,
) -> Option<ProfessionSlot> {
    if cfg.self_discover_chance <= 0.0 || rng.next_f64() >= cfg.self_discover_chance {
        return None;
    }
    let available = available_profession_lines(agents, cfg);
    if available.is_empty() {
        return None;
    }
    let raw: [(f64, u8); 3] = [
        (cfg.spawn_tier0, 0),
        (cfg.spawn_tier1, 1),
        (cfg.spawn_tier2, 2),
    ];
    let sum: f64 = raw.iter().map(|(p, _)| p).sum();
    if sum <= 0.0 {
        return None;
    }
    let r = rng.next_f64() * sum;
    let mut acc = 0.0;
    for (p, tier) in raw {
        acc += p;
        if r < acc {
            let line = *rng.choice(&available);
            return Some(ProfessionSlot {
                line: Some(line),
                grade: 0,
                branch: 0,
                tier,
                tier_action_count: 0,
                grade_action_count: 0,
            });
        }
    }
    None
}

impl BaseLine {
    pub fn can_do_action(job: Option<BaseLine>, action: PlayerAction, slot: Option<&ProfessionSlot>) -> bool {
        if let Some(s) = slot {
            return s.can_do_action(action);
        }
        if action == PlayerAction::Explore {
            return true;
        }
        match job {
            None => false,
            Some(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Stats;

    #[test]
    fn none_job_only_explore() {
        let slot = ProfessionSlot::none();
        assert!(!slot.can_do_action(PlayerAction::Gather));
        assert!(slot.can_do_action(PlayerAction::Explore));
        assert!(!slot.can_do_action(PlayerAction::ChopWood));
        assert!(slot.work_actions().is_empty());
    }

    #[test]
    fn farmer_gather_only_food_tier_by_grade() {
        let g0 = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        assert_eq!(g0.counterpart_action(), Some(PlayerAction::Gather));
        assert_eq!(
            PlayerAction::Gather.label_for_grade(g0.grade_enum()),
            "採集"
        );

        let mut g1 = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        g1.grade = 1;
        assert_eq!(g1.counterpart_action(), Some(PlayerAction::Gather));
        assert_eq!(
            PlayerAction::Gather.label_for_grade(g1.grade_enum()),
            "狩獵"
        );

        let mut g2 = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        g2.grade = 2;
        assert_eq!(
            PlayerAction::Gather.label_for_grade(g2.grade_enum()),
            "牧場"
        );
    }

    #[test]
    fn water_line_draw_water() {
        let slot = ProfessionSlot::with_line(BaseLine::Water, 0);
        assert_eq!(slot.work_actions(), vec![PlayerAction::DrawWater]);
        let mut advanced = slot;
        advanced.grade = 2;
        assert_eq!(advanced.work_actions(), vec![PlayerAction::DrawWater]);
    }

    #[test]
    fn wanderer_explore_only() {
        let slot = ProfessionSlot::with_line(BaseLine::Wanderer, 0);
        assert_eq!(slot.work_actions(), vec![PlayerAction::Explore]);
        assert!(slot.can_do_action(PlayerAction::Explore));
        assert!(!slot.can_do_action(PlayerAction::Gather));
    }

    #[test]
    fn medical_herbalism() {
        let slot = ProfessionSlot::with_line(BaseLine::Medical, 0);
        assert_eq!(slot.work_actions(), vec![PlayerAction::Herbalism]);
    }

    #[test]
    fn each_line_has_exactly_one_work() {
        for line in [
            BaseLine::Farmer,
            BaseLine::Lumberjack,
            BaseLine::Miner,
            BaseLine::Water,
            BaseLine::Wanderer,
            BaseLine::Apprentice,
            BaseLine::Medical,
        ] {
            for grade in [0u8, 1, 2] {
                let mut slot = ProfessionSlot::with_line(line, 3);
                slot.grade = grade;
                assert_eq!(slot.work_actions().len(), 1);
            }
        }
    }

    #[test]
    fn medical_grade_roles() {
        let mut med = ProfessionSlot::with_line(BaseLine::Medical, 0);
        assert!(!med.is_doctor());
        assert!(!med.is_clergy());

        med.grade = 1;
        assert!(med.is_doctor());
        assert!(!med.is_clergy());

        med.grade = 2;
        assert!(med.is_doctor());
        assert!(med.is_clergy());
    }

    #[test]
    fn tier_up_chance_by_tier() {
        let cfg = GameConfig::default();
        assert!((cfg.profession.tier_up_display_chance(0) - 0.0).abs() < 1e-9);
        assert!((cfg.profession.tier_up_display_chance(5) - 0.001).abs() < 1e-9);
        assert!((cfg.profession.tier_up_display_chance(10) - 0.002).abs() < 1e-9);
        assert!((cfg.profession.tier_up_display_chance(3) - 0.0006).abs() < 1e-9);
        assert!((cfg.profession.tier_up_roll_chance(0) - 0.0002).abs() < 1e-9);
        assert!((cfg.profession.tier_up_roll_chance(4) - 0.001).abs() < 1e-9);
        assert!((cfg.profession.tier_up_roll_chance(9) - 0.002).abs() < 1e-9);
        assert!((cfg.profession.grade_up_display_chance(0) - 0.0).abs() < 1e-9);
        assert!((cfg.profession.grade_up_display_chance(10) - 0.0002).abs() < 1e-9);
        assert!((cfg.profession.grade_up_roll_chance(0) - 0.00002).abs() < 1e-9);
        assert!((cfg.profession.grade_up_roll_chance(9) - 0.0002).abs() < 1e-9);
    }

    #[test]
    fn tier_pity_thresholds() {
        let cfg = GameConfig::default();
        assert_eq!(cfg.profession.tier_pity_threshold(0), 500);
        assert_eq!(cfg.profession.tier_pity_threshold(1), 1000);
        assert_eq!(cfg.profession.tier_pity_threshold(2), 1500);
        assert_eq!(cfg.profession.tier_pity_threshold(3), 2000);
        assert_eq!(cfg.profession.tier_pity_threshold(9), 5000);
        assert_eq!(cfg.profession.grade_pity_threshold(0), 15_000);
        assert_eq!(cfg.profession.grade_pity_threshold(1), 50_000);
        assert_eq!(cfg.profession.grade_pity_threshold(2), 50_000);
    }

    #[test]
    fn tier_pity_promotes_at_threshold() {
        use crate::stats::Stats;

        let cfg = GameConfig::default();
        let mut slot = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        slot.tier_action_count = 499;
        let mut stats = Stats::default();
        let mut max_stats = Stats::default();
        max_stats.str = 20;
        let mut rng = Rng::new(99_999);
        let roll = after_counterpart_work(
            &mut slot,
            &mut stats,
            &mut max_stats,
            PlayerAction::Gather,
            &cfg,
            &mut rng,
        );
        assert!(roll.tier_up_msg.is_some());
        assert_eq!(slot.tier, 1);
        assert_eq!(slot.tier_action_count, 0);
        assert_eq!(slot.grade_action_count, 1);
    }

    #[test]
    fn grade_pity_does_not_reset_tier_count() {
        use crate::stats::Stats;

        let cfg = GameConfig::default();
        let mut slot = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        slot.tier_action_count = 50;
        slot.grade_action_count = 14_999;
        let mut stats = Stats::default();
        let mut max_stats = Stats::default();
        max_stats.str = 20;
        let mut rng = Rng::new(88_888);
        let roll = after_counterpart_work(
            &mut slot,
            &mut stats,
            &mut max_stats,
            PlayerAction::Gather,
            &cfg,
            &mut rng,
        );
        assert!(roll.grade_up_msg.is_some());
        assert_eq!(slot.grade, 1);
        assert_eq!(slot.tier_action_count, 51);
        assert_eq!(slot.grade_action_count, 0);
    }

    #[test]
    fn roll_recruit_job_distribution() {
        let cfg = GameConfig::default();
        let agents: Vec<Agent> = Vec::new();
        let mut none = 0;
        let mut t0 = 0;
        let mut high = 0;
        for seed in 0..10_000u32 {
            let job = roll_recruit_job(&agents, &mut Rng::new(seed), &cfg.profession);
            match job.line {
                None => none += 1,
                Some(_) if job.tier == 0 => t0 += 1,
                Some(_) => high += 1,
            }
        }
        assert!((none as f64 / 10_000.0 - 0.90).abs() < 0.02);
        assert!((t0 as f64 / 10_000.0 - 0.09).abs() < 0.02);
        assert!((high as f64 / 10_000.0 - 0.01).abs() < 0.01);
    }

    #[test]
    fn roll_self_discover_job_rate() {
        let cfg = GameConfig::default();
        let agents: Vec<Agent> = Vec::new();
        let mut hits = 0;
        for seed in 0..20_000u32 {
            if roll_self_discover_job(&agents, &mut Rng::new(seed), &cfg.profession).is_some() {
                hits += 1;
            }
        }
        assert!(
            (hits as f64 / 20_000.0 - 0.05).abs() < 0.008,
            "expected ~5% self discover, got {}",
            hits as f64 / 20_000.0
        );
    }
}
