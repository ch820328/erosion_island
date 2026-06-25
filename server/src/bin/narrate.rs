//! 階段二 Demo：實連 Ollama 跑一場「朝會」與跨局潛意識展示。

use erosion_island::config::GameConfig;
use erosion_island::game::GameLoop;
use erosion_island::models::Agent;
use erosion_island::narrative::soul_erosion::build_soul_digest;
use erosion_island::narrative::{LlmEnv, NarrativeContext, Narrator};
use erosion_island::social::RelationshipMatrix;

fn cast() -> Vec<Agent> {
    let cfg = GameConfig::default();
    vec![Agent::protagonist(&cfg).with_persona(
        "你是這座島上僅存的倖存者。五項能力均衡，什麼工作都能親自動手。",
    )]
}

#[tokio::main]
async fn main() {
    if dotenvy::from_path("../.env").is_err() {
        let _ = dotenvy::dotenv();
    }
    let mock = std::env::args().any(|a| a == "--mock");

    let env = LlmEnv::from_env();
    let narrator = if mock {
        Narrator::Mock
    } else {
        Narrator::from_env()
    };

    let backend = if mock {
        "MockNarrator".to_string()
    } else {
        format!("Ollama {} @ {}", env.chat_model, env.ollama_url)
    };
    let bar = "=".repeat(64);
    println!("{bar}");
    println!("🧠 階段二 敘事層 Demo  ({backend})");
    println!("{bar}");

    let mut game = GameLoop::new(cast(), GameConfig::default(), 7);
    let rel = RelationshipMatrix::new();

    let mut omens_today: Vec<String> = Vec::new();
    for _ in 0..220 {
        let r = game.advance_day();
        if !r.omens.is_empty() {
            omens_today = r.omens.clone();
        }
        if let Some(d) = &r.disaster {
            if !r.volcano {
                println!("\n⚡ 第 {} 天爆發「{}」", r.day, d);
                if !r.casualties.is_empty() {
                    println!("   ☠ 死亡：{}", r.casualties.join("、"));
                }
                if !r.breakdowns.is_empty() {
                    println!("   🧠 崩潰：{}", r.breakdowns.join("、"));
                }
            }
        }
        if r.loop_ended {
            break;
        }
        let total: usize = game.state.agents.iter().map(|a| a.memory.size()).sum();
        if total >= 4 && game.state.living_count() >= 1 {
            break;
        }
    }

    let name_of = |id: &str| {
        game.state
            .agents
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| id.to_string())
    };

    println!("\n── 朝會發言（LLM 生成）──");
    for agent in game.state.agents.iter().filter(|a| a.alive) {
        let is_commander = |id: &str| game.state.is_commander_id(id);
        let rels = rel.summary_for(&agent.id, &name_of, is_commander);
        let ctx = NarrativeContext::from_agent(agent, rels, omens_today.clone());
        let line = narrator.morning_briefing(&ctx).await;
        println!(
            "\n【{}／{}／精神{}】",
            agent.name,
            agent.job_label(),
            agent.mental.round() as i64
        );
        println!("  {}", line);
    }

    if let Some(me) = game
        .state
        .agents
        .iter()
        .find(|a| a.is_protagonist && a.alive)
    {
        println!("\n── 內心獨白（職業專長對話）──");
        let is_commander = |id: &str| game.state.is_commander_id(id);
        let rels = rel.summary_for(&me.id, &name_of, is_commander);
        let ctx = NarrativeContext::from_agent(me, rels, omens_today.clone());
        let reply = narrator
            .talk(&ctx, "這座島還能撐多久？我該先做什麼？")
            .await;
        println!("  我 → 自己：這座島還能撐多久？");
        println!("  我：{}", reply);
    }

    println!("\n── 跨局潛意識預覽（soul_erosion digest，模擬進入下一局）──");
    for agent in &game.state.agents {
        let digest = build_soul_digest(&agent.memory, agent.loop_count + 1, 3);
        println!(
            "\n【{}】記憶筆數={} 侵蝕強度={:.2}",
            agent.name,
            agent.memory.size(),
            digest.factor
        );
        for line in digest.text.split('\n') {
            println!("  {}", line);
        }
    }
}
