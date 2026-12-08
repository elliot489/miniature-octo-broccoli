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
fn opt_date(q: &Q, k: &str) -> svc::R<Option<NaiveDate>> {
    q.get(k).filter(|s| !s.is_empty()).map(|s| svc::parse_date(s)).transpose()
}
fn body_date(b: &Value, k: &str) -> svc::R<Option<NaiveDate>> {
    b.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(svc::parse_date).transpose()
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
    let scope = token.and_then(|t| auth::verify_key(&db!(st), &t));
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
    ok(json!({"hand_size": svc::hand_size(&conn), "tasks": svc::hand_tasks(&conn, t)?,
              "habits_due": svc::list_habits(&conn, t, None)?.into_iter().filter(|h| h["due_today"] == true).collect::<Vec<_>>()}))
}
async fn hand_draw(State(st): State<Shared>, body: Option<Json<Value>>) -> Res {
    let b = body.map(|b| b.0).unwrap_or(json!({}));
    let ids = b.get("task_ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_i64()).collect());
    ok(tx(&st, |c| svc::hand_draw(c, today(), ids, b["count"].as_i64(), b["force"].as_bool().unwrap_or(false)))?)
}
async fn hand_return(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(tx(&st, |c| svc::hand_return(c, today(), id))?)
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

async fn habits_list(State(st): State<Shared>) -> Res {
    ok(json!(svc::list_habits(&db!(st), today(), None)?))
}
async fn habit_create(State(st): State<Shared>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::create_habit(c, &b, now()))?)
}
async fn habit_get(State(st): State<Shared>, Path(id): Path<i64>) -> Res {
    ok(svc::get_habit(&db!(st), id, today())?)
}
async fn habit_patch(State(st): State<Shared>, Path(id): Path<i64>, Json(b): Json<Value>) -> Res {
    ok(tx(&st, |c| svc::patch_habit(c, id, &b, now()))?)
}
async fn habit_check(State(st): State<Shared>, Path(id): Path<i64>, body: Option<Json<Value>>) -> Res {
    let d = body_date(&body.map(|b| b.0).unwrap_or(json!({})), "date")?;
    ok(tx(&st, |c| svc::check_habit(c, id, d, now()))?)
}
async fn habit_skip(State(st): State<Shared>, Path(id): Path<i64>, body: Option<Json<Value>>) -> Res {
    let d = body_date(&body.map(|b| b.0).unwrap_or(json!({})), "date")?;
    ok(tx(&st, |c| svc::skip_habit(c, id, d, today()))?)
}
async fn habit_uncheck(State(st): State<Shared>, Path(id): Path<i64>, Query(q): Query<Q>) -> Res {
    let d = opt_date(&q, "date")?;
    ok(tx(&st, |c| svc::uncheck_habit(c, id, d, today()))?)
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
    ("get", "/today", "Everything for today in one call: hand, habits due, score, blind, jokers, stats"),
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
    ("get", "/hand", "Today's hand and habits due"),
    ("post", "/hand/draw", "Draw from the queue (count) or pick tasks (task_ids, force)"),
    ("post", "/hand/{task_id}/return", "Return a card to the queue"),
    ("get", "/goals", "All goals with progress"),
    ("post", "/goals", "Create a goal"),
    ("post", "/goals/template", "Create goal + baseline test + final test (anchored) + optional habit and checkpoints"),
    ("get", "/goals/{id}", "Goal with tasks, habits, measurements"),
    ("patch", "/goals/{id}", "Edit goal; changing dates moves anchored tasks"),
    ("post", "/goals/{id}/measurements", "Log a measurement (value, label)"),
    ("get", "/habits", "Habits with streaks and due-today flags"),
    ("post", "/habits", "Create a habit (kind daily|weekly_n|weekdays, per_week, weekdays[], goal_id)"),
    ("get", "/habits/{id}", "One habit"),
    ("patch", "/habits/{id}", "Edit/archive a habit"),
    ("post", "/habits/{id}/check", "Check in (optional date) and score it"),
    ("post", "/habits/{id}/skip", "Skip without breaking the streak"),
    ("delete", "/habits/{id}/check", "Undo a check-in or skip (?date=)"),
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

pub fn router(st: Shared) -> Router {
    let protected = Router::new()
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
        .route("/goals", get(goals_list).post(goal_create))
        .route("/goals/template", post(goal_template))
        .route("/goals/:id", get(goal_get).patch(goal_patch))
        .route("/goals/:id/measurements", post(goal_measure))
        .route("/habits", get(habits_list).post(habit_create))
        .route("/habits/:id", get(habit_get).patch(habit_patch))
        .route("/habits/:id/check", post(habit_check).delete(habit_uncheck))
        .route("/habits/:id/skip", post(habit_skip))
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
        .route("/openapi.json", get(openapi))
        .route("/guide", get(guide))
        .layer(middleware::from_fn_with_state(st.clone(), auth_mw));
    Router::new()
        .route("/api/v1/health", get(health))
        .nest("/api/v1", protected)
        .with_state(st)
}
