//! 五軸能力（力量／敏捷／智慧／體力／運氣）。

use serde::{Deserialize, Serialize};

use crate::config::CharacterConfig;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Stats {
    pub str: u8,
    pub agi: u8,
    pub wis: u8,
    pub sta: u8,
    pub luk: u8,
}

impl Stats {
    pub fn roll(cfg: &CharacterConfig, rng: &mut Rng) -> Self {
        let roll = |rng: &mut Rng| rng.int(cfg.stat_roll_min as i64, cfg.stat_roll_max as i64) as u8;
        Self {
            str: roll(rng),
            agi: roll(rng),
            wis: roll(rng),
            sta: roll(rng),
            luk: roll(rng),
        }
    }

    pub fn cap(mut self, cap: u8) -> Self {
        self.str = self.str.min(cap);
        self.agi = self.agi.min(cap);
        self.wis = self.wis.min(cap);
        self.sta = self.sta.min(cap);
        self.luk = self.luk.min(cap);
        self
    }

    pub fn get(&self, axis: StatAxis) -> u8 {
        match axis {
            StatAxis::Str => self.str,
            StatAxis::Agi => self.agi,
            StatAxis::Wis => self.wis,
            StatAxis::Sta => self.sta,
            StatAxis::Luk => self.luk,
        }
    }

    pub fn set(&mut self, axis: StatAxis, v: u8) {
        match axis {
            StatAxis::Str => self.str = v,
            StatAxis::Agi => self.agi = v,
            StatAxis::Wis => self.wis = v,
            StatAxis::Sta => self.sta = v,
            StatAxis::Luk => self.luk = v,
        }
    }

    pub fn clamp_to_cap(&mut self, cap: u8) {
        self.str = self.str.min(cap);
        self.agi = self.agi.min(cap);
        self.wis = self.wis.min(cap);
        self.sta = self.sta.min(cap);
        self.luk = self.luk.min(cap);
    }
}

pub fn clamp_stats_pair(stats: &mut Stats, max_stats: &mut Stats, cap: u8) {
    stats.clamp_to_cap(cap);
    max_stats.clamp_to_cap(cap);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatAxis {
    Str,
    Agi,
    Wis,
    Sta,
    Luk,
}
