//! 每日天氣：消耗修正、資源衰減、工作效率。

use serde::{Deserialize, Serialize};

use crate::config::WeatherConfig;
use crate::models::PlayerAction;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    #[default]
    Hot,
    Humid,
    Cold,
    Dry,
    Fog,
    Earthquake,
    Sandstorm,
}

impl Weather {
    pub const ALL: [Weather; 7] = [
        Weather::Hot,
        Weather::Humid,
        Weather::Cold,
        Weather::Dry,
        Weather::Fog,
        Weather::Earthquake,
        Weather::Sandstorm,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Weather::Hot => "炎熱",
            Weather::Humid => "潮濕",
            Weather::Cold => "寒冷",
            Weather::Dry => "乾燥",
            Weather::Fog => "大霧",
            Weather::Earthquake => "地震",
            Weather::Sandstorm => "沙塵暴",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Weather::Hot => "水源消耗 +50%",
            Weather::Humid => "總木材 −10%",
            Weather::Cold => "食物消耗 +50%",
            Weather::Dry => "總石材 −10%",
            Weather::Fog => "戶外工作效率降低",
            Weather::Earthquake => "體力工作大幅減效",
            Weather::Sandstorm => "戶外探索幾近停擺",
        }
    }

    pub fn random(rng: &mut Rng) -> Self {
        *rng.choice(&Self::ALL)
    }

    pub fn food_consumption_mult(&self, cfg: &WeatherConfig) -> f64 {
        match self {
            Weather::Cold => cfg.cold_food_mult,
            _ => 1.0,
        }
    }

    pub fn water_consumption_mult(&self, cfg: &WeatherConfig) -> f64 {
        match self {
            Weather::Hot => cfg.hot_water_mult,
            _ => 1.0,
        }
    }

    pub fn wood_stock_mult(&self, cfg: &WeatherConfig) -> f64 {
        match self {
            Weather::Humid => cfg.humid_wood_mult,
            _ => 1.0,
        }
    }

    pub fn stone_stock_mult(&self, cfg: &WeatherConfig) -> f64 {
        match self {
            Weather::Dry => cfg.dry_stone_mult,
            _ => 1.0,
        }
    }

    /// 工作產出效率（疊乘精神狀態與職業加成前）。
    pub fn work_multiplier(&self, cfg: &WeatherConfig, action: PlayerAction) -> f64 {
        match self {
            Weather::Hot => match action {
                PlayerAction::Gather
                | PlayerAction::Hunt
                | PlayerAction::ChopWood
                | PlayerAction::Mine
                | PlayerAction::Explore
                | PlayerAction::CarryWater
                | PlayerAction::DrawWater => cfg.hot_work_eff,
                _ => 1.0,
            },
            Weather::Humid => cfg.humid_work_eff,
            Weather::Cold => match action {
                PlayerAction::Gather
                | PlayerAction::Hunt
                | PlayerAction::Explore
                | PlayerAction::CarryWater
                | PlayerAction::DrawWater => cfg.cold_work_eff,
                _ => 1.0,
            },
            Weather::Dry => match action {
                PlayerAction::Mine | PlayerAction::ChopWood => cfg.dry_work_eff,
                _ => 1.0,
            },
            Weather::Fog => match action {
                PlayerAction::Intel => cfg.fog_intel_eff,
                PlayerAction::Explore | PlayerAction::Gather | PlayerAction::Hunt => {
                    cfg.fog_work_eff
                }
                _ => 1.0,
            },
            Weather::Earthquake => match action {
                PlayerAction::Build | PlayerAction::Repair | PlayerAction::Mine => {
                    cfg.earthquake_heavy_eff
                }
                _ => cfg.earthquake_work_eff,
            },
            Weather::Sandstorm => match action {
                PlayerAction::Rest | PlayerAction::Intel => 1.0,
                PlayerAction::Explore
                | PlayerAction::Gather
                | PlayerAction::Hunt
                | PlayerAction::ChopWood
                | PlayerAction::CarryWater
                | PlayerAction::DrawWater => cfg.sandstorm_outdoor_eff,
                _ => cfg.sandstorm_work_eff,
            },
        }
    }
}
