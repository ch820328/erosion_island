//! 全域可調參數（對應 docs/02_system_spec.md、docs/05_stats_economy.md）。
//! 預設值在 Rust；可選覆寫檔 `game_balance.toml`（見 `GameConfig::load`）。

use std::path::Path;

use serde::{Deserialize, Serialize};

// ─────────────────────────────────────────────────────────────────────────────
// 根配置
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameConfig {
    pub disaster: DisasterConfig,
    pub economy: EconomyConfig,
    pub character: CharacterConfig,
    pub profession: ProfessionConfig,
    pub healing: HealingConfig,
    pub erosion: ErosionConfig,
    #[serde(default)]
    pub shop: ShopConfig,
    #[serde(default)]
    pub weather: WeatherConfig,
    #[serde(default)]
    pub narrative: NarrativeConfig,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            disaster: DisasterConfig::default(),
            economy: EconomyConfig::default(),
            character: CharacterConfig::default(),
            profession: ProfessionConfig::default(),
            healing: HealingConfig::default(),
            erosion: ErosionConfig::default(),
            shop: ShopConfig::default(),
            weather: WeatherConfig::default(),
            narrative: NarrativeConfig::default(),
        }
    }
}

impl GameConfig {
    /// 嘗試讀取 TOML；找不到或解析失敗則回傳 `default()`。
    pub fn load() -> Self {
        for path in ["game_balance.toml", "server/game_balance.toml"] {
            if let Ok(cfg) = Self::from_file(path) {
                tracing::info!("已載入平衡設定：{}", path);
                return cfg;
            }
        }
        Self::default()
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, String> {
        let text = std::fs::read_to_string(path.as_ref())
            .map_err(|e| format!("讀取失敗：{e}"))?;
        toml::from_str(&text).map_err(|e| format!("TOML 解析失敗：{e}"))
    }

    pub fn total_days(&self) -> i64 {
        self.disaster.total_days()
    }

    pub fn volcano_day(&self) -> i64 {
        self.disaster.volcano_day()
    }

    pub fn cycle_bounds(&self, cycle: i64) -> (i64, i64) {
        self.disaster.cycle_bounds(cycle)
    }

    /// 工作／探索受傷量倍率：第 1 天 = 1×，至 volcano 天線性增至 1 + bonus。
    pub fn field_injury_day_multiplier(&self, day: i64) -> f64 {
        let bonus = self.weather.field_injury_day_bonus_max;
        if bonus <= 0.0 {
            return 1.0;
        }
        let total = self.total_days();
        if total <= 1 {
            return 1.0;
        }
        let progress = ((day - 1).max(0) as f64) / ((total - 1) as f64);
        1.0 + progress * bonus
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 天災排程（docs/02 §A）
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DisasterConfig {
    pub cycle_length: i64,
    pub cycles: i64,
    pub early_buffer: i64,
    pub omen_lead_min: i64,
    pub omen_lead_max: i64,
    /// 第 N 週期天災穿透傷害基數：實際傷害 = damage_per_cycle × N（第 1 次 200、第 2 次 400…）。
    pub damage_per_cycle: f64,
}

impl Default for DisasterConfig {
    fn default() -> Self {
        Self {
            cycle_length: 28,
            cycles: 13,
            early_buffer: 2,
            omen_lead_min: 3,
            omen_lead_max: 5,
            damage_per_cycle: 200.0,
        }
    }
}

impl DisasterConfig {
    pub fn damage_for_cycle(&self, cycle: i64) -> f64 {
        self.damage_per_cycle * cycle.max(1) as f64
    }
    pub fn total_days(&self) -> i64 {
        self.cycle_length * self.cycles + 1
    }

    pub fn volcano_day(&self) -> i64 {
        self.total_days()
    }

    pub fn cycle_bounds(&self, cycle: i64) -> (i64, i64) {
        assert!(
            (1..=self.cycles).contains(&cycle),
            "cycle 必須在 1~{}，收到 {}",
            self.cycles,
            cycle
        );
        let start = (cycle - 1) * self.cycle_length + 1;
        let end = cycle * self.cycle_length;
        (start, end)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 資源與設施（docs/05 §4）
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EconomyConfig {
    /// 開局庫存
    pub start_food: f64,
    pub start_water: f64,
    pub start_wood: f64,
    pub start_stone: f64,
    /// 每人每日消耗（食物、水源各 1）
    pub food_per_capita: f64,
    pub water_per_capita: f64,
    /// 每日木材腐朽
    pub wood_decay_per_day: f64,
    /// 手動工作基礎產量（@tune）
    pub gather_food_base: f64,
    pub hunt_food_base: f64,
    pub ranch_food_base: f64,
    /// 品級 0/1/2 工作基礎產量（再疊能力與幸運）
    pub work_grade_base_0: f64,
    pub work_grade_base_1: f64,
    pub work_grade_base_2: f64,
    pub chop_wood_base: f64,
    pub mine_stone_base: f64,
    pub carry_water_base: f64,
    pub draw_water_base: f64,
    pub herbalism_base: f64,
    /// @deprecated
    pub build_wood_cost: f64,
    /// @deprecated
    pub build_fort_gain: f64,
    pub fort_start_max: f64,
    /// 修繕：木材、石材各付 base × 2^level，恢復同值
    pub fort_repair_base: f64,
    /// 升級工事：四資源各付 base × 2^level
    pub fort_upgrade_base_cost: f64,
    /// 設施每日被動產出（每座 +N）
    pub passive_food_per_farm: f64,
    /// 每座農田每日灌溉耗水
    pub farm_water_per_day: f64,
    pub passive_water_per_reservoir: f64,
    pub passive_water_per_river: f64,
    pub passive_wood_per_sawmill: f64,
    pub passive_stone_per_mine_shaft: f64,
    pub passive_herbs_per_greenhouse: f64,
    /// 設施首建耗材（木+石合計 15；同類第 N+1 座 ×(1+0.5×已有數)）
    pub reservoir_wood_cost: f64,
    pub reservoir_stone_cost: f64,
    pub mine_shaft_wood_cost: f64,
    pub mine_shaft_stone_cost: f64,
    pub sawmill_wood_cost: f64,
    pub farm_wood_cost: f64,
    pub farm_stone_cost: f64,
    pub greenhouse_wood_cost: f64,
    pub greenhouse_stone_cost: f64,
    #[serde(default = "default_resource_boost_wood_cost")]
    pub resource_boost_wood_cost: f64,
    #[serde(default = "default_resource_boost_stone_cost")]
    pub resource_boost_stone_cost: f64,
    /// 探索資源量 = 對口工作 base × 此比例 × U(0.5,1)（低於專職單次）
    pub explore_resource_scale: f64,
    /// 探索「有所收穫」物資範圍（legacy，未使用）
    pub explore_food_min: f64,
    pub explore_food_max: f64,
    pub explore_wood_min: f64,
    pub explore_wood_max: f64,
    pub explore_herb_min: f64,
    pub explore_herb_max: f64,
    pub explore_water_min: f64,
    pub explore_water_max: f64,
    pub explore_stone_min: f64,
    pub explore_stone_max: f64,
    /// 每多一座同類設施，耗材 +N（0.5 = +50%）
    pub facility_cost_scale_per_build: f64,
}

impl EconomyConfig {
    pub fn work_grade_base(&self, grade: u8) -> f64 {
        match grade.min(2) {
            0 => self.work_grade_base_0,
            1 => self.work_grade_base_1,
            _ => self.work_grade_base_2,
        }
    }
}

impl Default for EconomyConfig {
    fn default() -> Self {
        Self {
            start_food: 60.0,
            start_water: 20.0,
            start_wood: 40.0,
            start_stone: 0.0,
            food_per_capita: 1.0,
            water_per_capita: 1.0,
            wood_decay_per_day: 0.5,
            gather_food_base: 4.0,
            hunt_food_base: 7.0,
            ranch_food_base: 5.0,
            work_grade_base_0: 1.0,
            work_grade_base_1: 2.0,
            work_grade_base_2: 4.0,
            chop_wood_base: 6.0,
            mine_stone_base: 4.0,
            carry_water_base: 4.0,
            draw_water_base: 7.0,
            herbalism_base: 3.0,
            build_wood_cost: 5.0,
            build_fort_gain: 15.0,
            fort_start_max: 200.0,
            fort_repair_base: 10.0,
            fort_upgrade_base_cost: 500.0,
            passive_food_per_farm: 1.0,
            farm_water_per_day: 1.0,
            passive_water_per_reservoir: 1.0,
            passive_water_per_river: 0.5,
            passive_wood_per_sawmill: 1.0,
            passive_stone_per_mine_shaft: 1.0,
            passive_herbs_per_greenhouse: 1.0,
            reservoir_wood_cost: 12.0,
            reservoir_stone_cost: 3.0,
            mine_shaft_wood_cost: 6.0,
            mine_shaft_stone_cost: 9.0,
            sawmill_wood_cost: 15.0,
            farm_wood_cost: 10.0,
            farm_stone_cost: 5.0,
            greenhouse_wood_cost: 10.0,
            greenhouse_stone_cost: 5.0,
            resource_boost_wood_cost: 8.0,
            resource_boost_stone_cost: 7.0,
            explore_resource_scale: 0.35,
            explore_food_min: 2.0,
            explore_food_max: 5.0,
            explore_wood_min: 1.0,
            explore_wood_max: 3.0,
            explore_herb_min: 0.5,
            explore_herb_max: 1.5,
            explore_water_min: 1.0,
            explore_water_max: 3.0,
            explore_stone_min: 1.0,
            explore_stone_max: 3.0,
            facility_cost_scale_per_build: 0.5,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 角色屬性（docs/05 §2）
// ─────────────────────────────────────────────────────────────────────────────

fn default_stat_caps_by_tier() -> Vec<u8> {
    vec![20, 30, 40, 50, 65, 80, 95, 110, 130, 150, 200]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterConfig {
    pub hp_min: f64,
    pub hp_max: f64,
    pub sp_min: u8,
    pub sp_max: u8,
    /// 精神每降一級，每日 SP 恢復減少值（安定=回滿 sp_max）
    pub sp_mental_regen_penalty: u8,
    /// 各階能力上限（0 階起）；超出 max_tier 時用最後一檔
    #[serde(default = "default_stat_caps_by_tier")]
    pub stat_caps_by_tier: Vec<u8>,
    pub stat_roll_min: u8,
    pub stat_roll_max: u8,
    /// 精神區間閾值（mental 0~100）
    pub mental_stable_min: f64,
    pub mental_strained_min: f64,
    pub mental_shaken_min: f64,
    pub mental_paranoid_min: f64,
    /// 工作效率倍率
    pub efficiency_stable: f64,
    pub efficiency_strained: f64,
    pub efficiency_shaken: f64,
    pub efficiency_paranoid: f64,
    /// 休整恢復
    pub rest_hp_min: f64,
    pub rest_hp_max: f64,
    pub rest_mental_min: f64,
    pub rest_mental_max: f64,
    pub rest_stress_relief: f64,
    /// 挨餓或缺水：每日每人 HP 扣除（精神歸 0）
    #[serde(default = "default_deprivation_hp_loss")]
    pub deprivation_hp_loss: f64,
    /// 挨餓／脫水（保留：日誌／記憶用）
    pub starvation_days: i64,
    pub thirst_breakdown_days: i64,
    /// 性別微調：男 +str、女 +agi（0 = 關閉）
    pub gender_stat_bonus: u8,
    /// 主角開局五軸數值
    pub protagonist_stat: u8,
    /// 倖存者（夥伴）人數上限，不含主角
    pub max_survivors: u8,
}

impl Default for CharacterConfig {
    fn default() -> Self {
        Self {
            hp_min: 50.0,
            hp_max: 100.0,
            sp_min: 5,
            sp_max: 12,
            sp_mental_regen_penalty: 2,
            stat_caps_by_tier: default_stat_caps_by_tier(),
            stat_roll_min: 8,
            stat_roll_max: 14,
            mental_stable_min: 70.0,
            mental_strained_min: 50.0,
            mental_shaken_min: 30.0,
            mental_paranoid_min: 10.0,
            efficiency_stable: 1.0,
            efficiency_strained: 0.9,
            efficiency_shaken: 0.75,
            efficiency_paranoid: 0.5,
            rest_hp_min: 4.0,
            rest_hp_max: 8.0,
            rest_mental_min: 10.0,
            rest_mental_max: 15.0,
            rest_stress_relief: 15.0,
            deprivation_hp_loss: 30.0,
            starvation_days: 3,
            thirst_breakdown_days: 3,
            gender_stat_bonus: 1,
            protagonist_stat: 15,
            max_survivors: 36,
        }
    }
}

impl CharacterConfig {
    /// 該職業階的能力上限。
    pub fn stat_cap_for_tier(&self, tier: u8) -> u8 {
        let idx = tier as usize;
        if idx < self.stat_caps_by_tier.len() {
            self.stat_caps_by_tier[idx]
        } else {
            self.stat_caps_by_tier.last().copied().unwrap_or(200)
        }
    }

    pub fn max_stat_cap(&self) -> u8 {
        self.stat_caps_by_tier.last().copied().unwrap_or(200)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 職業、升階、徵召（docs/05 §3）
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfessionConfig {
    /// @deprecated 悟職業已併入野外遭遇，與徵人同機率
    #[serde(default)]
    pub job_discovery_chance: f64,
    /// 升等機率 = 當前階 × 此係數（0.0001 = 每階 0.01%）
    #[serde(default = "default_grade_up_per_tier")]
    pub grade_up_chance_per_tier: f64,
    /// @deprecated 舊版固定升等機率
    #[serde(default)]
    pub grade_up_chance: f64,
    /// 升階機率 = 當前階 × 此係數（0.001 = 每階 0.1%）
    #[serde(default = "default_tier_up_per_tier")]
    pub tier_up_chance_per_tier: f64,
    /// @deprecated 舊版統一機率
    #[serde(default)]
    pub promote_chance: f64,
    /// 升階基礎機率（0.0001 = 0.01%，舊版保留）
    pub tier_base_chance: f64,
    /// 每 10 次對口工作 +此機率
    pub tier_chance_per_10_actions: f64,
    /// @deprecated 請用 tier_pity_counts
    pub tier_pity_count: u32,
    /// 升階保底：index = 當前 tier，達次數必升一階（更高 tier 沿用末項）
    #[serde(default = "default_tier_pity_counts")]
    pub tier_pity_counts: Vec<u32>,
    /// 升品保底：index = 當前 grade，達次數必升一品（更高 grade 沿用末項）
    #[serde(default = "default_grade_pity_counts")]
    pub grade_pity_counts: Vec<u32>,
    pub max_tier: u8,
    /// 升階專項成長： (spec_growth_base_min + spec_growth_n_mul × N)% ～ (spec_growth_base_max + …)%
    pub spec_growth_base_min: f64,
    pub spec_growth_base_max: f64,
    pub spec_growth_n_mul: f64,
    /// 升階其他軸成長 % 範圍
    pub other_growth_min: f64,
    pub other_growth_max: f64,
    /// 新 NPC 職業／階位分佈（機率總和應為 1.0）
    pub spawn_none: f64,
    pub spawn_tier0: f64,
    pub spawn_tier1: f64,
    pub spawn_tier2: f64,
    /// 名額滿時，無職業者野外悟職成功率（再依 tier0/1/2 權重抽階）
    #[serde(default = "default_self_discover_chance")]
    pub self_discover_chance: f64,
    pub spawn_tier3: f64,
    pub spawn_tier4: f64,
    /// 職業階級產量加成：有對口職業時 +N×(階+1)，0 階 = +10%（主動本職工作）
    pub tier_output_bonus_per_level: f64,
    /// 設施被動產出：每階 +N%（0 階 0%），上限见 facility_bonus_pct_max
    #[serde(default = "default_facility_bonus_pct_per_tier")]
    pub facility_bonus_pct_per_tier: f64,
    #[serde(default = "default_facility_bonus_pct_max")]
    pub facility_bonus_pct_max: f64,
    /// 主角升等最高品階（0=主角 … 4=救世主，共五階段）
    #[serde(default = "default_protagonist_max_grade")]
    pub protagonist_max_grade: u8,
    /// 單一職業線存活人數上限（含主角）
    #[serde(default = "default_max_per_profession_line")]
    pub max_per_profession_line: u8,
}

fn default_max_per_profession_line() -> u8 {
    7
}

fn default_self_discover_chance() -> f64 {
    0.05
}

fn default_protagonist_max_grade() -> u8 {
    4
}

fn default_grade_up_per_tier() -> f64 {
    0.0001
}

fn default_tier_up_per_tier() -> f64 {
    0.001
}

fn default_resource_boost_wood_cost() -> f64 {
    8.0
}

fn default_resource_boost_stone_cost() -> f64 {
    7.0
}

fn default_facility_bonus_pct_per_tier() -> f64 {
    5.0
}

fn default_facility_bonus_pct_max() -> f64 {
    30.0
}

fn default_tier_pity_counts() -> Vec<u32> {
    (1..=10).map(|n| n * 500).collect()
}

fn default_grade_pity_counts() -> Vec<u32> {
    vec![15_000, 50_000]
}

fn pity_threshold(counts: &[u32], index: u8) -> u32 {
    if counts.is_empty() {
        return u32::MAX;
    }
    let idx = index as usize;
    counts
        .get(idx)
        .copied()
        .unwrap_or_else(|| *counts.last().unwrap())
}

impl Default for ProfessionConfig {
    fn default() -> Self {
        Self {
            job_discovery_chance: 0.0,
            grade_up_chance_per_tier: 0.00002,
            grade_up_chance: 0.0,
            tier_up_chance_per_tier: 0.0002,
            promote_chance: 0.0,
            tier_base_chance: 0.0001,
            tier_chance_per_10_actions: 0.0001,
            tier_pity_count: 500,
            tier_pity_counts: default_tier_pity_counts(),
            grade_pity_counts: default_grade_pity_counts(),
            max_tier: 10,
            spec_growth_base_min: 30.0,
            spec_growth_base_max: 50.0,
            spec_growth_n_mul: 10.0,
            other_growth_min: 10.0,
            other_growth_max: 30.0,
            spawn_none: 0.90,
            spawn_tier0: 0.09,
            spawn_tier1: 0.005,
            spawn_tier2: 0.005,
            self_discover_chance: default_self_discover_chance(),
            spawn_tier3: 0.0,
            spawn_tier4: 0.0,
            tier_output_bonus_per_level: 0.10,
            facility_bonus_pct_per_tier: 5.0,
            facility_bonus_pct_max: 30.0,
            protagonist_max_grade: 4,
            max_per_profession_line: default_max_per_profession_line(),
        }
    }
}

impl ProfessionConfig {
    /// 設施被動加成 %：0 階 0%、1 階 5% … 6 階及以上 30%。
    pub fn facility_bonus_pct(&self, tier: u8) -> f64 {
        ((tier as f64) * self.facility_bonus_pct_per_tier).min(self.facility_bonus_pct_max)
    }

    /// 新階 N 的專項加成 % 區間 [min, max]。
    pub fn spec_growth_range(&self, tier: u8) -> (f64, f64) {
        let n = tier as f64;
        (
            self.spec_growth_base_min + self.spec_growth_n_mul * n,
            self.spec_growth_base_max + self.spec_growth_n_mul * n,
        )
    }

    /// 升等判定機率：用 (tier+1)×係數（0 階時晉等為 0.01%）。
    pub fn grade_up_roll_chance(&self, tier: u8) -> f64 {
        (tier as f64 + 1.0) * self.grade_up_chance_per_tier
    }

    /// UI 顯示：當前 tier 對應升等機率（0 階 = 0%，10 階 = 0.1%）。
    pub fn grade_up_display_chance(&self, tier: u8) -> f64 {
        tier.min(self.max_tier) as f64 * self.grade_up_chance_per_tier
    }

    /// 升階判定機率：由 tier 晉至 tier+1 時用 (tier+1)×係數（0→1 階為 0.1%）。
    pub fn tier_up_roll_chance(&self, tier: u8) -> f64 {
        if tier >= self.max_tier {
            return 0.0;
        }
        (tier as f64 + 1.0) * self.tier_up_chance_per_tier
    }

    /// UI 顯示：當前 tier 對應機率（0 階 = 0%，10 階 = 1%）。
    pub fn tier_up_display_chance(&self, tier: u8) -> f64 {
        tier.min(self.max_tier) as f64 * self.tier_up_chance_per_tier
    }

    /// 當前 tier 升下一階所需對口工作次數（保底）。
    pub fn tier_pity_threshold(&self, tier: u8) -> u32 {
        pity_threshold(&self.tier_pity_counts, tier)
    }

    /// 當前 grade 升下一品所需對口工作次數（保底）。
    pub fn grade_pity_threshold(&self, grade: u8) -> u32 {
        pity_threshold(&self.grade_pity_counts, grade)
    }

    /// 當次對口工作升階機率（含遞增，不含保底）。
    pub fn tier_chance_at(&self, action_count: u32) -> f64 {
        let bonus = (action_count / 10) as f64 * self.tier_chance_per_10_actions;
        self.tier_base_chance + bonus
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 治療（docs/05 §6）
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HealingConfig {
    /// 單次治療量隨機倍率區間（對 √wis 結果）
    pub heal_roll_min: f64,
    pub heal_roll_max: f64,
    pub hp_potion_min: f64,
    pub hp_potion_max: f64,
    pub stability_potion_mental_min: f64,
    pub stability_potion_mental_max: f64,
    pub stability_potion_stress_relief: f64,
    /// 手動藥草治療：消耗量與回復 HP
    pub herb_heal_cost: f64,
    pub herb_heal_amount: f64,
}

impl Default for HealingConfig {
    fn default() -> Self {
        Self {
            heal_roll_min: 1.0,
            heal_roll_max: 1.20,
            hp_potion_min: 25.0,
            hp_potion_max: 40.0,
            stability_potion_mental_min: 12.0,
            stability_potion_mental_max: 22.0,
            stability_potion_stress_relief: 20.0,
            herb_heal_cost: 1.0,
            herb_heal_amount: 25.0,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 天氣（每日消耗、庫存、工作效率）
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WeatherConfig {
    pub hot_water_mult: f64,
    pub hot_work_eff: f64,
    pub humid_wood_mult: f64,
    pub humid_work_eff: f64,
    pub cold_food_mult: f64,
    pub cold_work_eff: f64,
    pub dry_stone_mult: f64,
    pub dry_work_eff: f64,
    pub fog_work_eff: f64,
    pub fog_intel_eff: f64,
    pub earthquake_work_eff: f64,
    pub earthquake_heavy_eff: f64,
    pub sandstorm_outdoor_eff: f64,
    pub sandstorm_work_eff: f64,
    pub explore_empty_chance: f64,
    pub explore_injury_chance: f64,
    pub work_injury_chance: f64,
    pub field_injury_pct_min: f64,
    pub field_injury_pct_max: f64,
    /// 至 volcano 天時，野外／工作受傷量額外倍率（第 1 天 = 1×，末日 = 1 + 此值）
    pub field_injury_day_bonus_max: f64,
    pub explore_recruit_first_pct: f64,
    pub explore_recruit_min_pct: f64,
    pub explore_river_chance: f64,
    pub explore_mine_chance: f64,
    pub explore_item_chance: f64,
    pub explore_item_revival_weight: f64,
    pub explore_item_hp_weight: f64,
    pub explore_item_sp_weight: f64,
    pub explore_item_enhancement_weight: f64,
    pub explore_item_stability_weight: f64,
    pub explore_resource_chance: f64,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            hot_water_mult: 1.5,
            hot_work_eff: 0.85,
            humid_wood_mult: 0.9,
            humid_work_eff: 0.90,
            cold_food_mult: 1.5,
            cold_work_eff: 0.85,
            dry_stone_mult: 0.9,
            dry_work_eff: 0.90,
            fog_work_eff: 0.75,
            fog_intel_eff: 1.10,
            earthquake_work_eff: 0.85,
            earthquake_heavy_eff: 0.65,
            sandstorm_outdoor_eff: 0.55,
            sandstorm_work_eff: 0.75,
            explore_empty_chance: 0.25,
            explore_injury_chance: 0.05,
            work_injury_chance: 0.05,
            field_injury_pct_min: 0.025,
            field_injury_pct_max: 0.10,
            field_injury_day_bonus_max: 2.0,
            explore_recruit_first_pct: 0.20,
            explore_recruit_min_pct: 0.01,
            explore_river_chance: 0.05,
            explore_mine_chance: 0.05,
            explore_item_chance: 0.10,
            explore_item_revival_weight: 0.01,
            explore_item_hp_weight: 0.30,
            explore_item_sp_weight: 0.30,
            explore_item_enhancement_weight: 0.19,
            explore_item_stability_weight: 0.30,
            explore_resource_chance: 0.20,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 營地商店（全隊永久強化）
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShopConfig {
    /// 球類（冥想／回復／安定）各資源起售價
    #[serde(default = "default_orb_base_cost")]
    pub orb_base_cost: f64,
    /// 水晶各資源起售價
    #[serde(default = "default_crystal_base_cost")]
    pub crystal_base_cost: f64,
    /// 每已購 1 件，下次同類售價 ×此倍率（2 = 翻倍）
    #[serde(default = "default_shop_cost_multiplier")]
    pub cost_multiplier: f64,
    /// 每顆安定球：每日全隊精神恢復量（購買時不加精神、不提升上限）
    #[serde(default = "default_stability_orb_mental_per_day")]
    pub stability_orb_mental_per_day: f64,
    /// @deprecated 舊版統一基礎價
    #[serde(default = "default_crystal_base_cost")]
    pub base_cost: f64,
    /// @deprecated 舊版線性加成，已改為 cost_multiplier 翻倍
    #[serde(default)]
    pub cost_scale_per_buy: f64,
}

fn default_orb_base_cost() -> f64 {
    100.0
}

fn default_crystal_base_cost() -> f64 {
    50.0
}

fn default_shop_cost_multiplier() -> f64 {
    2.0
}

fn default_stability_orb_mental_per_day() -> f64 {
    5.0
}

fn default_deprivation_hp_loss() -> f64 {
    30.0
}

impl Default for ShopConfig {
    fn default() -> Self {
        Self {
            orb_base_cost: 100.0,
            crystal_base_cost: 50.0,
            cost_multiplier: 2.0,
            stability_orb_mental_per_day: 5.0,
            base_cost: 50.0,
            cost_scale_per_buy: 0.0,
        }
    }
}

impl ShopConfig {
    pub fn item_base_cost(&self, kind: crate::shop::ShopItemKind) -> f64 {
        use crate::shop::ShopItemKind;
        match kind {
            ShopItemKind::MeditationOrb
            | ShopItemKind::RecoveryOrb
            | ShopItemKind::StabilityOrb => self.orb_base_cost,
            _ => self.crystal_base_cost,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 磨損與 HP 侵蝕（docs/02 §B、docs/05 §8）
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ErosionConfig {
    /// 跨局五軸／能力上限扣減比例（局末）
    pub loop_decay: f64,
    /// 精神崩潰閾值（舊版 mental_stability，遷移中）
    pub breakdown_threshold: f64,
    /// 飽食不足時每日 max_hp 固定扣除量
    pub unfed_max_hp_loss: f64,
    pub max_hp_floor: f64,
    /// 精神狀態對 HP 侵蝕的倍率（安定～崩潰）
    pub mental_mult_stable: f64,
    pub mental_mult_strained: f64,
    pub mental_mult_shaken: f64,
    pub mental_mult_paranoid: f64,
    pub mental_mult_broken: f64,
    /// 局內創傷扣精神（StrainEvent 用）
    pub strain_disaster_injury: f64,
    pub strain_starvation: f64,
    pub strain_witness_death: f64,
    pub strain_abandoned: f64,
    /// 復活後 HP 比例
    pub revival_hp_ratio: f64,
}

impl Default for ErosionConfig {
    fn default() -> Self {
        Self {
            loop_decay: 0.10,
            breakdown_threshold: 30.0,
            unfed_max_hp_loss: 5.0,
            max_hp_floor: 10.0,
            mental_mult_stable: 1.0,
            mental_mult_strained: 1.25,
            mental_mult_shaken: 1.5,
            mental_mult_paranoid: 1.75,
            mental_mult_broken: 2.0,
            strain_disaster_injury: 15.0,
            strain_starvation: 10.0,
            strain_witness_death: 25.0,
            strain_abandoned: 20.0,
            revival_hp_ratio: 0.30,
        }
    }
}

impl ErosionConfig {
    pub fn mental_hp_mult(&self, mental: f64, character: &CharacterConfig) -> f64 {
        if mental >= character.mental_stable_min {
            self.mental_mult_stable
        } else if mental >= character.mental_strained_min {
            self.mental_mult_strained
        } else if mental >= character.mental_shaken_min {
            self.mental_mult_shaken
        } else if mental >= character.mental_paranoid_min {
            self.mental_mult_paranoid
        } else {
            self.mental_mult_broken
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 敘事 / 朝會
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NarrativeConfig {
    /// 每日朝會最多幾位倖存者發言（其餘略過以加快推進）。
    pub briefing_max_speakers: u8,
}

impl Default for NarrativeConfig {
    fn default() -> Self {
        Self {
            briefing_max_speakers: 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disaster_damage_scales_with_cycle() {
        let c = DisasterConfig::default();
        assert_eq!(c.damage_for_cycle(1), 200.0);
        assert_eq!(c.damage_for_cycle(5), 1000.0);
        assert_eq!(c.damage_for_cycle(13), 2600.0);
    }

    #[test]
    fn total_and_volcano_day() {
        let c = GameConfig::default();
        assert_eq!(c.total_days(), 365);
        assert_eq!(c.volcano_day(), 365);
    }

    #[test]
    fn field_injury_day_multiplier_scales_linearly() {
        let c = GameConfig::default();
        assert_eq!(c.field_injury_day_multiplier(1), 1.0);
        assert!((c.field_injury_day_multiplier(183) - 2.0).abs() < 0.01);
        assert!((c.field_injury_day_multiplier(365) - 3.0).abs() < 0.01);
    }

    #[test]
    fn cycle_bounds_ok() {
        let c = GameConfig::default();
        assert_eq!(c.cycle_bounds(1), (1, 28));
        assert_eq!(c.cycle_bounds(13), (337, 364));
    }

    #[test]
    fn spawn_rates_sum_to_one() {
        let p = ProfessionConfig::default();
        let sum = p.spawn_none + p.spawn_tier0 + p.spawn_tier1 + p.spawn_tier2;
        assert!((sum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn spec_growth_tier2() {
        let p = ProfessionConfig::default();
        assert_eq!(p.spec_growth_range(2), (50.0, 70.0));
    }

    #[test]
    fn tier_chance_increases() {
        let p = ProfessionConfig::default();
        assert!(p.tier_chance_at(100) > p.tier_chance_at(0));
    }

    #[test]
    fn stat_cap_for_tier_table() {
        let c = CharacterConfig::default();
        assert_eq!(c.stat_cap_for_tier(0), 20);
        assert_eq!(c.stat_cap_for_tier(1), 30);
        assert_eq!(c.stat_cap_for_tier(5), 80);
        assert_eq!(c.stat_cap_for_tier(10), 200);
        assert_eq!(c.stat_cap_for_tier(99), 200);
    }

    #[test]
    fn facility_bonus_pct_by_tier() {
        let p = ProfessionConfig::default();
        assert_eq!(p.facility_bonus_pct(0), 0.0);
        assert_eq!(p.facility_bonus_pct(1), 5.0);
        assert_eq!(p.facility_bonus_pct(2), 10.0);
        assert_eq!(p.facility_bonus_pct(5), 25.0);
        assert_eq!(p.facility_bonus_pct(6), 30.0);
        assert_eq!(p.facility_bonus_pct(10), 30.0);
    }

    #[test]
    fn default_toml_roundtrip() {
        let cfg = GameConfig::default();
        let toml_str = toml::to_string_pretty(&cfg).unwrap();
        let parsed: GameConfig = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.economy.food_per_capita, 1.0);
    }
}
