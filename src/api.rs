//! JSON API under /api/v1, bearer-token authenticated.

use crate::{auth, svc, svc::Err, Shared};
use axum::{
    extract::{Path, Query, Request, State},
    http::{header, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use chrono::{Local, NaiveDate, NaiveDateTime};
use serde_json::{json, Value};
use std::collections::HashMap;

type Res = Result<Json<Value>, Err>;
type Q = HashMap<String, String>;

pub fn now() -> NaiveDateTime {
    Local::now().naive_local()
}
fn today() -> NaiveDate {
    now().date()
}

impl IntoResponse for Err {
    fn into_response(self) -> Response {
        let code = match &self {
            Err::NotFound(_) => StatusCode::NOT_FOUND,
            Err::Bad(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Err::Conflict(_) => StatusCode::CONFLICT,
            Err::Db(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (code, Json(json!({"error": self.to_string()}))).into_response()
    }
}

macro_rules! db {
    ($st:expr) => {
        $st.db.lock().unwrap()
    };
}

/// Run `f` inside a transaction so multi-step operations are all-or-nothing.
fn tx<T>(st: &Shared, f: impl FnOnce(&rusqlite::Connection) -> svc::R<T>) -> svc::R<T> {
    let conn = db!(st);
    conn.execute_batch("BEGIN IMMEDIATE")?;
    match f(&conn) {
        Ok(v) => {
            conn.execute_batch("COMMIT")?;
            Ok(v)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

fn ok(v: Value) -> Res {
    Ok(Json(v))
}
fn ids(b: &Value, k: &str) -> svc::R<Vec<i64>> {
    b.get(k)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .ok_or(Err::Bad(format!("'{k}' must be an array of ids")))
}

async fn auth_mw(State(st): State<Shared>, req: Request, next: Next) -> Response {
    let token = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.trim().to_string());
    // keys live in the real database, also for requests to the demo table
    let keys = st.keys.clone().unwrap_or_else(|| st.clone());
    let scope = token.and_then(|t| auth::verify_key(&db!(keys), &t));
    match scope {
        None => (StatusCode::UNAUTHORIZED, Json(json!({"error": "missing or invalid API key (Authorization: Bearer <key>)"}))).into_response(),
        Some(s) if s == "read" && !matches!(*req.method(), Method::GET | Method::HEAD) => {
            (StatusCode::FORBIDDEN, Json(json!({"error": "this key is read-only"}))).into_response()
        }
        Some(_) => next.run(req).await,
    }
}

// ------------------------------------------------------------------ handlers

async fn health() -> Res {
    ok(json!({"ok": true}))
}

async fn tasks_list(State(st): State<Shared>, Query(q): Query<Q>) -> Res {
    let conn = db!(st);
    if q.get("tree").map_or(false, |v| v == "1" || v == "true") {
        return ok(svc::task_tree(&conn, q.get("include_dropped").map_or(false, |v| v == "1" || v == "true"))?);
    }
    ok(svc::list_tasks(&conn, q.get("status").map(|s| s.as_str()), q.get("goal_id").and_then(|s| s.parse().ok()), q.get("parent").map(|s| s.as_str()))?)
}
async fn task_create(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::create_task(c, &b, now()))?)
}
async fn task_get(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(svc::get_task(&db!(st), id)?)
}
async fn task_patch(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::patch_task(c, id, &b, now()))?)
}
async fn task_move(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    let parent = b.get("parent_id").and_then(|v| v.as_i64());
    let before = b.get("before_id").and_then(|v| v.as_i64());
    ok(tx(&st, |c| svc::move_task(c, id, parent, before, now()))?)
}
async fn task_split(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    let titles: Vec<String> = b["titles"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
    ok(tx(&st, |c| svc::split_task(c, id, &titles, now()))?)
}
async fn task_drop(State(st): State<Shared>, Path(id): Path<i64>, Query(q): Query<Q>) -> Res {
    let cascade = q.get("cascade").map_or(true, |v| v != "0" && v != "false");
    ok(tx(&st, |c| svc::drop_task(c, id, cascade, now()))?)
}
async fn task_restore(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(tx(&st, |c| svc::restore_task(c, id, now()))?)
}
async fn task_complete(State(st): State<Shared>, Path(id): Path<i64>, body: Option<Json<Value>>) -> Res {
    let v = body.and_then(|b| b.0.get("value").and_then(|v| v.as_f64()));
    ok(tx(&st, |c| svc::complete_task(c, id, v, now()))?)
}
async fn task_reopen(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(tx(&st, |c| svc::reopen_task(c, id, now()))?)
}

async fn queue_get(State(st): State<Shared>, Query(q): Query<Q>) -> Res {
    ok(svc::queue(&db!(st), today(), q.get("include").map_or(false, |v| v == "all"))?)
}
async fn queue_move(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    let id = b["id"].as_i64().ok_or(Err::Bad("id required".into()))?;
    let top = b["position"].as_str() == Some("top");
    ok(tx(&st, |c| svc::queue_move(c, id, b["before_id"].as_i64(), top))?)
}
async fn queue_reorder(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    let v = ids(&b, "ids")?;
    ok(tx(&st, |c| svc::queue_reorder(c, &v))?)
}

async fn hand_get(State(st): State<Shared>) -> Res {
    let conn = db!(st);
    let t = today();
    ok(json!({"hand_size": svc::hand_size(&conn), "tasks": svc::hand_tasks(&conn, t)?}))
}
async fn hand_draw(State(st): State<Shared>, body: Option<Json<Value>>) -> Res {
    let b = body.map(|b| b.0).unwrap_or(json!({}));
    let ids = b.get("task_ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_i64()).collect());
    ok(tx(&st, |c| svc::hand_draw(c, today(), ids, b["count"].as_i64(), b["force"].as_bool().unwrap_or(false)))?)
}
async fn hand_return(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(tx(&st, |c| svc::hand_return(c, now(), id))?)
}
async fn returned_to_deck(State(st): State<Shared>) -> Res {
    ok(tx(&st, |c| svc::returned_to_deck(c))?)
}

async fn goals_list(State(st): State<Shared>) -> Res {
    ok(svc::list_goals(&db!(st), today())?)
}
async fn goal_create(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::create_goal(c, &b, now()))?)
}
async fn goal_template(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::goal_template(c, &b, now()))?)
}
async fn goal_get(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(svc::get_goal(&db!(st), id, today())?)
}
async fn goal_patch(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::patch_goal(c, id, &b, now()))?)
}
async fn goal_measure(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::add_measurement(c, id, &b, now()))?)
}

async fn projects_list(State(st): State<Shared>, Query(q): Query<Q>) -> Res {
    ok(svc::list_projects(&db!(st), today(), q.get("status").map(|s| s.as_str()).filter(|s| !s.is_empty() && *s != "all"))?)
}
async fn project_create(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::create_project(c, &b, now()))?)
}
async fn project_get(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(svc::get_project(&db!(st), id, today())?)
}
async fn project_patch(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::patch_project(c, id, &b, now()))?)
}
async fn project_steps(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    let steps = b.get("steps").cloned().ok_or(Err::Bad("steps required (array of titles or task bodies)".into()))?;
    let effort = b.get("effort").and_then(|v| v.as_i64());
    ok(tx(&st, |c| {
        svc::add_steps(c, id, &steps, effort, now())?;
        svc::get_project(c, id, today())
    })?)
}
async fn project_reorder(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    let v = ids(&b, "ids")?;
    ok(tx(&st, |c| svc::reorder_steps(c, id, &v, now()))?)
}

async fn areas_list(State(st): State<Shared>) -> Res {
    ok(svc::list_areas(&db!(st))?)
}
async fn area_create(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::create_area(c, &b))?)
}
async fn area_patch(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::patch_area(c, id, &b))?)
}

async fn stats_get(State(st): State<Shared>) -> Res {
    ok(svc::stats(&db!(st), today())?)
}
async fn stats_radar(State(st): State<Shared>, Query(q): Query<Q>) -> Res {
    ok(svc::radar(&db!(st), today(), q.get("days").and_then(|s| s.parse().ok()).unwrap_or(30))?)
}

async fn shop_get(State(st): State<Shared>) -> Res {
    ok(tx(&st, |c| svc::shop_state(c, today()))?)
}
async fn shop_buy(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    let slot = b["slot"].as_i64().ok_or(Err::Bad("slot required".into()))?;
    ok(tx(&st, |c| svc::shop_buy(c, today(), slot))?)
}
async fn shop_sell(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    let slot = b["slot"].as_i64().ok_or(Err::Bad("slot (joker slot) required".into()))?;
    ok(tx(&st, |c| svc::shop_sell(c, slot))?)
}
async fn shop_reroll(State(st): State<Shared>) -> Res {
    ok(tx(&st, |c| svc::shop_reroll(c, today()))?)
}
async fn pack_buy(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    let slot = b["slot"].as_i64().ok_or(Err::Bad("slot required".into()))?;
    ok(tx(&st, |c| svc::pack_buy(c, today(), slot))?)
}
async fn pack_get(State(st): State<Shared>) -> Res {
    ok(json!({"open_pack": svc::pack_state(&db!(st))?}))
}
async fn pack_choose(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    let i = b["index"].as_u64().ok_or(Err::Bad("index required".into()))? as usize;
    ok(tx(&st, |c| svc::pack_choose(c, now(), i, &b))?)
}
async fn pack_skip(State(st): State<Shared>) -> Res {
    ok(tx(&st, |c| svc::pack_skip(c))?)
}
async fn goal_checkin(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(tx(&st, |c| svc::goal_checkin(c, id, now()))?)
}
async fn goal_checkin_undo(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(tx(&st, |c| svc::goal_checkin_undo(c, id, today()))?)
}
async fn demo_deal(State(st): State<Shared>, body: Option<Json<Value>>) -> Res {
    let n = body.and_then(|b| b.0.get("count").and_then(|v| v.as_i64())).unwrap_or(12);
    ok(tx(&st, |c| svc::demo_generate(c, now(), n))?)
}
/// Wipe the demo table and start it fresh. Only the demo state has a path, so the real
/// database can never be reset this way.
async fn demo_reset(State(st): State<Shared>) -> Res {
    let path = st.demo_path.clone().ok_or(Err::Conflict("only the demo table can be reset".into()))?;
    let mut conn = db!(st);
    let fresh = rusqlite::Connection::open_in_memory()?;
    drop(std::mem::replace(&mut *conn, fresh)); // close the file before removing it
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{path}{suffix}"));
    }
    *conn = crate::db::open_demo(&path)?;
    ok(json!({"reset": true}))
}

async fn jokers_get(State(st): State<Shared>) -> Res {
    ok(svc::jokers_state(&db!(st))?)
}
async fn jokers_reorder(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    let order: Vec<String> = b["order"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
    ok(tx(&st, |c| svc::jokers_reorder(c, &order))?)
}

async fn badges_get(State(st): State<Shared>) -> Res {
    ok(svc::badges(&db!(st))?)
}
async fn score_today(State(st): State<Shared>) -> Res {
    ok(tx(&st, |c| svc::score_today(c, today()))?)
}
async fn score_history(State(st): State<Shared>, Query(q): Query<Q>) -> Res {
    ok(svc::score_history(&db!(st), q.get("days").and_then(|s| s.parse().ok()).unwrap_or(30), today())?)
}
async fn today_get(State(st): State<Shared>) -> Res {
    ok(tx(&st, |c| svc::today_view(c, now()))?)
}
async fn settings(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::set_setting(c, &b))?)
}

// ------------------------------------------------------------------ docs

/// (method, path, summary): the source for /openapi.json. Keep in step with `router`.
const ROUTES: &[(&str, &str, &str)] = &[
    ("get", "/today", "Everything for today in one call: hand, active projects, score, blind, jokers, stats"),
    ("get", "/tasks", "List tasks (?status=&goal_id=&parent=<id|none>&tree=1&include_dropped=1)"),
    ("post", "/tasks", "Create a task (title, parent_id, effort 1-5, area, goal_id, scheduled_date, due_date, anchor, measure_prompt, before_id|position=top)"),
    ("get", "/tasks/{id}", "Task with path, subtasks and edit history"),
    ("patch", "/tasks/{id}", "Edit any task field; null clears a date"),
    ("post", "/tasks/{id}/move", "Reparent and/or reposition (parent_id, before_id)"),
    ("post", "/tasks/{id}/split", "Split into subtasks (titles[])"),
    ("post", "/tasks/{id}/drop", "Drop mid-plan (no penalty); ?cascade=0 to keep subtasks"),
    ("post", "/tasks/{id}/restore", "Un-drop a task"),
    ("post", "/tasks/{id}/complete", "Complete and score it (value required if the task records a measurement)"),
    ("post", "/tasks/{id}/reopen", "Undo a completion, refunding its coins"),
    ("get", "/queue", "Ordered queue of actionable tasks (?include=all adds parent tasks)"),
    ("post", "/queue/move", "Move one task (id, before_id | position=top)"),
    ("post", "/queue/reorder", "Set the order of the given ids to the top of the queue"),
    ("get", "/hand", "Today's hand"),
    ("post", "/hand/draw", "Draw from the deck (count; force=true draws count, default 1, past the hand size) or pick tasks (task_ids, force)"),
    ("post", "/hand/{task_id}/return", "Return a card to the returned pile (out of the deck until the pile goes back)"),
    ("post", "/returned/to-deck", "Shuffle the returned pile back into the bottom of the deck"),
    ("get", "/goals", "All goals with progress"),
    ("post", "/goals", "Create a goal"),
    ("post", "/goals/template", "Create a goal with optional baseline/final tests (anchored, only for number-based goals), checkpoints and tasks"),
    ("get", "/goals/{id}", "Goal with tasks and measurements"),
    ("patch", "/goals/{id}", "Edit goal; changing dates moves anchored tasks"),
    ("post", "/goals/{id}/measurements", "Log a measurement (value, label)"),
    ("get", "/projects", "Projects with their ordered steps (?status=active|shelved|completed)"),
    ("post", "/projects", "Create a project (title, area, due_date, in_order=true, effort, steps[] of titles or task bodies)"),
    ("get", "/projects/{id}", "One project with steps and next_step"),
    ("patch", "/projects/{id}", "Edit a project; status active|shelved|completed"),
    ("post", "/projects/{id}/steps", "Append steps (steps[], effort)"),
    ("post", "/projects/{id}/steps/reorder", "Set the order of the steps (ids[])"),
    ("get", "/areas", "Areas"),
    ("post", "/areas", "Create area"),
    ("patch", "/areas/{id}", "Edit area"),
    ("get", "/stats", "Health and Focus meters plus every area's level"),
    ("get", "/stats/radar", "Spider diagram data (?days=30)"),
    ("get", "/shop", "Shop items, coins, reroll cost"),
    ("post", "/shop/buy", "Buy (slot)"),
    ("post", "/shop/sell", "Sell an owned joker (slot)"),
    ("post", "/shop/reroll", "Reroll the shop"),
    ("get", "/jokers", "Owned jokers and the catalogue"),
    ("post", "/jokers/reorder", "Reorder owned jokers (order[]); order changes scores"),
    ("get", "/badges", "All badges with earned state"),
    ("get", "/score/today", "Today's score, blind and plays"),
    ("get", "/score/history", "Daily totals (?days=30)"),
    ("post", "/settings", "Set hand_size"),
    ("post", "/shop/packs/buy", "Buy and open a booster pack (slot)"),
    ("get", "/shop/pack", "The pack being opened, if any"),
    ("post", "/shop/pack/choose", "Take a card from the open pack (index; task_id for tools, Echo and Let Go; source_id for Echo)"),
    ("post", "/shop/pack/skip", "Close the open pack, leaving the rest"),
    ("post", "/goals/{id}/checkin", "Tick off a habit goal for today (scores like a card)"),
    ("post", "/goals/{id}/checkin/undo", "Undo today's latest check-in"),
    ("post", "/demo/deal", "Demo table only (/api/v1/demo/...): deal random tasks (count) and fill the hand"),
    ("post", "/demo/reset", "Demo table only: wipe it and start fresh"),
];

async fn openapi() -> Res {
    let mut paths = serde_json::Map::new();
    for (m, p, s) in ROUTES {
        let e = paths.entry(p.to_string()).or_insert(json!({}));
        e[*m] = json!({"summary": s, "responses": {"200": {"description": "JSON"}}});
    }
    ok(json!({"openapi": "3.0.3",
        "info": {"title": "Balatro Todo", "version": "1", "description": "Lightweight spec: paths and summaries. GET /api/v1/guide has body details."},
        "servers": [{"url": "/api/v1"}],
        "components": {"securitySchemes": {"key": {"type": "http", "scheme": "bearer"}}},
        "security": [{"key": []}],
        "paths": paths}))
}

const GUIDE: &str = include_str!("../GUIDE.md");
async fn guide() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/markdown; charset=utf-8")], GUIDE)
}

/// The real table lives at /api/v1. The demo table is the same API at /api/v1/demo, backed by
/// its own database where money is limitless, plus /deal and /reset. Both use the real API keys.
pub fn router(st: Shared, demo: Shared) -> Router {
    let demo_api = routes(demo.clone())
        .route("/deal", post(demo_deal))
        .route("/reset", post(demo_reset))
        .layer(middleware::from_fn_with_state(demo.clone(), auth_mw))
        .with_state(demo);
    let real_api = routes(st.clone()).layer(middleware::from_fn_with_state(st.clone(), auth_mw)).with_state(st);
    Router::new()
        .route("/api/v1/health", get(health))
        .nest("/api/v1/demo", demo_api)
        .nest("/api/v1", real_api)
}

fn routes(_st: Shared) -> Router<Shared> {
    Router::new()
        .route("/today", get(today_get))
        .route("/tasks", get(tasks_list).post(task_create))
        .route("/tasks/:id", get(task_get).patch(task_patch))
        .route("/tasks/:id/move", post(task_move))
        .route("/tasks/:id/split", post(task_split))
        .route("/tasks/:id/drop", post(task_drop))
        .route("/tasks/:id/restore", post(task_restore))
        .route("/tasks/:id/complete", post(task_complete))
        .route("/tasks/:id/reopen", post(task_reopen))
        .route("/queue", get(queue_get))
        .route("/queue/move", post(queue_move))
        .route("/queue/reorder", post(queue_reorder))
        .route("/hand", get(hand_get))
        .route("/hand/draw", post(hand_draw))
        .route("/hand/:id/return", post(hand_return))
        .route("/returned/to-deck", post(returned_to_deck))
        .route("/goals", get(goals_list).post(goal_create))
        .route("/goals/template", post(goal_template))
        .route("/goals/:id", get(goal_get).patch(goal_patch))
        .route("/goals/:id/measurements", post(goal_measure))
        .route("/projects", get(projects_list).post(project_create))
        .route("/projects/:id", get(project_get).patch(project_patch))
        .route("/projects/:id/steps", post(project_steps))
        .route("/projects/:id/steps/reorder", post(project_reorder))
        .route("/areas", get(areas_list).post(area_create))
        .route("/areas/:id", patch(area_patch))
        .route("/stats", get(stats_get))
        .route("/stats/radar", get(stats_radar))
        .route("/shop", get(shop_get))
        .route("/shop/buy", post(shop_buy))
        .route("/shop/sell", post(shop_sell))
        .route("/shop/reroll", post(shop_reroll))
        .route("/jokers", get(jokers_get))
        .route("/jokers/reorder", post(jokers_reorder))
        .route("/badges", get(badges_get))
        .route("/score/today", get(score_today))
        .route("/score/history", get(score_history))
        .route("/settings", post(settings))
        .route("/shop/packs/buy", post(pack_buy))
        .route("/shop/pack", get(pack_get))
        .route("/shop/pack/choose", post(pack_choose))
        .route("/shop/pack/skip", post(pack_skip))
        .route("/goals/:id/checkin", post(goal_checkin))
        .route("/goals/:id/checkin/undo", post(goal_checkin_undo))
        .route("/openapi.json", get(openapi))
        .route("/guide", get(guide))
}
