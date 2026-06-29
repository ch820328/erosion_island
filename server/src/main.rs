//! Erosion Island 後端伺服器（axum + tokio）。
//! REST 控制遊戲推進，WebSocket 即時推播 DayReport，對應 docs/03_api_schema.md。

#![recursion_limit = "256"]

use std::sync::{Arc, Mutex};

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::{broadcast, Mutex as AsyncMutex};
use tower_http::cors::CorsLayer;

use erosion_island::config::GameConfig;
use erosion_island::game::GameLoop;
use erosion_island::persist;
use erosion_island::facilities::FacilityKind;
use erosion_island::items::CampItem;
use erosion_island::shop::ShopItemKind;
use erosion_island::models::Agent;
use erosion_island::models::PlayerAction;

#[derive(Clone)]
struct AppState {
    game: Arc<Mutex<GameLoop>>,
    last_omens: Arc<Mutex<Vec<String>>>,
    tx: broadcast::Sender<String>,
    /// 推進一天排隊，避免連點並發改寫狀態。
    tick_gate: Arc<AsyncMutex<()>>,
    /// 本次啟動是否自磁碟還原存檔。
    restored_from_save: bool,
}

fn default_cast() -> Vec<Agent> {
    let cfg = GameConfig::load();
    vec![Agent::protagonist(&cfg)]
}

fn new_game(seed: u32) -> GameLoop {
    GameLoop::new(default_cast(), GameConfig::load(), seed)
}

fn init_game() -> (GameLoop, Vec<String>, bool) {
    if let Some((game, omens)) = persist::try_load_game() {
        return (game, omens, true);
    }
    tracing::info!("無存檔，開始新局");
    (new_game(42), Vec::new(), false)
}

fn persist_app(st: &AppState) {
    let game = st.game.lock().unwrap();
    let omens = st.last_omens.lock().unwrap();
    let path = persist::save_path();
    if let Err(e) = persist::save(&path, &game, &omens) {
        tracing::warn!("存檔失敗 {}: {}", path.display(), e);
    }
}

#[tokio::main]
async fn main() {
    if dotenvy::from_path("../.env").is_err() {
        let _ = dotenvy::dotenv();
    }
    tracing_subscriber::fmt().with_target(false).init();

    let (tx, _rx) = broadcast::channel::<String>(256);
    let (game, omens, restored) = init_game();
    let state = AppState {
        game: Arc::new(Mutex::new(game)),
        last_omens: Arc::new(Mutex::new(omens)),
        tx,
        tick_gate: Arc::new(AsyncMutex::new(())),
        restored_from_save: restored,
    };

    let app = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/state", get(get_state))
        .route("/api/new", post(post_new))
        .route("/api/tick", post(post_tick))
        .route("/api/consult", post(post_consult))
        .route("/api/command", post(post_command))
        .route("/api/build-facility", post(post_build_facility))
        .route("/api/purchase-shop", post(post_purchase_shop))
        .route("/api/upgrade-fort", post(post_upgrade_fort))
        .route("/api/repair-fort", post(post_repair_fort))
        .route("/api/use-item", post(post_use_item))
        .route("/api/exile", post(post_exile))
        .route("/api/heal", post(post_heal))
        .route("/ws", get(ws_handler))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20889);
    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    tracing::info!("🌋 Erosion Island server 啟動於 http://{addr}");
    axum::serve(listener, app).await.unwrap();
}

/// 玩家可見的遊戲快照（不含隱藏天災排程）。
fn snapshot(game: &GameLoop, last_omens: &[String], restored: bool) -> serde_json::Value {
    json!({
        "currentDay": game.state.current_day,
        "totalDays": game.config.total_days(),
        "loopIndex": game.state.loop_index,
        "gameOver": game.state.game_over,
        "livingCount": game.state.living_count(),
        "maxSurvivors": game.config.character.max_survivors,
        "statCapsByTier": game.config.character.stat_caps_by_tier,
        "statCap": game.config.character.max_stat_cap(),
        "agentCount": game.state.agents.len(),
        "saveMeta": {
            "autoSave": true,
            "restored": restored,
            "path": persist::save_path().to_string_lossy(),
        },
        "resources": game.state.resources,
        "inventory": game.state.inventory,
        "campUpgrades": game.state.camp_upgrades,
        "facilities": game.state.facilities,
        "mineShafts": game.state.mine_shafts,
        "exploration": game.state.exploration,
        "passiveRates": game.state.passive_rates,
        "passiveBreakdown": game.state.passive_breakdown(&game.config),
        "dailyDelta": game.state.daily_resource_delta(&game.config),
        "dailyHerbDelta": game.state.daily_herb_delta(&game.config),
        "herbHealCost": game.config.healing.herb_heal_cost,
        "herbHealAmount": game.config.healing.herb_heal_amount,
        "facilityCosts": {
            "reservoir": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::Reservoir),
            "mine_shaft": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::MineShaft),
            "sawmill": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::Sawmill),
            "farm": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::Farm),
            "greenhouse": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::Greenhouse),
            "food_boost": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::FoodBoost),
            "water_boost": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::WaterBoost),
            "wood_boost": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::WoodBoost),
            "stone_boost": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::StoneBoost),
            "herb_boost": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::HerbBoost),
        },
        "facilityBuildable": {
            "reservoir": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::Reservoir),
            "mine_shaft": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::MineShaft),
            "sawmill": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::Sawmill),
            "farm": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::Farm),
            "greenhouse": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::Greenhouse),
            "food_boost": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::FoodBoost),
            "water_boost": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::WaterBoost),
            "wood_boost": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::WoodBoost),
            "stone_boost": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::StoneBoost),
            "herb_boost": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::HerbBoost),
        },
        "shopCosts": {
            "meditation_orb": erosion_island::shop::shop_item_cost(&game.state, &game.config, ShopItemKind::MeditationOrb),
            "recovery_orb": erosion_island::shop::shop_item_cost(&game.state, &game.config, ShopItemKind::RecoveryOrb),
            "stability_orb": erosion_island::shop::shop_item_cost(&game.state, &game.config, ShopItemKind::StabilityOrb),
            "str_crystal": erosion_island::shop::shop_item_cost(&game.state, &game.config, ShopItemKind::StrCrystal),
            "agi_crystal": erosion_island::shop::shop_item_cost(&game.state, &game.config, ShopItemKind::AgiCrystal),
            "wis_crystal": erosion_island::shop::shop_item_cost(&game.state, &game.config, ShopItemKind::WisCrystal),
            "sta_crystal": erosion_island::shop::shop_item_cost(&game.state, &game.config, ShopItemKind::StaCrystal),
            "luk_crystal": erosion_island::shop::shop_item_cost(&game.state, &game.config, ShopItemKind::LukCrystal),
        },
        "fortUpgradeCost": {
            "food": erosion_island::fort_upgrade_unit_cost(&game.config, game.state.resources.fortification.level),
            "water": erosion_island::fort_upgrade_unit_cost(&game.config, game.state.resources.fortification.level),
            "wood": erosion_island::fort_upgrade_unit_cost(&game.config, game.state.resources.fortification.level),
            "stone": erosion_island::fort_upgrade_unit_cost(&game.config, game.state.resources.fortification.level),
        },
        "fortRepairCost": {
            "wood": erosion_island::fort_repair_unit(&game.config, game.state.resources.fortification.level),
            "stone": erosion_island::fort_repair_unit(&game.config, game.state.resources.fortification.level),
            "gain": erosion_island::fort_repair_unit(&game.config, game.state.resources.fortification.level),
        },
        "weather": game.state.weather,
        "professionRules": {
            "spawnNone": game.config.profession.spawn_none,
            "spawnTier0": game.config.profession.spawn_tier0,
            "spawnTierHigh": game.config.profession.spawn_tier1 + game.config.profession.spawn_tier2,
            "selfDiscoverChance": game.config.profession.self_discover_chance,
            "gradeUpChancePerTier": game.config.profession.grade_up_chance_per_tier,
            "gradeUpChance": game.config.profession.grade_up_chance_per_tier,
            "tierUpChancePerTier": game.config.profession.tier_up_chance_per_tier,
            "promoteChance": game.config.profession.grade_up_chance_per_tier,
            "tierBaseChance": game.config.profession.tier_base_chance,
            "tierChancePer10Actions": game.config.profession.tier_chance_per_10_actions,
            "tierPityCount": game.config.profession.tier_pity_count,
            "tierPityCounts": game.config.profession.tier_pity_counts,
            "gradePityCounts": game.config.profession.grade_pity_counts,
            "maxTier": game.config.profession.max_tier,
            "protagonistMaxGrade": game.config.profession.protagonist_max_grade,
        },
        "omens": last_omens,
        "agents": game
            .state
            .agents
            .iter()
            .map(|a| erosion_island::models::agent_client_value(a, &game.state, &game.config))
            .collect::<Vec<_>>(),
    })
}

async fn get_state(State(st): State<AppState>) -> impl IntoResponse {
    let game = st.game.lock().unwrap();
    let omens = st.last_omens.lock().unwrap();
    Json(snapshot(&game, &omens, st.restored_from_save))
}

#[derive(Deserialize)]
struct NewReq {
    seed: Option<u32>,
}

async fn post_new(State(st): State<AppState>, Json(req): Json<NewReq>) -> impl IntoResponse {
    let seed = req.seed.unwrap_or(42);
    {
        let mut game = st.game.lock().unwrap();
        *game = new_game(seed);
        let mut omens = st.last_omens.lock().unwrap();
        omens.clear();
    }
    persist_app(&st);
    let game = st.game.lock().unwrap();
    let omens = st.last_omens.lock().unwrap();
    Json(snapshot(&game, &omens, st.restored_from_save))
}

async fn post_tick(State(st): State<AppState>) -> impl IntoResponse {
    let st = st.clone();
    tokio::spawn(async move {
        let _guard = st.tick_gate.lock().await;
        let (report, auto_results) = {
            let mut game = st.game.lock().unwrap();
            let report = game.advance_day();
            let mut omens = st.last_omens.lock().unwrap();
            *omens = report.omens.clone();
            let auto_results = if !report.loop_ended && !game.state.game_over {
                erosion_island::auto_action::auto_execute_all_companions(&mut game)
            } else {
                vec![]
            };
            (report, auto_results)
        };
        if let Ok(payload) = serde_json::to_string(&json!({ "type": "day:report", "data": report })) {
            let _ = st.tx.send(payload);
        }
        let had_auto = !auto_results.is_empty();
        for result in auto_results {
            push_result(&st, result);
        }
        if !had_auto {
            let snap = {
                let game = st.game.lock().unwrap();
                let omens = st.last_omens.lock().unwrap();
                json!({ "type": "snapshot", "data": snapshot(&game, &omens, st.restored_from_save) })
            };
            send_ws(&st, snap);
            persist_app(&st);
        }
    });
    Json(json!({ "ok": true }))
}

fn send_ws(st: &AppState, value: serde_json::Value) {
    if let Ok(s) = serde_json::to_string(&value) {
        let _ = st.tx.send(s);
    }
}

#[derive(Deserialize)]
struct ConsultReq {
    #[serde(rename = "agentId")]
    agent_id: String,
}

/// 職業前兆解鎖：指派某 AI 研判當前前兆（規則層裁決，非 LLM）。
async fn post_consult(State(st): State<AppState>, Json(req): Json<ConsultReq>) -> impl IntoResponse {
    let text = {
        let mut game = st.game.lock().unwrap();
        game.consult(&req.agent_id)
    };
    send_ws(
        &st,
        json!({ "type": "chat:message", "data": { "name": "研判", "text": text } }),
    );
    Json(json!({ "text": text })).into_response()
}

#[derive(Deserialize)]
struct CommandReq {
    #[serde(rename = "agentId")]
    agent_id: String,
    action: String,
}

/// 指派夥伴執行當日行動（採集、建造、探索等）。
async fn post_command(State(st): State<AppState>, Json(req): Json<CommandReq>) -> impl IntoResponse {
    let action = match req.action.as_str() {
        "gather" => PlayerAction::Gather,
        "chop_wood" => PlayerAction::ChopWood,
        "build" => PlayerAction::Build,
        "explore" => PlayerAction::Explore,
        "mine" => PlayerAction::Mine,
        "draw_water" => PlayerAction::DrawWater,
        "herbalism" => PlayerAction::Herbalism,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "未知行動類型" })),
            )
                .into_response();
        }
    };

    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_command(&req.agent_id, action)
    };

    push_result(&st, result.clone());
    Json(result).into_response()
}

fn push_result(st: &AppState, result: erosion_island::resources::CommandResult) {
    send_ws(
        st,
        json!({
            "type": "command:result",
            "data": result,
        }),
    );
    let snap = {
        let game = st.game.lock().unwrap();
        let omens = st.last_omens.lock().unwrap();
        json!({ "type": "snapshot", "data": snapshot(&game, &omens, st.restored_from_save) })
    };
    send_ws(st, snap);
    persist_app(st);
}

#[derive(Deserialize)]
struct BuildFacilityReq {
    #[serde(rename = "agentId")]
    agent_id: String,
    facility: String,
}

async fn post_build_facility(
    State(st): State<AppState>,
    Json(req): Json<BuildFacilityReq>,
) -> impl IntoResponse {
    let kind = match req.facility.as_str() {
        "reservoir" => FacilityKind::Reservoir,
        "mine_shaft" => FacilityKind::MineShaft,
        "sawmill" => FacilityKind::Sawmill,
        "farm" => FacilityKind::Farm,
        "greenhouse" => FacilityKind::Greenhouse,
        "food_boost" => FacilityKind::FoodBoost,
        "water_boost" => FacilityKind::WaterBoost,
        "wood_boost" => FacilityKind::WoodBoost,
        "stone_boost" => FacilityKind::StoneBoost,
        "herb_boost" => FacilityKind::HerbBoost,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "未知設施類型" })),
            )
                .into_response();
        }
    };
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_build_facility(&req.agent_id, kind)
    };
    push_result(&st, result.clone());
    Json(result).into_response()
}

#[derive(Deserialize)]
struct PurchaseShopReq {
    item: String,
}

async fn post_purchase_shop(
    State(st): State<AppState>,
    Json(req): Json<PurchaseShopReq>,
) -> impl IntoResponse {
    let kind = match req.item.as_str() {
        "meditation_orb" => ShopItemKind::MeditationOrb,
        "recovery_orb" => ShopItemKind::RecoveryOrb,
        "stability_orb" => ShopItemKind::StabilityOrb,
        "str_crystal" => ShopItemKind::StrCrystal,
        "agi_crystal" => ShopItemKind::AgiCrystal,
        "wis_crystal" => ShopItemKind::WisCrystal,
        "sta_crystal" => ShopItemKind::StaCrystal,
        "luk_crystal" => ShopItemKind::LukCrystal,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "未知商店道具" })),
            )
                .into_response();
        }
    };
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_purchase_shop(kind)
    };
    push_result(&st, result.clone());
    Json(result).into_response()
}

async fn post_upgrade_fort(State(st): State<AppState>) -> impl IntoResponse {
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_upgrade_fort()
    };
    push_result(&st, result.clone());
    Json(result).into_response()
}

async fn post_repair_fort(State(st): State<AppState>) -> impl IntoResponse {
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_repair_fort()
    };
    push_result(&st, result.clone());
    Json(result).into_response()
}

#[derive(Deserialize)]
struct UseItemReq {
    item: CampItem,
    #[serde(rename = "targetId")]
    target_id: Option<String>,
}

async fn post_use_item(State(st): State<AppState>, Json(req): Json<UseItemReq>) -> impl IntoResponse {
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_use_item(req.item, req.target_id.as_deref())
    };
    push_result(&st, result.clone());
    Json(result).into_response()
}

#[derive(Deserialize)]
struct ExileReq {
    #[serde(rename = "agentId")]
    agent_id: String,
}

async fn post_exile(State(st): State<AppState>, Json(req): Json<ExileReq>) -> impl IntoResponse {
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_exile(&req.agent_id)
    };
    push_result(&st, result.clone());
    Json(result).into_response()
}

async fn post_heal(State(st): State<AppState>, Json(req): Json<ExileReq>) -> impl IntoResponse {
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_heal(&req.agent_id)
    };
    push_result(&st, result.clone());
    Json(result).into_response()
}

async fn ws_handler(ws: WebSocketUpgrade, State(st): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, st))
}

async fn handle_socket(mut socket: WebSocket, st: AppState) {
    let mut rx = st.tx.subscribe();
    // 連線時先送一次目前快照（先在同步區塊取出字串，釋放鎖後再 await）。
    let initial = {
        let game = st.game.lock().unwrap();
        let omens = st.last_omens.lock().unwrap();
        let snap = json!({ "type": "snapshot", "data": snapshot(&game, &omens, st.restored_from_save) });
        serde_json::to_string(&snap).ok()
    };
    if let Some(s) = initial {
        let _ = socket.send(Message::Text(s)).await;
    }
    while let Ok(msg) = rx.recv().await {
        if socket.send(Message::Text(msg)).await.is_err() {
            break;
        }
    }
}
