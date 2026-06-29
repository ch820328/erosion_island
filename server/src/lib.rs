//! Erosion Island 後端核心函式庫。

pub mod auto_action;
pub mod balance_sim;
pub mod config;
pub mod erosion;
pub mod facilities;
pub mod fortification;
pub mod game;
pub mod healing;
pub mod items;
pub mod memory;
pub mod models;
pub mod names;
pub mod narrative;
pub mod persist;
pub mod profession;
pub mod resources;
pub mod rng;
pub mod scheduler;
pub mod shop;
pub mod social;
pub mod stats;
pub mod weather;

pub use config::{
    CharacterConfig, DisasterConfig, EconomyConfig, ErosionConfig, GameConfig, HealingConfig,
    ProfessionConfig, WeatherConfig,
};
pub use facilities::FacilityKind;
pub use game::GameLoop;
pub use items::CampItem;
pub use shop::ShopItemKind;
pub use models::{
    Agent, DayReport, DisasterType, GameState, Gender, MentalState, PlayerAction,
};
pub use profession::{BaseLine, JobKind, ProfessionGrade, ProfessionSlot};
pub use narrative::{NarrativeContext, Narrator};
pub use resources::CommandResult;
pub use fortification::{fort_repair_unit, fort_upgrade_unit_cost, repair_fortification, upgrade_fortification};
pub use weather::Weather;
pub use rng::Rng;
pub use social::{RelationshipMatrix, SocialEvent, PLAYER_ID};
