//! 核心列舉與資料模型（對應 docs/02_system_spec.md、docs/05_stats_economy.md）。

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::config::{CharacterConfig, GameConfig};
use crate::weather::Weather;
use crate::memory::MemoryLog;
use crate::rng::Rng;
use crate::stats::Stats;
use uuid::Uuid;

pub use crate::profession::{BaseLine, JobKind, ProfessionGrade, ProfessionSlot};

/// 舊存檔主角 id；新局改用 UUID v7，以 `is_protagonist` 辨識。
pub const PROTAGONIST_ID: &str = "player";

/// 新 agent 的唯一 id（UUID v7，時間序可排序）。
pub fn new_agent_id() -> String {
    Uuid::now_v7().to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub fn random(rng: &mut Rng) -> Self {
        if rng.next_f64() < 0.5 {
            Gender::Male
        } else {
            Gender::Female
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Gender::Male => "男",
            Gender::Female => "女",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisasterType {
    HeavyRain,
    AcidRain,
    Tornado,
    Earthquake,
    ToxicFog,
    Landslide,
    Wildfire,
    Volcano,
}

impl DisasterType {
    pub fn label(&self) -> &'static str {
        match self {
            DisasterType::HeavyRain => "強暴雨",
            DisasterType::AcidRain => "酸雨",
            DisasterType::Tornado => "龍捲風",
            DisasterType::Earthquake => "地震",
            DisasterType::ToxicFog => "毒霧",
            DisasterType::Landslide => "山崩",
            DisasterType::Wildfire => "森林大火",
            DisasterType::Volcano => "終焉火山",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MentalState {
    Stable,
    Strained,
    Shaken,
    Paranoid,
    #[serde(alias = "dementia")]
    Broken,
}

impl MentalState {
    pub fn label(&self) -> &'static str {
        match self {
            MentalState::Stable => "安定",
            MentalState::Strained => "緊繃",
            MentalState::Shaken => "動搖",
            MentalState::Paranoid => "偏執",
            MentalState::Broken => "崩潰",
        }
    }

    pub fn from_mental(mental: f64, cfg: &CharacterConfig) -> Self {
        if mental >= cfg.mental_stable_min {
            MentalState::Stable
        } else if mental >= cfg.mental_strained_min {
            MentalState::Strained
        } else if mental >= cfg.mental_shaken_min {
            MentalState::Shaken
        } else if mental >= cfg.mental_paranoid_min {
            MentalState::Paranoid
        } else {
            MentalState::Broken
        }
    }

    /// 比「安定」低幾級（每級每日 SP 恢復 −2）。
    pub fn sp_regen_penalty_steps(&self) -> u8 {
        match self {
            MentalState::Stable => 0,
            MentalState::Strained => 1,
            MentalState::Shaken => 2,
            MentalState::Paranoid => 3,
            MentalState::Broken => 4,
        }
    }
}

/// 玩家指派夥伴執行的當日行動。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerAction {
    Gather,
    ChopWood,
    Build,
    Explore,
    Mine,
    DrawWater,
    Herbalism,
}

impl PlayerAction {
    pub fn label(&self) -> &'static str {
        self.label_for_grade(ProfessionGrade::Basic)
    }

    /// 依職業品級顯示工作名稱（等級 1／2／3）。
    pub fn label_for_grade(&self, grade: ProfessionGrade) -> &'static str {
        match (self, grade) {
            (PlayerAction::Gather, ProfessionGrade::Basic) => "採集",
            (PlayerAction::Gather, ProfessionGrade::Advanced) => "狩獵",
            (PlayerAction::Gather, ProfessionGrade::Legend) => "牧場",
            (PlayerAction::ChopWood, ProfessionGrade::Basic) => "伐木",
            (PlayerAction::ChopWood, ProfessionGrade::Advanced) => "鋸木",
            (PlayerAction::ChopWood, ProfessionGrade::Legend) => "木場",
            (PlayerAction::Herbalism, ProfessionGrade::Basic) => "採藥",
            (PlayerAction::Herbalism, ProfessionGrade::Advanced) => "藥圃",
            (PlayerAction::Herbalism, ProfessionGrade::Legend) => "藥園",
            (PlayerAction::Mine, ProfessionGrade::Basic) => "挖礦",
            (PlayerAction::Mine, ProfessionGrade::Advanced) => "礦車",
            (PlayerAction::Mine, ProfessionGrade::Legend) => "礦場",
            (PlayerAction::DrawWater, ProfessionGrade::Basic) => "引水",
            (PlayerAction::DrawWater, ProfessionGrade::Advanced) => "引渠",
            (PlayerAction::DrawWater, ProfessionGrade::Legend) => "引源",
            (PlayerAction::Build, _) => "修繕勞動",
            (PlayerAction::Explore, ProfessionGrade::Basic) => "探索",
            (PlayerAction::Explore, ProfessionGrade::Advanced) => "深入探索",
            (PlayerAction::Explore, ProfessionGrade::Legend) => "秘境踏查",
        }
    }

    pub fn costs_sp(&self) -> bool {
        true
    }

    pub fn api_key(self) -> &'static str {
        match self {
            PlayerAction::Gather => "gather",
            PlayerAction::ChopWood => "chop_wood",
            PlayerAction::Build => "build",
            PlayerAction::Explore => "explore",
            PlayerAction::Mine => "mine",
            PlayerAction::DrawWater => "draw_water",
            PlayerAction::Herbalism => "herbalism",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub gender: Gender,
    pub job: ProfessionSlot,
    pub stats: Stats,
    pub max_stats: Stats,
    pub loop_count: i64,
    pub max_hp: f64,
    pub hp: f64,
    pub sp: u8,
    pub sp_max: u8,
    pub mental: f64,
    #[serde(alias = "mental_stability")]
    pub stress: f64,
    pub mental_state: MentalState,
    pub days_starving: i64,
    pub days_thirsty: i64,
    pub alive: bool,
    pub persona_seed: String,
    pub soul_digest: String,
    #[serde(default)]
    pub worked_today: bool,
    #[serde(default)]
    pub rested_today: bool,
    #[serde(default)]
    pub heals_used_today: u8,
    /// 玩家操控的主角：開局無職業，顯示為「主角」。
    #[serde(default)]
    pub is_protagonist: bool,
    #[serde(default)]
    pub memory: MemoryLog,
}

impl Agent {
    pub fn random(
        id: impl Into<String>,
        name: impl Into<String>,
        gender: Gender,
        config: &GameConfig,
        rng: &mut Rng,
    ) -> Self {
        let cc = &config.character;
        let max_hp = rng.float(cc.hp_min, cc.hp_max);
        let sp_max = rng.int(cc.sp_min as i64, cc.sp_max as i64) as u8;
        let mut stats = Stats::roll(cc, rng);
        apply_gender_bonus(&mut stats, gender, 0, cc);
        let job = ProfessionSlot::none();
        Self {
            id: id.into(),
            name: name.into(),
            gender,
            job,
            stats,
            max_stats: stats,
            loop_count: 0,
            max_hp,
            hp: max_hp,
            sp: sp_max,
            sp_max,
            mental: 100.0,
            stress: 0.0,
            mental_state: MentalState::Stable,
            days_starving: 0,
            days_thirsty: 0,
            alive: true,
            persona_seed: "沉默而堅韌的倖存者。".to_string(),
            soul_digest: "（你對之前的輪迴幾乎沒有印象，只有一種說不出的疲憊。）".to_string(),
            worked_today: false,
            rested_today: false,
            heals_used_today: 0,
            is_protagonist: false,
            memory: MemoryLog::new(),
        }
    }

    /// 開局主角：名稱「我」、五軸全滿配、可執行所有工作。
    pub fn protagonist(config: &GameConfig) -> Self {
        let cc = &config.character;
        let s = cc.protagonist_stat;
        let stats = Stats {
            str: s,
            agi: s,
            wis: s,
            sta: s,
            luk: s,
        };
        let max_hp = Self::rng_float(cc.hp_min, cc.hp_max, 42);
        let mut rng = crate::rng::Rng::new(43);
        let sp_max = rng.int(cc.sp_min as i64, cc.sp_max as i64) as u8;
        Self {
            id: new_agent_id(),
            name: "我".to_string(),
            gender: Gender::Male,
            job: ProfessionSlot::none(),
            stats,
            max_stats: stats,
            loop_count: 0,
            max_hp,
            hp: max_hp,
            sp: sp_max,
            sp_max,
            mental: 100.0,
            stress: 0.0,
            mental_state: MentalState::Stable,
            days_starving: 0,
            days_thirsty: 0,
            alive: true,
            persona_seed: "你是這座會重置的無人島上，唯一記得「上一局」的人。".to_string(),
            soul_digest: "（每一輪輪迴都從這裡開始，只有你知道島在磨損一切。）".to_string(),
            worked_today: false,
            rested_today: false,
            heals_used_today: 0,
            is_protagonist: true,
            memory: MemoryLog::new(),
        }
    }

    fn rng_float(min: f64, max: f64, seed: u32) -> f64 {
        let mut rng = Rng::new(seed);
        rng.float(min, max)
    }

    pub fn with_job(
        id: impl Into<String>,
        name: impl Into<String>,
        gender: Gender,
        kind: JobKind,
        tier: u8,
        config: &GameConfig,
        rng: &mut Rng,
    ) -> Self {
        let mut a = Self::random(id, name, gender, config, rng);
        a.job = ProfessionSlot::with_job(kind, tier);
        a.clamp_stats_to_cap(config);
        let label = kind.label();
        a.persona_seed = format!("一名{}，沉默而堅韌。", label);
        a
    }

    pub fn with_persona(mut self, persona: impl Into<String>) -> Self {
        self.persona_seed = persona.into();
        self
    }

    pub fn efficiency(&self, config: &GameConfig) -> f64 {
        match self.mental_state {
            MentalState::Stable => config.character.efficiency_stable,
            MentalState::Strained => config.character.efficiency_strained,
            MentalState::Shaken => config.character.efficiency_shaken,
            MentalState::Paranoid => config.character.efficiency_paranoid,
            MentalState::Broken => 0.0,
        }
    }

    pub fn can_work(&self) -> bool {
        self.alive
            && self.hp > 0.0
            && !matches!(
                self.mental_state,
                MentalState::Broken | MentalState::Paranoid
            )
    }

    /// 依職業階取得五維能力上限。
    pub fn stat_cap(&self, config: &GameConfig) -> u8 {
        config.character.stat_cap_for_tier(self.job.tier)
    }

    /// 將現值與上限壓至當前階級 cap。
    pub fn clamp_stats_to_cap(&mut self, config: &GameConfig) {
        let cap = self.stat_cap(config);
        crate::stats::clamp_stats_pair(&mut self.stats, &mut self.max_stats, cap);
    }

    /// 扣除 HP；若 ≤0 則陣亡。回傳是否於此次死亡。
    pub fn apply_hp_loss(&mut self, amount: f64) -> bool {
        if !self.alive || amount <= 0.0 {
            return false;
        }
        self.hp -= amount;
        if self.hp <= 0.0 {
            self.hp = 0.0;
            self.alive = false;
            return true;
        }
        false
    }

    /// 升階獎勵：HP 上限與當前 +10，SP 上限與當前 +3。
    pub fn apply_tier_promotion_boost(&mut self) {
        self.max_hp += 10.0;
        self.hp = (self.hp + 10.0).min(self.max_hp);
        self.sp_max = self.sp_max.saturating_add(3);
        self.sp = self.sp.saturating_add(3).min(self.sp_max);
    }

    /// 職業升等獎勵：HP 上限與當前 +20，SP 上限與當前 +5。
    pub fn apply_grade_promotion_boost(&mut self) {
        self.max_hp += 20.0;
        self.hp = (self.hp + 20.0).min(self.max_hp);
        self.sp_max = self.sp_max.saturating_add(5);
        self.sp = self.sp.saturating_add(5).min(self.sp_max);
    }

    pub fn daily_sp_recovery(&self, config: &GameConfig) -> u8 {
        let loss = self
            .mental_state
            .sp_regen_penalty_steps()
            .saturating_mul(config.character.sp_mental_regen_penalty);
        self.sp_max.saturating_sub(loss)
    }

    pub fn regen_sp(&mut self, config: &GameConfig, _rng: &mut crate::rng::Rng) {
        self.sp = self.daily_sp_recovery(config);
        self.worked_today = false;
        self.rested_today = false;
        self.heals_used_today = 0;
    }

    pub fn sync_mental_state(&mut self, config: &GameConfig) {
        let prev = self.mental_state;
        self.mental_state = MentalState::from_mental(self.mental, &config.character);
        if prev != MentalState::Paranoid && self.mental_state == MentalState::Paranoid {
            self.apply_paranoid_rest(config);
        }
    }

    /// 偏執發作：強制休息一回合，精神 +20。
    pub fn apply_paranoid_rest(&mut self, config: &GameConfig) {
        self.mental = (self.mental + 20.0).min(100.0);
        self.mental_state = MentalState::from_mental(self.mental, &config.character);
        self.rested_today = true;
        self.worked_today = false;
        let _ = config;
    }

    /// 休整效果（不含 rested_today 標記）。
    pub fn apply_rest(&mut self, config: &GameConfig) {
        let cc = &config.character;
        let sta_f = self.stats.sta as f64 / self.stat_cap(config) as f64;
        let hp = cc.rest_hp_min + (cc.rest_hp_max - cc.rest_hp_min) * sta_f;
        let mental_gain = cc.rest_mental_min + (cc.rest_mental_max - cc.rest_mental_min) * sta_f;
        self.hp = (self.hp + hp).min(self.max_hp);
        self.mental = (self.mental + mental_gain).min(100.0);
        self.stress = (self.stress - cc.rest_stress_relief).max(0.0);
        self.sync_mental_state(config);
    }

    /// 精神崩潰後強制休整一日。
    pub fn force_rest(&mut self, config: &GameConfig) {
        self.apply_rest(config);
        self.rested_today = true;
        self.worked_today = false;
    }

    pub fn can_predict(&self, disaster: DisasterType) -> bool {
        if !self.alive {
            return false;
        }
        if matches!(
            self.mental_state,
            MentalState::Broken | MentalState::Paranoid | MentalState::Shaken
        ) {
            return false;
        }
        self.job.expertise().contains(&disaster)
    }

    pub fn prediction_reliability(&self) -> f64 {
        if !self.can_predict(DisasterType::HeavyRain) && !self.can_predict(DisasterType::Earthquake)
        {
            // 粗略：若完全無專長仍可能用 mental 算，但 consult 會先擋。
        }
        if matches!(self.mental_state, MentalState::Broken) {
            return 0.0;
        }
        let base = self.mental / 100.0;
        let loop_penalty = (1.0 - 0.08 * self.loop_count as f64).max(0.0);
        ((base * loop_penalty).max(0.0) * 1000.0).round() / 1000.0
    }

    pub fn is_doctor(&self) -> bool {
        self.job.is_doctor()
    }

    pub fn is_clergy(&self) -> bool {
        self.job.is_clergy()
    }

    /// 是否可執行該工作（偏執／崩潰不可；其餘依職業單一對口工作＋探索）。
    pub fn can_do_action(&self, action: PlayerAction) -> bool {
        if matches!(
            self.mental_state,
            MentalState::Broken | MentalState::Paranoid
        ) {
            return false;
        }
        if action == PlayerAction::Explore {
            return true;
        }
        if self.is_protagonist {
            return self.protagonist_can_do_action(action);
        }
        self.job.can_do_action(action)
    }

    fn protagonist_can_do_action(&self, action: PlayerAction) -> bool {
        if action == PlayerAction::Explore {
            return true;
        }
        crate::profession::protagonist_work_actions().contains(&action)
    }

    pub fn action_label(&self, action: PlayerAction) -> &'static str {
        if self.is_protagonist {
            action.label_for_grade(crate::profession::ProfessionGrade::from_u8(self.job.grade))
        } else {
            action.label_for_grade(self.job.grade_enum())
        }
    }

    pub fn job_label(&self) -> String {
        if self.is_protagonist {
            crate::profession::protagonist_display(self.job.tier, self.job.grade)
        } else {
            self.job.display()
        }
    }

    pub fn work_actions_for_client(&self) -> Vec<PlayerAction> {
        if self.is_protagonist {
            crate::profession::protagonist_work_actions()
        } else {
            self.job.work_actions()
        }
    }

    pub fn is_medical_healer(&self) -> bool {
        self.is_doctor()
    }
}

/// 前端快照：附帶可執行工作與分級按鈕文案。
pub fn agent_client_value(
    agent: &Agent,
    state: &GameState,
    config: &GameConfig,
) -> serde_json::Value {
    let mut v = serde_json::to_value(agent).expect("agent json");
    let Some(obj) = v.as_object_mut() else {
        return v;
    };
    let work = agent.work_actions_for_client();
    obj.insert(
        "work_actions".into(),
        serde_json::to_value(&work).expect("work_actions"),
    );
    let mut labels = serde_json::Map::new();
    for action in work {
        labels.insert(
            action.api_key().into(),
            serde_json::Value::String(agent.action_label(action).to_string()),
        );
    }
    labels.insert(
        PlayerAction::Explore.api_key().into(),
        serde_json::Value::String(agent.action_label(PlayerAction::Explore).to_string()),
    );
    obj.insert("action_labels".into(), serde_json::Value::Object(labels));
    obj.insert(
        "job_display".into(),
        serde_json::Value::String(agent.job_label()),
    );
    if let Some(cp) = agent.job.counterpart_action() {
        obj.insert(
            "counterpart_action".into(),
            serde_json::Value::String(cp.api_key().into()),
        );
    }
    if let Some(preview) = crate::resources::work_output_preview(state, config, agent) {
        obj.insert(
            "work_output_preview".into(),
            serde_json::to_value(preview).expect("work_output_preview"),
        );
    }
    v
}

fn apply_gender_bonus(stats: &mut Stats, gender: Gender, tier: u8, cc: &CharacterConfig) {
    let bonus = cc.gender_stat_bonus;
    if bonus == 0 {
        return;
    }
    let cap = cc.stat_cap_for_tier(tier);
    match gender {
        Gender::Male => stats.str = stats.str.saturating_add(bonus).min(cap),
        Gender::Female => stats.agi = stats.agi.saturating_add(bonus).min(cap),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DisasterPlan {
    pub cycle: i64,
    pub disaster_day: i64,
    pub disaster_type: DisasterType,
    pub omen_lead: i64,
    pub triggered: bool,
}

impl DisasterPlan {
    pub fn in_omen_window(&self, day: i64) -> bool {
        day >= self.disaster_day - self.omen_lead && day < self.disaster_day
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fortification {
    pub current: f64,
    pub max: f64,
    /// 已升級次數（0 = 僅初始上限）
    #[serde(default)]
    pub level: u32,
}

impl Fortification {
    /// 增加工事值（不超過上限；不自動擴充 max）。
    pub fn repair(&mut self, gain: f64) {
        self.current = (self.current + gain).min(self.max);
    }

    /// @deprecated 舊修繕仍可能擴充上限；新邏輯請用 `repair`。
    pub fn add(&mut self, gain: f64) {
        self.current += gain;
        if self.current > self.max {
            self.max = self.current;
        }
    }

    pub fn floor_values(&mut self) {
        self.current = self.current.floor();
        self.max = self.max.floor();
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resources {
    pub food: f64,
    pub water: f64,
    pub wood: f64,
    pub stone: f64,
    pub fortification: Fortification,
}

impl Resources {
    pub fn from_config(cfg: &GameConfig) -> Self {
        let e = &cfg.economy;
        Self {
            food: e.start_food,
            water: e.start_water,
            wood: e.start_wood,
            stone: e.start_stone,
            fortification: Fortification {
                current: 0.0,
                max: e.fort_start_max,
                level: 0,
            },
        }
    }

    /// 存量向下取整，且不低於 0。
    pub fn floor_stock(&mut self) {
        self.food = self.food.floor().max(0.0);
        self.water = self.water.floor().max(0.0);
        self.wood = self.wood.floor().max(0.0);
        self.stone = self.stone.floor().max(0.0);
        self.fortification.floor_values();
    }
}

impl Default for Resources {
    fn default() -> Self {
        Self::from_config(&GameConfig::default())
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Inventory {
    pub herbs: f64,
    pub hp_potions: u32,
    pub sp_potions: u32,
    pub enhancement_potions: u32,
    pub stability_potions: u32,
    pub revival_items: u32,
}

impl Inventory {
    pub fn floor_stock(&mut self) {
        self.herbs = self.herbs.floor().max(0.0);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Facilities {
    pub farms: u32,
    pub reservoirs: u32,
    pub sawmills: u32,
    pub greenhouses: u32,
    /// 糧食產出強化等級（每級 +5%，最終乘法）。
    #[serde(default)]
    pub food_boosts: u32,
    #[serde(default)]
    pub water_boosts: u32,
    #[serde(default)]
    pub wood_boosts: u32,
    #[serde(default)]
    pub stone_boosts: u32,
    #[serde(default)]
    pub herb_boosts: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CampUpgrades {
    #[serde(default)]
    pub meditation_orbs: u32,
    #[serde(default)]
    pub recovery_orbs: u32,
    #[serde(default)]
    pub stability_orbs: u32,
    #[serde(default)]
    pub str_crystals: u32,
    #[serde(default)]
    pub agi_crystals: u32,
    #[serde(default)]
    pub wis_crystals: u32,
    #[serde(default)]
    pub sta_crystals: u32,
    #[serde(default)]
    pub luk_crystals: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MineShaft {
    pub id: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PassiveRates {
    pub food: f64,
    pub water: f64,
    pub wood: f64,
    pub stone: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResourcePassiveLine {
    pub facility: f64,
    pub direct: f64,
    pub bonus_pct: f64,
    #[serde(default)]
    pub boost_pct: f64,
    pub total: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profession: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PassiveBreakdown {
    pub food: ResourcePassiveLine,
    pub water: ResourcePassiveLine,
    pub wood: ResourcePassiveLine,
    pub stone: ResourcePassiveLine,
    pub herbs: ResourcePassiveLine,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ExplorationState {
    pub rivers_unlocked: u32,
    pub mines_unlocked: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameState {
    pub current_day: i64,
    pub loop_index: i64,
    pub agents: Vec<Agent>,
    pub schedule: Vec<DisasterPlan>,
    pub resources: Resources,
    pub inventory: Inventory,
    pub facilities: Facilities,
    pub mine_shafts: Vec<MineShaft>,
    pub exploration: ExplorationState,
    #[serde(default)]
    pub camp_upgrades: CampUpgrades,
    #[serde(default)]
    pub passive_rates: PassiveRates,
    #[serde(default)]
    pub weather: Weather,
    /// 本局已用過的姓名（含陣亡／放逐），避免重複與性別錯配。
    #[serde(default)]
    pub used_names: HashSet<String>,
    /// 主角陣亡後遊戲結束（不自動輪迴復活；僅復活道具可解除）。
    #[serde(default)]
    pub game_over: bool,
}

impl GameState {
    pub fn new(agents: Vec<Agent>, config: &GameConfig) -> Self {
        let used_names: HashSet<String> = agents.iter().map(|a| a.name.clone()).collect();
        let mut state = Self {
            current_day: 1,
            loop_index: 0,
            agents,
            schedule: Vec::new(),
            resources: Resources::from_config(config),
            inventory: Inventory::default(),
            facilities: Facilities::default(),
            mine_shafts: Vec::new(),
            exploration: ExplorationState::default(),
            camp_upgrades: CampUpgrades::default(),
            passive_rates: PassiveRates::default(),
            weather: Weather::random(&mut Rng::new(7)),
            used_names,
            game_over: false,
        };
        state.recompute_passive_rates(config);
        state.floor_economy();
        state
    }

    pub fn register_name(&mut self, name: String) {
        self.used_names.insert(name);
    }

    /// 是否為指揮者（主角）；含舊存檔 `player` id。
    pub fn is_commander_id(&self, id: &str) -> bool {
        id == PROTAGONIST_ID
            || self
                .agents
                .iter()
                .any(|a| a.is_protagonist && a.id == id)
    }

    /// 資源／藥草存量向下取整。
    pub fn floor_economy(&mut self) {
        self.resources.floor_stock();
        self.inventory.floor_stock();
    }

    pub fn living_indices(&self) -> Vec<usize> {
        self.agents
            .iter()
            .enumerate()
            .filter(|(_, a)| a.alive)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn living_count(&self) -> usize {
        self.agents.iter().filter(|a| a.alive).count()
    }

    /// 倖存者（夥伴）人數，不含主角。
    pub fn companion_count(&self) -> usize {
        self.agents.iter().filter(|a| !a.is_protagonist).count()
    }

    pub fn can_recruit_companion(&self, max: u8) -> bool {
        self.companion_count() < max as usize
    }

    /// 該職業線存活人數（含主角）。
    pub fn alive_count_on_line(&self, line: BaseLine) -> usize {
        self.agents
            .iter()
            .filter(|a| a.alive && a.job.line == Some(line))
            .count()
    }

    pub fn profession_line_has_room(&self, line: BaseLine, max: u8) -> bool {
        self.alive_count_on_line(line) < max as usize
    }

    pub fn disaster_index_for_day(&self, day: i64) -> Option<usize> {
        self.schedule.iter().position(|p| p.disaster_day == day)
    }

    pub fn alive_doctors(&self) -> u32 {
        self.agents
            .iter()
            .filter(|a| a.alive && a.is_doctor())
            .count() as u32
    }

    pub fn max_tier_among_line(&self, line: BaseLine) -> Option<u8> {
        self.agents
            .iter()
            .filter(|a| a.alive && a.job.line == Some(line))
            .map(|a| a.job.tier.saturating_add(a.job.grade.saturating_mul(2)))
            .max()
    }

    /// 該職業線存活夥伴的最高階（僅 tier，用於設施被動加成）。
    pub fn max_job_tier_among_line(&self, line: BaseLine) -> Option<u8> {
        self.agents
            .iter()
            .filter(|a| a.alive && a.job.line == Some(line))
            .map(|a| a.job.tier)
            .max()
    }

    /// 對口職業全員產量加成總和（1 + Σ 各員 tier/grade 加成）。
    pub fn profession_line_bonus_sum(&self, config: &GameConfig, line: BaseLine) -> f64 {
        let mut sum = 0.0;
        for a in self.agents.iter().filter(|a| a.alive && a.job.line == Some(line)) {
            let tier = a.job.tier as f64;
            let grade = a.job.grade as f64;
            sum += config.profession.tier_output_bonus_per_level * (tier + 1.0 + grade * 2.0);
        }
        1.0 + sum
    }

    /// 資源強化設施乘數（每級 +facility_bonus_pct_per_tier%）。
    pub fn resource_boost_multiplier(&self, config: &GameConfig, boost_level: u32) -> f64 {
        1.0 + boost_level as f64 * config.profession.facility_bonus_pct_per_tier / 100.0
    }

    pub fn resource_output_multiplier(
        &self,
        config: &GameConfig,
        line: BaseLine,
        boost_level: u32,
    ) -> f64 {
        self.profession_line_bonus_sum(config, line)
            * self.resource_boost_multiplier(config, boost_level)
    }

    pub fn profession_bonus_label(&self, line: BaseLine) -> Option<String> {
        let mut best: Option<(u8, &ProfessionSlot)> = None;
        for a in self.agents.iter().filter(|a| a.alive) {
            if a.job.line != Some(line) {
                continue;
            }
            let tier = a.job.tier;
            if best.map(|(t, _)| tier > t).unwrap_or(true) {
                best = Some((tier, &a.job));
            }
        }
        best.map(|(_, slot)| slot.display())
    }

    fn resource_passive_line(
        &self,
        config: &GameConfig,
        facility: f64,
        direct: f64,
        line: BaseLine,
        boost_level: u32,
    ) -> ResourcePassiveLine {
        let base = facility + direct;
        let prof_mul = self.profession_line_bonus_sum(config, line);
        let boost_mul = self.resource_boost_multiplier(config, boost_level);
        ResourcePassiveLine {
            facility,
            direct,
            bonus_pct: ((prof_mul - 1.0) * 100.0).round(),
            boost_pct: ((boost_mul - 1.0) * 100.0).round(),
            total: base * prof_mul * boost_mul,
            profession: self.profession_bonus_label(line),
        }
    }

    pub fn passive_breakdown(&self, config: &GameConfig) -> PassiveBreakdown {
        let e = &config.economy;
        let f = &self.facilities;
        PassiveBreakdown {
            food: self.resource_passive_line(
                config,
                f.farms as f64 * e.passive_food_per_farm,
                0.0,
                BaseLine::Farmer,
                f.food_boosts,
            ),
            water: self.resource_passive_line(
                config,
                f.reservoirs as f64 * e.passive_water_per_reservoir,
                self.exploration.rivers_unlocked as f64 * e.passive_water_per_river,
                BaseLine::Water,
                f.water_boosts,
            ),
            wood: self.resource_passive_line(
                config,
                f.sawmills as f64 * e.passive_wood_per_sawmill,
                0.0,
                BaseLine::Lumberjack,
                f.wood_boosts,
            ),
            stone: self.resource_passive_line(
                config,
                self.mine_shafts.len() as f64 * e.passive_stone_per_mine_shaft,
                0.0,
                BaseLine::Miner,
                f.stone_boosts,
            ),
            herbs: self.resource_passive_line(
                config,
                f.greenhouses as f64 * e.passive_herbs_per_greenhouse,
                0.0,
                BaseLine::Medical,
                f.herb_boosts,
            ),
        }
    }

    pub fn medical_skill_max(&self) -> u32 {
        self.alive_doctors()
    }

    pub fn medical_skill_effective(&self) -> u32 {
        self.alive_doctors()
    }

    pub fn recompute_passive_rates(&mut self, config: &GameConfig) {
        let breakdown = self.passive_breakdown(config);
        self.passive_rates = PassiveRates {
            food: breakdown.food.total,
            water: breakdown.water.total,
            wood: breakdown.wood.total,
            stone: breakdown.stone.total,
        };
    }

    /// 每日淨變化（被動產出 − 消耗），供 UI 顯示。
    pub fn daily_resource_delta(&self, config: &GameConfig) -> PassiveRates {
        let pop = self.living_count() as f64;
        let e = &config.economy;
        let w = &config.weather;
        let pr = &self.passive_rates;
        let farm_water = self.facilities.farms as f64 * e.farm_water_per_day;
        PassiveRates {
            food: pr.food - pop * e.food_per_capita * self.weather.food_consumption_mult(w),
            water: pr.water
                - pop * e.water_per_capita * self.weather.water_consumption_mult(w)
                - farm_water,
            wood: pr.wood - e.wood_decay_per_day,
            stone: pr.stone,
        }
    }

    pub fn passive_herb_rate(&self, config: &GameConfig) -> f64 {
        self.passive_breakdown(config).herbs.total
    }

    pub fn daily_herb_delta(&self, config: &GameConfig) -> f64 {
        self.passive_herb_rate(config)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DayReport {
    pub day: i64,
    pub omens: Vec<String>,
    pub disaster: Option<String>,
    pub casualties: Vec<String>,
    /// 天災中倖存但受傷者。
    #[serde(default)]
    pub injuries: Vec<String>,
    pub breakdowns: Vec<String>,
    pub volcano: bool,
    pub loop_ended: bool,
    /// 主角陣亡，本局結束（非火山輪迴）。
    #[serde(default)]
    pub game_over: bool,
    #[serde(default)]
    pub events: Vec<String>,
    /// 天災播報（逐行顯示於聊天區）。
    #[serde(default)]
    pub disaster_effects: Vec<String>,
}
