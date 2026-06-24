//! 職業體系：7 基本職 × 3 品級（一般／進階／傳奇）× 0～5 階。
//! 探索／休整常駐且不計入工作技能數；階級 0～5 對應 3/4/4/5/5/6 項技能。

use serde::{Deserialize, Serialize};

use crate::config::{GameConfig, ProfessionConfig};
use crate::models::{DisasterType, PlayerAction};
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

    pub fn branch_count(self, grade: ProfessionGrade) -> u8 {
        if grade == ProfessionGrade::Basic {
            return 1;
        }
        match self {
            BaseLine::Lumberjack => 2,
            _ => 3,
        }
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
    #[serde(default)]
    pub tier_action_count: u32,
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
            Some(line) => format!(
                "{}階{}",
                self.tier.min(5),
                job_title(line, self.grade_enum(), self.branch)
            ),
            None => "無職業".to_string(),
        }
    }

    pub fn counterpart_action(&self) -> Option<PlayerAction> {
        let line = self.line?;
        Some(counterpart_for(line, self.grade_enum(), self.branch))
    }

    pub fn work_actions(&self) -> Vec<PlayerAction> {
        let Some(line) = self.line else {
            return vec![PlayerAction::Gather, PlayerAction::CarryWater];
        };
        let pool = work_pool(line, self.grade_enum(), self.branch);
        let n = skill_count_for_tier(self.tier);
        pool.into_iter().take(n).collect()
    }

    pub fn can_do_action(&self, action: PlayerAction) -> bool {
        if matches!(action, PlayerAction::Rest | PlayerAction::Explore) {
            return true;
        }
        match self.line {
            None => matches!(action, PlayerAction::Gather | PlayerAction::CarryWater),
            Some(_) => self.work_actions().contains(&action),
        }
    }

    pub fn expertise(&self) -> &'static [DisasterType] {
        let Some(line) = self.line else {
            return &[];
        };
        if self.grade_enum() == ProfessionGrade::Basic {
            return &[];
        }
        match (line, self.branch) {
            (BaseLine::Miner, 1) => &[
                DisasterType::Earthquake,
                DisasterType::Landslide,
                DisasterType::Volcano,
            ],
            (BaseLine::Wanderer, 1) => &[DisasterType::ToxicFog, DisasterType::AcidRain],
            (BaseLine::Apprentice, 0) if self.grade_enum() == ProfessionGrade::Legend => {
                &[
                    DisasterType::HeavyRain,
                    DisasterType::AcidRain,
                    DisasterType::Tornado,
                ]
            }
            _ => &[],
        }
    }

    pub fn is_medical_healer(&self) -> bool {
        matches!(
            (self.line, self.grade_enum(), self.branch),
            (Some(BaseLine::Medical), ProfessionGrade::Legend, 0)
        )
    }

    pub fn is_engineer_build(&self) -> bool {
        matches!(
            (self.line, self.grade_enum(), self.branch),
            (Some(BaseLine::Apprentice), ProfessionGrade::Advanced, 2)
                | (Some(BaseLine::Apprentice), ProfessionGrade::Legend, 2)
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

/// 0～5 階可用工作技能數（不含探索／休整）。
pub fn skill_count_for_tier(tier: u8) -> usize {
    match tier.min(5) {
        0 => 3,
        1 => 4,
        2 => 4,
        3 => 5,
        4 => 5,
        _ => 6,
    }
}

pub fn job_title(line: BaseLine, grade: ProfessionGrade, branch: u8) -> &'static str {
    match (line, grade, branch) {
        (BaseLine::Farmer, ProfessionGrade::Basic, _) => "農民",
        (BaseLine::Farmer, ProfessionGrade::Advanced, 0) => "獵人",
        (BaseLine::Farmer, ProfessionGrade::Advanced, 1) => "農師",
        (BaseLine::Farmer, ProfessionGrade::Advanced, _) => "藥農",
        (BaseLine::Farmer, ProfessionGrade::Legend, 0) => "神獵",
        (BaseLine::Farmer, ProfessionGrade::Legend, 1) => "豐收使",
        (BaseLine::Farmer, ProfessionGrade::Legend, _) => "藥王",

        (BaseLine::Lumberjack, ProfessionGrade::Basic, _) => "樵夫",
        (BaseLine::Lumberjack, ProfessionGrade::Advanced, 0) => "木匠",
        (BaseLine::Lumberjack, ProfessionGrade::Advanced, _) => "守林人",
        (BaseLine::Lumberjack, ProfessionGrade::Legend, 0) => "大匠",
        (BaseLine::Lumberjack, ProfessionGrade::Legend, _) => "森守",

        (BaseLine::Miner, ProfessionGrade::Basic, _) => "礦工",
        (BaseLine::Miner, ProfessionGrade::Advanced, 0) => "石匠",
        (BaseLine::Miner, ProfessionGrade::Advanced, 1) => "地質師",
        (BaseLine::Miner, ProfessionGrade::Advanced, _) => "工頭",
        (BaseLine::Miner, ProfessionGrade::Legend, 0) => "築基師",
        (BaseLine::Miner, ProfessionGrade::Legend, 1) => "地脈者",
        (BaseLine::Miner, ProfessionGrade::Legend, _) => "礦山主",

        (BaseLine::Water, ProfessionGrade::Basic, _) => "担水人",
        (BaseLine::Water, ProfessionGrade::Advanced, 0) => "引水师",
        (BaseLine::Water, ProfessionGrade::Advanced, 1) => "水夫",
        (BaseLine::Water, ProfessionGrade::Advanced, _) => "尋泉人",
        (BaseLine::Water, ProfessionGrade::Legend, 0) => "泉誓者",
        (BaseLine::Water, ProfessionGrade::Legend, 1) => "載泉使",
        (BaseLine::Water, ProfessionGrade::Legend, _) => "開渠者",

        (BaseLine::Wanderer, ProfessionGrade::Basic, _) => "流浪者",
        (BaseLine::Wanderer, ProfessionGrade::Advanced, 0) => "探險家",
        (BaseLine::Wanderer, ProfessionGrade::Advanced, 1) => "博物學家",
        (BaseLine::Wanderer, ProfessionGrade::Advanced, _) => "斥候",
        (BaseLine::Wanderer, ProfessionGrade::Legend, 0) => "開拓者",
        (BaseLine::Wanderer, ProfessionGrade::Legend, 1) => "野外專家",
        (BaseLine::Wanderer, ProfessionGrade::Legend, _) => "尋路者",

        (BaseLine::Apprentice, ProfessionGrade::Basic, _) => "學徒",
        (BaseLine::Apprentice, ProfessionGrade::Advanced, 0) => "學者",
        (BaseLine::Apprentice, ProfessionGrade::Advanced, 1) => "士兵",
        (BaseLine::Apprentice, ProfessionGrade::Advanced, _) => "工程學徒",
        (BaseLine::Apprentice, ProfessionGrade::Legend, 0) => "賢者",
        (BaseLine::Apprentice, ProfessionGrade::Legend, 1) => "守城將",
        (BaseLine::Apprentice, ProfessionGrade::Legend, _) => "築城師",

        (BaseLine::Medical, ProfessionGrade::Basic, _) => "药童",
        (BaseLine::Medical, ProfessionGrade::Advanced, 0) => "護工",
        (BaseLine::Medical, ProfessionGrade::Advanced, 1) => "調劑師",
        (BaseLine::Medical, ProfessionGrade::Advanced, _) => "行脚医",
        (BaseLine::Medical, ProfessionGrade::Legend, 0) => "神職者",
        (BaseLine::Medical, ProfessionGrade::Legend, 1) => "藥聖",
        (BaseLine::Medical, ProfessionGrade::Legend, _) => "華陀使",
    }
}

fn counterpart_for(line: BaseLine, grade: ProfessionGrade, branch: u8) -> PlayerAction {
    match (line, grade, branch) {
        (BaseLine::Farmer, ProfessionGrade::Basic, _) => PlayerAction::Gather,
        (BaseLine::Farmer, ProfessionGrade::Advanced, 0) => PlayerAction::Hunt,
        (BaseLine::Farmer, _, _) => PlayerAction::Gather,

        (BaseLine::Lumberjack, _, _) => PlayerAction::ChopWood,

        (BaseLine::Miner, ProfessionGrade::Advanced, 1) => PlayerAction::Intel,
        (BaseLine::Miner, _, _) => PlayerAction::Mine,

        (BaseLine::Water, ProfessionGrade::Basic, _) => PlayerAction::CarryWater,
        (BaseLine::Water, ProfessionGrade::Advanced, 0) => PlayerAction::DrawWater,
        (BaseLine::Water, ProfessionGrade::Advanced, 1) => PlayerAction::CarryWater,
        (BaseLine::Water, _, _) => PlayerAction::Explore,

        (BaseLine::Wanderer, _, _) => PlayerAction::Explore,

        (BaseLine::Apprentice, ProfessionGrade::Advanced, 1) => PlayerAction::Repair,
        (BaseLine::Apprentice, ProfessionGrade::Advanced, 2) => PlayerAction::Build,
        (BaseLine::Apprentice, _, _) => PlayerAction::Intel,

        (BaseLine::Medical, ProfessionGrade::Advanced, 0) => PlayerAction::Intel,
        (BaseLine::Medical, ProfessionGrade::Advanced, 2) => PlayerAction::Explore,
        (BaseLine::Medical, ProfessionGrade::Legend, 0) => PlayerAction::Intel,
        (BaseLine::Medical, _, _) => PlayerAction::Gather,
    }
}

fn work_pool(line: BaseLine, grade: ProfessionGrade, branch: u8) -> Vec<PlayerAction> {
    match (line, grade, branch) {
        // ── 農民系 ──
        (BaseLine::Farmer, ProfessionGrade::Basic, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::ChopWood,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::Intel,
                PlayerAction::CarryWater,
            ]
        }
        (BaseLine::Farmer, ProfessionGrade::Advanced, 0) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Hunt,
                PlayerAction::ChopWood,
                PlayerAction::Mine,
                PlayerAction::Intel,
                PlayerAction::Repair,
            ]
        }
        (BaseLine::Farmer, ProfessionGrade::Advanced, 1) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::ChopWood,
                PlayerAction::Build,
                PlayerAction::Repair,
                PlayerAction::DrawWater,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Farmer, ProfessionGrade::Advanced, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::ChopWood,
                PlayerAction::CarryWater,
            ]
        }
        (BaseLine::Farmer, ProfessionGrade::Legend, 0) => {
            vec![
                PlayerAction::Hunt,
                PlayerAction::Gather,
                PlayerAction::ChopWood,
                PlayerAction::Mine,
                PlayerAction::Intel,
                PlayerAction::Repair,
            ]
        }
        (BaseLine::Farmer, ProfessionGrade::Legend, 1) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Hunt,
                PlayerAction::ChopWood,
                PlayerAction::Build,
                PlayerAction::Repair,
                PlayerAction::DrawWater,
            ]
        }
        (BaseLine::Farmer, ProfessionGrade::Legend, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::Hunt,
                PlayerAction::CarryWater,
            ]
        }

        // ── 樵夫系 ──
        (BaseLine::Lumberjack, ProfessionGrade::Basic, _) => {
            vec![
                PlayerAction::ChopWood,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::Build,
                PlayerAction::CarryWater,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Lumberjack, ProfessionGrade::Advanced, 0) => {
            vec![
                PlayerAction::ChopWood,
                PlayerAction::Build,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::Hunt,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Lumberjack, ProfessionGrade::Advanced, _) => {
            vec![
                PlayerAction::ChopWood,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::Hunt,
                PlayerAction::Intel,
                PlayerAction::Build,
            ]
        }
        (BaseLine::Lumberjack, ProfessionGrade::Legend, 0) => {
            vec![
                PlayerAction::ChopWood,
                PlayerAction::Build,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::Hunt,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Lumberjack, ProfessionGrade::Legend, _) => {
            vec![
                PlayerAction::ChopWood,
                PlayerAction::Hunt,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::Intel,
            ]
        }

        // ── 礦工系 ──
        (BaseLine::Miner, ProfessionGrade::Basic, _) => {
            vec![
                PlayerAction::Mine,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::Build,
                PlayerAction::CarryWater,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Miner, ProfessionGrade::Advanced, 0) => {
            vec![
                PlayerAction::Mine,
                PlayerAction::Build,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::DrawWater,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Miner, ProfessionGrade::Advanced, 1) => {
            vec![
                PlayerAction::Mine,
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::DrawWater,
                PlayerAction::Build,
            ]
        }
        (BaseLine::Miner, ProfessionGrade::Advanced, _) => {
            vec![
                PlayerAction::Mine,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::Gather,
                PlayerAction::DrawWater,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Miner, ProfessionGrade::Legend, _) => {
            vec![
                PlayerAction::Mine,
                PlayerAction::Intel,
                PlayerAction::Build,
                PlayerAction::Repair,
                PlayerAction::DrawWater,
                PlayerAction::Gather,
            ]
        }

        // ── 水系 ──
        (BaseLine::Water, ProfessionGrade::Basic, _) => {
            vec![
                PlayerAction::CarryWater,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::Intel,
                PlayerAction::Build,
                PlayerAction::ChopWood,
            ]
        }
        (BaseLine::Water, ProfessionGrade::Advanced, 0) => {
            vec![
                PlayerAction::DrawWater,
                PlayerAction::CarryWater,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::Build,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Water, ProfessionGrade::Advanced, 1) => {
            vec![
                PlayerAction::CarryWater,
                PlayerAction::DrawWater,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Water, ProfessionGrade::Advanced, _) => {
            vec![
                PlayerAction::CarryWater,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::Intel,
                PlayerAction::DrawWater,
                PlayerAction::Build,
            ]
        }
        (BaseLine::Water, ProfessionGrade::Legend, 0) => {
            vec![
                PlayerAction::DrawWater,
                PlayerAction::CarryWater,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::Build,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Water, ProfessionGrade::Legend, 1) => {
            vec![
                PlayerAction::CarryWater,
                PlayerAction::DrawWater,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Water, ProfessionGrade::Legend, _) => {
            vec![
                PlayerAction::CarryWater,
                PlayerAction::DrawWater,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::Intel,
                PlayerAction::Build,
            ]
        }

        // ── 流浪者系 ──
        (BaseLine::Wanderer, ProfessionGrade::Basic, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Intel,
                PlayerAction::Mine,
                PlayerAction::ChopWood,
                PlayerAction::CarryWater,
                PlayerAction::Hunt,
            ]
        }
        (BaseLine::Wanderer, ProfessionGrade::Advanced, 0) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Hunt,
                PlayerAction::Mine,
                PlayerAction::Intel,
                PlayerAction::ChopWood,
                PlayerAction::CarryWater,
            ]
        }
        (BaseLine::Wanderer, ProfessionGrade::Advanced, 1) => {
            vec![
                PlayerAction::Intel,
                PlayerAction::Gather,
                PlayerAction::Hunt,
                PlayerAction::ChopWood,
                PlayerAction::Mine,
                PlayerAction::CarryWater,
            ]
        }
        (BaseLine::Wanderer, ProfessionGrade::Advanced, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Hunt,
                PlayerAction::Mine,
                PlayerAction::ChopWood,
                PlayerAction::Intel,
                PlayerAction::Repair,
            ]
        }
        (BaseLine::Wanderer, ProfessionGrade::Legend, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Hunt,
                PlayerAction::Intel,
                PlayerAction::Mine,
                PlayerAction::ChopWood,
                PlayerAction::Repair,
            ]
        }

        // ── 學徒系 ──
        (BaseLine::Apprentice, ProfessionGrade::Basic, _) => {
            vec![
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::Build,
                PlayerAction::CarryWater,
                PlayerAction::Mine,
            ]
        }
        (BaseLine::Apprentice, ProfessionGrade::Advanced, 0) => {
            vec![
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::Gather,
                PlayerAction::Build,
                PlayerAction::DrawWater,
                PlayerAction::CarryWater,
            ]
        }
        (BaseLine::Apprentice, ProfessionGrade::Advanced, 1) => {
            vec![
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::Hunt,
                PlayerAction::Mine,
                PlayerAction::Gather,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Apprentice, ProfessionGrade::Advanced, _) => {
            vec![
                PlayerAction::Build,
                PlayerAction::Repair,
                PlayerAction::Mine,
                PlayerAction::DrawWater,
                PlayerAction::Gather,
                PlayerAction::Intel,
            ]
        }
        (BaseLine::Apprentice, ProfessionGrade::Legend, _) => {
            vec![
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::Mine,
                PlayerAction::DrawWater,
                PlayerAction::Gather,
            ]
        }

        // ── 醫療系 ──
        (BaseLine::Medical, ProfessionGrade::Basic, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::CarryWater,
                PlayerAction::Build,
                PlayerAction::ChopWood,
            ]
        }
        (BaseLine::Medical, ProfessionGrade::Advanced, 0) => {
            vec![
                PlayerAction::Intel,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::CarryWater,
                PlayerAction::Build,
                PlayerAction::DrawWater,
            ]
        }
        (BaseLine::Medical, ProfessionGrade::Advanced, 1) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::Build,
                PlayerAction::CarryWater,
                PlayerAction::DrawWater,
            ]
        }
        (BaseLine::Medical, ProfessionGrade::Advanced, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::CarryWater,
                PlayerAction::Mine,
                PlayerAction::Build,
            ]
        }
        (BaseLine::Medical, ProfessionGrade::Legend, 0) => {
            vec![
                PlayerAction::Intel,
                PlayerAction::Gather,
                PlayerAction::Repair,
                PlayerAction::DrawWater,
                PlayerAction::Build,
                PlayerAction::CarryWater,
            ]
        }
        (BaseLine::Medical, ProfessionGrade::Legend, _) => {
            vec![
                PlayerAction::Gather,
                PlayerAction::Intel,
                PlayerAction::Repair,
                PlayerAction::CarryWater,
                PlayerAction::Build,
                PlayerAction::DrawWater,
            ]
        }
    }
}

fn roll_branch(line: BaseLine, rng: &mut Rng, hint: PlayerAction) -> u8 {
    let n = line.branch_count(ProfessionGrade::Advanced);
    if n <= 1 {
        return 0;
    }
    let preferred = branch_for_action(line, hint);
    if preferred < n && rng.next_f64() < 0.55 {
        return preferred;
    }
    rng.int(0, (n - 1) as i64) as u8
}

fn branch_for_action(line: BaseLine, action: PlayerAction) -> u8 {
    match (line, action) {
        (BaseLine::Farmer, PlayerAction::Hunt) => 0,
        (BaseLine::Farmer, PlayerAction::Build) => 1,
        (BaseLine::Miner, PlayerAction::Intel) => 1,
        (BaseLine::Miner, PlayerAction::Build) => 0,
        (BaseLine::Water, PlayerAction::DrawWater) => 0,
        (BaseLine::Water, PlayerAction::CarryWater) => 1,
        (BaseLine::Water, PlayerAction::Explore) => 2,
        (BaseLine::Wanderer, PlayerAction::Intel) => 1,
        (BaseLine::Wanderer, PlayerAction::Hunt) => 2,
        (BaseLine::Apprentice, PlayerAction::Repair) => 1,
        (BaseLine::Apprentice, PlayerAction::Build) => 2,
        (BaseLine::Medical, PlayerAction::Intel) => 0,
        (BaseLine::Medical, PlayerAction::Explore) => 2,
        _ => 0,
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
    format!("{}階{}", tier.min(5), protagonist_title(grade))
}

/// 主角可執行的所有工作（探索／休整另計）。
pub fn protagonist_work_actions() -> Vec<PlayerAction> {
    vec![
        PlayerAction::Gather,
        PlayerAction::Hunt,
        PlayerAction::ChopWood,
        PlayerAction::Build,
        PlayerAction::Mine,
        PlayerAction::CarryWater,
        PlayerAction::DrawWater,
        PlayerAction::Intel,
        PlayerAction::Repair,
    ]
}

/// 主角每次對口工作後的升階／升等（不依職業線）。
pub fn after_protagonist_work(
    slot: &mut ProfessionSlot,
    stats: &mut Stats,
    max_stats: &mut Stats,
    cfg: &GameConfig,
    rng: &mut Rng,
    cap: u8,
) -> PostActionRoll {
    let mut out = PostActionRoll {
        tier_up_msg: None,
        grade_up_msg: None,
        discover_msg: None,
    };

    slot.tier_action_count += 1;
    let chance = cfg.profession.promote_chance;

    if slot.tier < cfg.profession.max_tier {
        if rng.next_f64() < chance {
            slot.tier += 1;
            slot.tier_action_count = 0;
            apply_protagonist_tier_growth(stats, max_stats, &cfg.profession, rng, cap);
            out.tier_up_msg = Some(format!("晉升為 {}", protagonist_display(slot.tier, slot.grade)));
        }
        return out;
    }

    if slot.grade < cfg.profession.protagonist_max_grade {
        if rng.next_f64() < chance {
            slot.grade += 1;
            slot.tier = 0;
            slot.tier_action_count = 0;
            apply_protagonist_grade_growth(slot.grade, stats, max_stats, &cfg.profession, rng, cap);
            out.grade_up_msg = Some(format!("升格為 {}", protagonist_title(slot.grade)));
        }
    }

    out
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
    cap: u8,
) -> PostActionRoll {
    let mut out = PostActionRoll {
        tier_up_msg: None,
        grade_up_msg: None,
        discover_msg: None,
    };

    if slot.line.is_none() {
        if action == PlayerAction::Explore
            && rng.next_f64() < cfg.profession.job_discovery_chance
        {
            let line = *rng.choice(&BaseLine::BASIC_POOL);
            slot.line = Some(line);
            slot.grade = 0;
            slot.branch = 0;
            slot.tier = 0;
            slot.tier_action_count = 0;
            out.discover_msg = Some(format!("悟得職業：{}", line.label()));
        }
        return out;
    }

    if slot.counterpart_action() != Some(action) {
        return out;
    }

    slot.tier_action_count += 1;
    let chance = cfg.profession.promote_chance;

    if slot.tier < cfg.profession.max_tier {
        if rng.next_f64() < chance {
            slot.tier += 1;
            slot.tier_action_count = 0;
            let line = slot.line.unwrap();
            apply_tier_growth(
                line,
                slot.tier,
                stats,
                max_stats,
                &cfg.profession,
                rng,
                cap,
            );
            out.tier_up_msg = Some(format!("晉升為 {}", slot.display()));
        }
        return out;
    }

    if slot.grade < ProfessionGrade::Legend.as_u8() {
        if rng.next_f64() < chance {
            let line = slot.line.unwrap();
            let old_grade = slot.grade;
            slot.grade += 1;
            slot.tier = 0;
            slot.tier_action_count = 0;
            if old_grade == 0 {
                slot.branch = roll_branch(line, rng, action);
            }
            apply_grade_growth(line, slot.grade, stats, max_stats, &cfg.profession, rng, cap);
            let title = job_title(line, slot.grade_enum(), slot.branch);
            out.grade_up_msg = Some(format!("職業升等：{}", title));
        }
    }

    out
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

pub fn roll_recruit_job(rng: &mut Rng, cfg: &ProfessionConfig, explorer_luk: u8) -> ProfessionSlot {
    let lm = Rng::luck_multiplier(explorer_luk);
    let tier_boost = |tier: u8| lm.powf(1.0 + tier as f64 * 0.15);

    let raw = [
        (cfg.spawn_none / lm.max(0.01), None, 0u8),
        (
            cfg.spawn_tier0 * tier_boost(0),
            Some(*rng.choice(&BaseLine::BASIC_POOL)),
            0,
        ),
        (
            cfg.spawn_tier1 * tier_boost(1),
            Some(*rng.choice(&BaseLine::BASIC_POOL)),
            1,
        ),
        (
            cfg.spawn_tier2 * tier_boost(2),
            Some(*rng.choice(&BaseLine::BASIC_POOL)),
            2,
        ),
        (
            cfg.spawn_tier3 * tier_boost(3),
            Some(*rng.choice(&BaseLine::BASIC_POOL)),
            3,
        ),
        (
            cfg.spawn_tier4 * tier_boost(4),
            Some(*rng.choice(&BaseLine::BASIC_POOL)),
            4,
        ),
    ];

    let sum: f64 = raw.iter().map(|(p, _, _)| p).sum();
    let r = rng.next_f64() * sum;
    let mut acc = 0.0;
    for (p, line, tier) in raw {
        acc += p;
        if r < acc {
            return ProfessionSlot {
                line,
                grade: 0,
                branch: 0,
                tier,
                tier_action_count: 0,
            };
        }
    }
    ProfessionSlot::none()
}

impl BaseLine {
    pub fn can_do_action(job: Option<BaseLine>, action: PlayerAction, slot: Option<&ProfessionSlot>) -> bool {
        if let Some(s) = slot {
            return s.can_do_action(action);
        }
        if matches!(action, PlayerAction::Rest | PlayerAction::Explore) {
            return true;
        }
        match job {
            None => matches!(action, PlayerAction::Gather | PlayerAction::CarryWater),
            Some(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Stats;

    #[test]
    fn skill_count_by_tier() {
        assert_eq!(skill_count_for_tier(0), 3);
        assert_eq!(skill_count_for_tier(1), 4);
        assert_eq!(skill_count_for_tier(3), 5);
        assert_eq!(skill_count_for_tier(5), 6);
    }

    #[test]
    fn none_job_gather_carry_water_plus_global() {
        let slot = ProfessionSlot::none();
        assert!(slot.can_do_action(PlayerAction::Gather));
        assert!(slot.can_do_action(PlayerAction::CarryWater));
        assert!(slot.can_do_action(PlayerAction::Explore));
        assert!(slot.can_do_action(PlayerAction::Rest));
        assert!(!slot.can_do_action(PlayerAction::ChopWood));
    }

    #[test]
    fn farmer_tier0_has_three_skills() {
        let slot = ProfessionSlot::with_line(BaseLine::Farmer, 0);
        assert_eq!(slot.work_actions().len(), 3);
        assert!(slot.can_do_action(PlayerAction::Gather));
        assert!(!slot.can_do_action(PlayerAction::Hunt));
    }

    #[test]
    fn water_line_focuses_on_water() {
        let slot = ProfessionSlot::with_line(BaseLine::Water, 0);
        let acts = slot.work_actions();
        assert!(acts.contains(&PlayerAction::CarryWater));
        assert!(!acts.contains(&PlayerAction::DrawWater));
        let mut adv = slot;
        adv.grade = 1;
        adv.branch = 0;
        assert!(adv.work_actions().contains(&PlayerAction::DrawWater));
    }

    #[test]
    fn medical_legend_healer() {
        let mut slot = ProfessionSlot::with_line(BaseLine::Medical, 5);
        slot.grade = 2;
        slot.branch = 0;
        assert!(slot.is_medical_healer());
    }

    #[test]
    fn explore_discovers_basic_line() {
        let cfg = GameConfig::default();
        let mut slot = ProfessionSlot::none();
        let mut stats = Stats::default();
        let mut max_stats = Stats::default();
        let mut rng = Rng::new(99);
        let mut found = 0;
        for _ in 0..10_000 {
            slot.line = None;
            slot.tier = 0;
            slot.tier_action_count = 0;
            let roll = after_counterpart_work(
                &mut slot,
                &mut stats,
                &mut max_stats,
                PlayerAction::Explore,
                &cfg,
                &mut rng,
                cfg.character.stat_cap,
            );
            if roll.discover_msg.is_some() {
                found += 1;
                assert_eq!(slot.grade, 0);
                assert!(slot.line.is_some());
            }
        }
        assert!(found > 0);
        assert!(found < 500);
    }
}
