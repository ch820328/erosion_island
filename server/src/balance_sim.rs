//! 批量平衡模擬：多 seed 跑完一年，彙總資源與存活曲線。

use crate::auto_action::auto_execute_all_companions;
use crate::config::GameConfig;
use crate::game::GameLoop;
use crate::models::Agent;
use crate::profession::{BaseLine, ProfessionSlot};
use crate::rng::Rng;

#[derive(Clone, Debug, Default)]
pub struct BalanceSample {
    pub seed: u32,
    pub end_day: i64,
    pub volcano: bool,
    pub game_over: bool,
    pub living: usize,
    pub food: f64,
    pub water: f64,
    pub wood: f64,
    pub stone: f64,
    pub fort_current: f64,
    pub fort_max: f64,
    pub min_food: f64,
    pub min_water: f64,
}

#[derive(Clone, Debug, Default)]
pub struct BalanceReport {
    pub runs: usize,
    pub avg_end_day: f64,
    pub volcano_rate: f64,
    pub wipe_rate: f64,
    pub avg_living: f64,
    pub avg_food: f64,
    pub avg_water: f64,
    pub avg_wood: f64,
    pub avg_stone: f64,
    pub avg_fort_pct: f64,
    pub avg_min_food: f64,
    pub avg_min_water: f64,
    pub samples: Vec<BalanceSample>,
}

fn demo_cast(cfg: &GameConfig, rng: &mut Rng) -> Vec<Agent> {
    let mut agents = vec![Agent::protagonist(cfg)];
    let lines = [
        BaseLine::Farmer,
        BaseLine::Lumberjack,
        BaseLine::Miner,
        BaseLine::Water,
        BaseLine::Apprentice,
        BaseLine::Medical,
        BaseLine::Wanderer,
    ];
    for (i, line) in lines.iter().enumerate() {
        let mut a = Agent::random(
            format!("c{i}"),
            format!("夥伴{i}"),
            crate::models::Gender::Male,
            cfg,
            rng,
        );
        a.job = ProfessionSlot::with_line(*line, 0);
        a.is_protagonist = false;
        agents.push(a);
    }
    agents
}

/// 單局：每日夥伴自動派工後推進一天。
pub fn run_balance_year(seed: u32, cfg: &GameConfig) -> BalanceSample {
    let mut rng = Rng::new(seed);
    let cast = demo_cast(cfg, &mut rng);
    let mut game = GameLoop::new(cast, cfg.clone(), seed);
    let mut min_food = f64::MAX;
    let mut min_water = f64::MAX;

    while !game.state.game_over {
        auto_execute_all_companions(&mut game);
        let report = game.advance_day();
        min_food = min_food.min(game.state.resources.food);
        min_water = min_water.min(game.state.resources.water);
        if report.volcano || report.loop_ended {
            break;
        }
    }

    let end_day = game.state.current_day;
    BalanceSample {
        seed,
        end_day,
        volcano: game.state.current_day >= cfg.volcano_day() || end_day >= cfg.volcano_day(),
        game_over: game.state.game_over,
        living: game.state.living_count(),
        food: game.state.resources.food,
        water: game.state.resources.water,
        wood: game.state.resources.wood,
        stone: game.state.resources.stone,
        fort_current: game.state.resources.fortification.current,
        fort_max: game.state.resources.fortification.max,
        min_food: if min_food.is_finite() { min_food } else { 0.0 },
        min_water: if min_water.is_finite() { min_water } else { 0.0 },
    }
}

pub fn run_balance_batch(seeds: u32, cfg: &GameConfig) -> BalanceReport {
    let mut samples = Vec::with_capacity(seeds as usize);
    for seed in 0..seeds {
        samples.push(run_balance_year(seed, cfg));
    }
    aggregate_balance(&samples)
}

fn aggregate_balance(samples: &[BalanceSample]) -> BalanceReport {
    let n = samples.len().max(1) as f64;
    let runs = samples.len();
    let sum_end: f64 = samples.iter().map(|s| s.end_day as f64).sum();
    let volcanoes = samples.iter().filter(|s| s.volcano).count();
    let wipes = samples
        .iter()
        .filter(|s| s.game_over && !s.volcano)
        .count();
    let avg = |f: fn(&BalanceSample) -> f64| -> f64 {
        samples.iter().map(f).sum::<f64>() / n
    };
    BalanceReport {
        runs,
        avg_end_day: sum_end / n,
        volcano_rate: volcanoes as f64 / n,
        wipe_rate: wipes as f64 / n,
        avg_living: avg(|s| s.living as f64),
        avg_food: avg(|s| s.food),
        avg_water: avg(|s| s.water),
        avg_wood: avg(|s| s.wood),
        avg_stone: avg(|s| s.stone),
        avg_fort_pct: avg(|s| {
            if s.fort_max > 0.0 {
                s.fort_current / s.fort_max * 100.0
            } else {
                0.0
            }
        }),
        avg_min_food: avg(|s| s.min_food),
        avg_min_water: avg(|s| s.min_water),
        samples: samples.to_vec(),
    }
}

pub fn format_balance_report(report: &BalanceReport) -> String {
    let mut out = String::new();
    out.push_str(&format!("批量平衡報告（{} 局）\n", report.runs));
    out.push_str(&format!(
        "  平均結束日：{:.1}  活到火山率：{:.0}%  中途全滅率：{:.0}%\n",
        report.avg_end_day,
        report.volcano_rate * 100.0,
        report.wipe_rate * 100.0
    ));
    out.push_str(&format!(
        "  結束時平均：存活 {:.1} 人｜糧 {:.0} 水 {:.0} 木 {:.0} 石 {:.0}｜工事 {:.0}%\n",
        report.avg_living,
        report.avg_food,
        report.avg_water,
        report.avg_wood,
        report.avg_stone,
        report.avg_fort_pct
    ));
    out.push_str(&format!(
        "  過程最低平均：糧 {:.1} 水 {:.1}\n",
        report.avg_min_food, report.avg_min_water
    ));
    out
}
