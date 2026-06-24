//! 敘事層所需的 NarrativeContext（由規則層的 Agent 組裝）。

use crate::models::{Agent, MentalState};

#[derive(Clone, Debug)]
pub struct NarrativeContext {
    pub name: String,
    pub profession_label: String,
    pub loop_count: i64,
    pub mental: f64,
    pub mental_state: MentalState,
    pub persona_seed: String,
    pub soul_digest: String,
    pub relationships: String,
    pub omens: Vec<String>,
}

impl NarrativeContext {
    pub fn from_agent(agent: &Agent, relationships: String, omens: Vec<String>) -> Self {
        Self {
            name: agent.name.clone(),
            profession_label: agent.job_label(),
            loop_count: agent.loop_count,
            mental: agent.mental,
            mental_state: agent.mental_state,
            persona_seed: agent.persona_seed.clone(),
            soul_digest: agent.soul_digest.clone(),
            relationships,
            omens,
        }
    }
}
