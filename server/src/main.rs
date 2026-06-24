//! Erosion Island 後端伺服器（axum + tokio）。
//! REST 控制遊戲推進，WebSocket 即時推播 DayReport，對應 docs/03_api_schema.md。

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
use tokio::sync::{broadcast, mpsc, Mutex as AsyncMutex};
use tower_http::cors::CorsLayer;

use erosion_island::config::GameConfig;
use erosion_island::game::GameLoop;
use erosion_island::facilities::FacilityKind;
use erosion_island::items::CampItem;
use erosion_island::models::Agent;
use erosion_island::models::PlayerAction;
use erosion_island::narrative::{NarrativeContext, Narrator};
use erosion_island::social::RelationshipMatrix;

#[derive(Clone)]
struct AppState {
    game: Arc<Mutex<GameLoop>>,
    rel: Arc<Mutex<RelationshipMatrix>>,
    narrator: Arc<Narrator>,
    last_omens: Arc<Mutex<Vec<String>>>,
    tx: broadcast::Sender<String>,
    /// 推進一天排隊，避免連點並發改寫狀態。
    tick_gate: Arc<AsyncMutex<()>>,
}

fn default_cast() -> Vec<Agent> {
    let cfg = GameConfig::load();
    vec![Agent::protagonist(&cfg)]
}

fn new_game(seed: u32) -> GameLoop {
    GameLoop::new(default_cast(), GameConfig::load(), seed)
}

#[tokio::main]
async fn main() {
    if dotenvy::from_path("../.env").is_err() {
        let _ = dotenvy::dotenv();
    }
    tracing_subscriber::fmt().with_target(false).init();

    let (tx, _rx) = broadcast::channel::<String>(256);
    let state = AppState {
        game: Arc::new(Mutex::new(new_game(42))),
        rel: Arc::new(Mutex::new(RelationshipMatrix::new())),
        narrator: Arc::new(Narrator::from_env()),
        last_omens: Arc::new(Mutex::new(Vec::new())),
        tx,
        tick_gate: Arc::new(AsyncMutex::new(())),
    };

    let app = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/state", get(get_state))
        .route("/api/new", post(post_new))
        .route("/api/tick", post(post_tick))
        .route("/api/talk", post(post_talk))
        .route("/api/consult", post(post_consult))
        .route("/api/command", post(post_command))
        .route("/api/heal", post(post_heal))
        .route("/api/build-facility", post(post_build_facility))
        .route("/api/life-skill/upgrade", post(post_upgrade_medical))
        .route("/api/use-item", post(post_use_item))
        .route("/api/exile", post(post_exile))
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
fn snapshot(game: &GameLoop, last_omens: &[String]) -> serde_json::Value {
    json!({
        "currentDay": game.state.current_day,
        "totalDays": game.config.total_days(),
        "loopIndex": game.state.loop_index,
        "gameOver": game.state.game_over,
        "livingCount": game.state.living_count(),
        "maxSurvivors": game.config.character.max_survivors,
        "agentCount": game.state.agents.len(),
        "resources": game.state.resources,
        "inventory": game.state.inventory,
        "facilities": game.state.facilities,
        "mineShafts": game.state.mine_shafts,
        "exploration": game.state.exploration,
        "lifeSkills": {
            "medicalUpgrade": game.state.life_skills.medical_upgrade,
            "medicalMax": game.state.medical_skill_max(),
            "medicalEffective": game.state.medical_skill_effective(),
        },
        "passiveRates": game.state.passive_rates,
        "passiveBreakdown": game.state.passive_breakdown(&game.config),
        "dailyDelta": game.state.daily_resource_delta(&game.config),
        "dailyHerbDelta": game.state.daily_herb_delta(&game.config),
        "facilityCosts": {
            "reservoir": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::Reservoir),
            "mine_shaft": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::MineShaft),
            "sawmill": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::Sawmill),
            "farm": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::Farm),
            "greenhouse": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::Greenhouse),
            "tcm_clinic": erosion_island::facilities::facility_build_cost(&game.state, &game.config, erosion_island::facilities::FacilityKind::TcmClinic),
        },
        "facilityBuildable": {
            "reservoir": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::Reservoir),
            "mine_shaft": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::MineShaft),
            "sawmill": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::Sawmill),
            "farm": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::Farm),
            "greenhouse": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::Greenhouse),
            "tcm_clinic": erosion_island::facilities::facility_buildable(&game.state, erosion_island::facilities::FacilityKind::TcmClinic),
        },
        "weather": game.state.weather,
        "professionRules": {
            "jobDiscoveryChance": game.config.profession.job_discovery_chance,
            "promoteChance": game.config.profession.promote_chance,
            "tierBaseChance": game.config.profession.tier_base_chance,
            "tierChancePer10Actions": game.config.profession.tier_chance_per_10_actions,
            "tierPityCount": game.config.profession.tier_pity_count,
            "maxTier": game.config.profession.max_tier,
            "protagonistMaxGrade": game.config.profession.protagonist_max_grade,
        },
        "omens": last_omens,
        "agents": game
            .state
            .agents
            .iter()
            .map(erosion_island::models::agent_client_value)
            .collect::<Vec<_>>(),
    })
}

async fn get_state(State(st): State<AppState>) -> impl IntoResponse {
    let game = st.game.lock().unwrap();
    let omens = st.last_omens.lock().unwrap();
    Json(snapshot(&game, &omens))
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
        *st.rel.lock().unwrap() = RelationshipMatrix::new();
    }
    let game = st.game.lock().unwrap();
    let omens = st.last_omens.lock().unwrap();
    Json(snapshot(&game, &omens))
}

async fn post_tick(State(st): State<AppState>) -> impl IntoResponse {
    let st = st.clone();
    tokio::spawn(async move {
        let _guard = st.tick_gate.lock().await;
        run_morning_briefing(&st).await;
        let report = {
            let mut game = st.game.lock().unwrap();
            let report = game.advance_day();
            let mut omens = st.last_omens.lock().unwrap();
            *omens = report.omens.clone();
            report
        };
        if let Ok(payload) = serde_json::to_string(&json!({ "type": "day:report", "data": report })) {
            let _ = st.tx.send(payload);
        }
        let snap = {
            let game = st.game.lock().unwrap();
            let omens = st.last_omens.lock().unwrap();
            json!({ "type": "snapshot", "data": snapshot(&game, &omens) })
        };
        send_ws(&st, snap);
    });
    Json(json!({ "ok": true }))
}

/// 朝會：挑選部分存活 AI 依序串流發言（推進一天前自動觸發）。
async fn run_morning_briefing(st: &AppState) {
    let ids = {
        let mut game = st.game.lock().unwrap();
        game.briefing_speaker_ids()
    };
    if ids.is_empty() {
        return;
    }

    let names: Vec<String> = {
        let game = st.game.lock().unwrap();
        ids.iter()
            .filter_map(|id| {
                game.state
                    .agents
                    .iter()
                    .find(|a| a.id == *id)
                    .map(|a| a.name.clone())
            })
            .collect()
    };
    send_ws(
        st,
        json!({
            "type": "chat:message",
            "data": {
                "name": "",
                "text": format!("── 朝會發言：{} ──", names.join("、")),
                "banner": "day"
            }
        }),
    );

    for id in ids {
        if let Some(ctx) = build_ctx(st, &id) {
            stream_utterance(st, &ctx, Utterance::Briefing).await;
        }
    }
}

/// 取出某 AI 的敘事 context（同步區塊內完成、釋放鎖後再 await）。
fn build_ctx(st: &AppState, agent_id: &str) -> Option<NarrativeContext> {
    let game = st.game.lock().unwrap();
    let rel = st.rel.lock().unwrap();
    let omens = st.last_omens.lock().unwrap();
    let agent = game.state.agents.iter().find(|a| a.id == agent_id)?;
    let name_of = |id: &str| {
        game.state
            .agents
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let rels = rel.summary_for(&agent.id, &name_of);
    Some(NarrativeContext::from_agent(agent, rels, omens.clone()))
}

fn send_ws(st: &AppState, value: serde_json::Value) {
    if let Ok(s) = serde_json::to_string(&value) {
        let _ = st.tx.send(s);
    }
}

enum Utterance {
    Briefing,
    Talk(String),
}

/// 串流單一 AI 的發言：送出 chat:start → 多個 chat:token → chat:end。回傳完整文字。
async fn stream_utterance(st: &AppState, ctx: &NarrativeContext, kind: Utterance) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    send_ws(
        st,
        json!({ "type": "chat:start", "data": { "id": id, "name": ctx.name } }),
    );

    let (mtx, mut mrx) = mpsc::unbounded_channel::<String>();
    let tx = st.tx.clone();
    let id_fwd = id.clone();
    let forwarder = tokio::spawn(async move {
        while let Some(token) = mrx.recv().await {
            if let Ok(s) =
                serde_json::to_string(&json!({ "type": "chat:token", "data": { "id": id_fwd, "token": token } }))
            {
                let _ = tx.send(s);
            }
        }
    });

    let full = match kind {
        Utterance::Briefing => st.narrator.stream_briefing(ctx, mtx).await,
        Utterance::Talk(prompt) => st.narrator.stream_talk(ctx, &prompt, mtx).await,
    };
    let _ = forwarder.await;

    send_ws(st, json!({ "type": "chat:end", "data": { "id": id } }));
    full
}

#[derive(Deserialize)]
struct TalkReq {
    #[serde(rename = "agentId")]
    agent_id: String,
    prompt: String,
}

async fn post_talk(State(st): State<AppState>, Json(req): Json<TalkReq>) -> impl IntoResponse {
    let Some(ctx) = build_ctx(&st, &req.agent_id) else {
        return (StatusCode::NOT_FOUND, "找不到該夥伴").into_response();
    };
    let text = stream_utterance(&st, &ctx, Utterance::Talk(req.prompt)).await;
    Json(json!({ "name": ctx.name, "text": text })).into_response()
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
        "hunt" => PlayerAction::Hunt,
        "chop_wood" => PlayerAction::ChopWood,
        "build" => PlayerAction::Build,
        "rest" => PlayerAction::Rest,
        "explore" => PlayerAction::Explore,
        "mine" => PlayerAction::Mine,
        "carry_water" => PlayerAction::CarryWater,
        "draw_water" => PlayerAction::DrawWater,
        "intel" => PlayerAction::Intel,
        "repair" => PlayerAction::Repair,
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

#[derive(Deserialize)]
struct HealReq {
    #[serde(rename = "doctorId")]
    doctor_id: String,
    #[serde(rename = "targetId")]
    target_id: String,
}

async fn post_heal(State(st): State<AppState>, Json(req): Json<HealReq>) -> impl IntoResponse {
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_heal(&req.doctor_id, &req.target_id)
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
        json!({ "type": "snapshot", "data": snapshot(&game, &omens) })
    };
    send_ws(st, snap);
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
        "tcm_clinic" => FacilityKind::TcmClinic,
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

async fn post_upgrade_medical(State(st): State<AppState>) -> impl IntoResponse {
    let result = {
        let mut game = st.game.lock().unwrap();
        game.issue_upgrade_medical()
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

async fn ws_handler(ws: WebSocketUpgrade, State(st): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, st))
}

async fn handle_socket(mut socket: WebSocket, st: AppState) {
    let mut rx = st.tx.subscribe();
    // 連線時先送一次目前快照（先在同步區塊取出字串，釋放鎖後再 await）。
    let initial = {
        let game = st.game.lock().unwrap();
        let omens = st.last_omens.lock().unwrap();
        let snap = json!({ "type": "snapshot", "data": snapshot(&game, &omens) });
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
