//! CLI 模擬：連續推進 365 天，驗證天災如期爆發、Loop 正確重置並扣減能力。
//!
//! ```bash
//! cargo run --bin sim -- --seed 42
//! cargo run --bin sim -- --batch 100    # 批量平衡報告（夥伴自動派工）
//! ```

use erosion_island::balance_sim::{format_balance_report, run_balance_batch};
use erosion_island::config::GameConfig;
use erosion_island::game::GameLoop;
use erosion_island::models::Agent;

fn starting_cast() -> Vec<Agent> {
    let cfg = GameConfig::default();
    vec![Agent::protagonist(&cfg)]
}

struct Args {
    seed: u32,
    loops: i64,
    batch: Option<u32>,
}

fn parse_args() -> Args {
    let args: Vec<String> = std::env::args().collect();
    let mut seed: u32 = 42;
    let mut loops: i64 = 1;
    let mut batch: Option<u32> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse().ok()) {
                    seed = v;
                }
                i += 2;
            }
            "--loops" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse().ok()) {
                    loops = v;
                }
                i += 2;
            }
            "--batch" => {
                let v = args
                    .get(i + 1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(100);
                batch = Some(v);
                i += 2;
            }
            _ => i += 1,
        }
    }
    Args { seed, loops, batch }
}

fn run_single(seed: u32, loops: i64) {
    let cfg = GameConfig::default();
    let mut game = GameLoop::new(starting_cast(), cfg.clone(), seed);

    let bar = "=".repeat(60);
    println!("{bar}");
    println!("🌋 Erosion Island 模擬  (seed={seed}, 一年={} 天)", cfg.total_days());
    println!("{bar}");

    for li in 0..loops {
        println!("\n────────── 第 {} 局 ──────────", li + 1);
        println!("  [GM 視角] 本局隱藏天災排程：");
        for plan in &game.state.schedule {
            let tag = if plan.disaster_type == erosion_island::models::DisasterType::Volcano {
                "終焉".to_string()
            } else {
                format!("週期{}", plan.cycle)
            };
            println!(
                "    Day {:>3}  {:<8} {:<6} (前兆提前 {} 天)",
                plan.disaster_day,
                tag,
                plan.disaster_type.label(),
                plan.omen_lead
            );
        }

        println!("\n  [玩家視角] 逐日事件（僅列出有事件的日子）：");
        let reports = game.run_year();
        for r in &reports {
            let mut parts: Vec<String> = Vec::new();
            if !r.omens.is_empty() {
                parts.push(format!("前兆: {}", r.omens.join(" / ")));
            }
            if let Some(d) = &r.disaster {
                if !r.volcano {
                    parts.push(format!("⚡天災爆發: {}", d));
                }
            }
            if !r.casualties.is_empty() {
                parts.push(format!("☠ 死亡: {}", r.casualties.join("、")));
            }
            if !r.breakdowns.is_empty() {
                parts.push(format!("🧠 崩潰: {}", r.breakdowns.join("、")));
            }
            if r.volcano {
                parts.push("🌋 終焉火山爆發，本局結束".to_string());
            }
            if !parts.is_empty() {
                println!("    Day {:>3} | {}", r.day, parts.join(" | "));
            }
        }

        let end = reports.last().unwrap();
        let cause = if end.volcano { "終焉火山" } else { "全員滅亡" };
        println!("\n  ▶ 本局結束（{}），於 Day {}。", cause, end.day);

        println!("  ▶ 跨局磨損後夥伴狀態：");
        for a in &game.state.agents {
            println!(
                "    {:<5} loop={} maxHP={:>5.1} 精神={:>5.1} ({}) 情報可信度={}",
                a.name,
                a.loop_count,
                a.max_hp,
                a.mental,
                a.mental_state.label(),
                a.prediction_reliability()
            );
        }
    }
}

fn main() {
    let args = parse_args();
    if let Some(n) = args.batch {
        let cfg = GameConfig::default();
        let report = run_balance_batch(n, &cfg);
        print!("{}", format_balance_report(&report));
        return;
    }
    run_single(args.seed, args.loops);
}
