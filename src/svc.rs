//! Domain logic shared by the JSON API and the web UI.

use crate::db::*;
use crate::scoring::{self, Agg, Joker, JokerDef, PlayCtx, PlayKind, Recur};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use rand::seq::SliceRandom;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Debug)]
pub enum Err {
    NotFound(String),
    Bad(String),
    Conflict(String),
    Db(rusqlite::Error),
}
impl From<rusqlite::Error> for Err {
    fn from(e: rusqlite::Error) -> Self {
        Err::Db(e)
    }
}
impl std::fmt::Display for Err {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Err::NotFound(s) | Err::Bad(s) | Err::Conflict(s) => write!(f, "{s}"),
            Err::Db(e) => write!(f, "database error: {e}"),
        }
    }
}
pub type R<T> = Result<T, Err>;

fn bad<T>(s: impl Into<String>) -> R<T> {
    Err(Err::Bad(s.into()))
}
fn ds(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}
fn ts(n: NaiveDateTime) -> String {
    n.format("%Y-%m-%dT%H:%M:%S").to_string()
}
pub fn parse_date(s: &str) -> R<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| Err::Bad(format!("bad date '{s}', expected YYYY-MM-DD")))
}

// ---- body helpers (PATCH-style bodies where "absent" differs from "null")
fn opt_str(b: &Value, k: &str) -> R<Option<String>> {
    match b.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => bad(format!("'{k}' must be a string")),
    }
}
fn opt_date(b: &Value, k: &str) -> R<Option<String>> {
    match opt_str(b, k)? {
        Some(s) => Ok(Some(ds(parse_date(&s)?))),
        None => Ok(None),
    }
}
fn opt_i64(b: &Value, k: &str) -> R<Option<i64>> {
    match b.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => Ok(n.as_i64()),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        Some(Value::String(s)) => s.parse().map(Some).map_err(|_| Err::Bad(format!("'{k}' must be a number"))),
        Some(_) => bad(format!("'{k}' must be a number")),
    }
}
fn opt_f64(b: &Value, k: &str) -> R<Option<f64>> {
    match b.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => Ok(n.as_f64()),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        Some(Value::String(s)) => s.parse().map(Some).map_err(|_| Err::Bad(format!("'{k}' must be a number"))),
        Some(_) => bad(format!("'{k}' must be a number")),
    }
}
fn has(b: &Value, k: &str) -> bool {
    b.get(k).is_some()
}

// ================================================================ areas

pub fn area_id(conn: &Connection, v: Option<&Value>) -> R<Option<i64>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        Some(Value::Number(n)) => {
            let id = n.as_i64().unwrap_or(-1);
            conn.query_row("SELECT id FROM areas WHERE id=?1", [id], |r| r.get(0))
                .map(Some)
                .map_err(|_| Err::NotFound(format!("no area with id {id}")))
        }
        Some(Value::String(s)) => {
            if let Ok(id) = conn.query_row("SELECT id FROM areas WHERE name=?1", [s], |r| r.get::<_, i64>(0)) {
                return Ok(Some(id));
            }
            let names: Vec<String> = query_json(conn, "SELECT name FROM areas WHERE archived=0", &[])?
                .iter()
                .map(|r| r["name"].as_str().unwrap_or("").to_string())
                .collect();
            bad(format!("unknown area '{s}'. Existing areas: {}", names.join(", ")))
        }
        _ => bad("area must be a name or id"),
    }
}

pub fn list_areas(conn: &Connection) -> R<Value> {
    Ok(json!(query_json(conn, "SELECT * FROM areas WHERE archived=0 ORDER BY id", &[])?))
}

pub fn create_area(conn: &Connection, b: &Value) -> R<Value> {
    let name = opt_str(b, "name")?.ok_or(Err::Bad("name required".into()))?;
    let target = opt_f64(b, "weekly_target")?.unwrap_or(100.0);
    let color = opt_str(b, "color")?.unwrap_or_else(|| "#8a8a8a".into());
    conn.execute("INSERT INTO areas(name,weekly_target,color) VALUES(?1,?2,?3)", params![name, target, color])
        .map_err(|_| Err::Conflict(format!("area '{name}' already exists")))?;
    Ok(json!({"id": conn.last_insert_rowid(), "name": name}))
}

pub fn patch_area(conn: &Connection, id: i64, b: &Value) -> R<Value> {
    if let Some(n) = opt_str(b, "name")? {
        conn.execute("UPDATE areas SET name=?1 WHERE id=?2", params![n, id])?;
    }
    if let Some(t) = opt_f64(b, "weekly_target")? {
        conn.execute("UPDATE areas SET weekly_target=?1 WHERE id=?2", params![t, id])?;
    }
    if let Some(c) = opt_str(b, "color")? {
        conn.execute("UPDATE areas SET color=?1 WHERE id=?2", params![c, id])?;
    }
    if let Some(a) = b.get("archived").and_then(|v| v.as_bool()) {
        conn.execute("UPDATE areas SET archived=?1 WHERE id=?2", params![a as i64, id])?;
    }
    query_one_json(conn, "SELECT * FROM areas WHERE id=?1", &[&id])?.ok_or(Err::NotFound("area not found".into()))
}

// ================================================================ tasks

const TASK_SQL: &str = "SELECT t.*, a.name AS area,
   (SELECT COUNT(*) FROM tasks c WHERE c.parent_id=t.id AND c.status='queued') AS open_children,
   (SELECT COUNT(*) FROM tasks c WHERE c.parent_id=t.id AND c.status!='dropped') AS children
   FROM tasks t LEFT JOIN areas a ON a.id=t.area_id";

fn log_event(conn: &Connection, task: i64, now: NaiveDateTime, kind: &str, detail: impl Into<String>) -> R<()> {
    conn.execute(
        "INSERT INTO task_events(task_id,at,kind,detail) VALUES(?1,?2,?3,?4)",
        params![task, ts(now), kind, detail.into()],
    )?;
    Ok(())
}

fn next_rank(conn: &Connection) -> f64 {
    conn.query_row("SELECT COALESCE(MAX(queue_rank),0)+1 FROM tasks", [], |r| r.get(0)).unwrap_or(1.0)
}

fn rank_before(conn: &Connection, target: i64) -> R<f64> {
    let r: f64 = conn
        .query_row("SELECT queue_rank FROM tasks WHERE id=?1", [target], |r| r.get(0))
        .map_err(|_| Err::NotFound(format!("no task {target}")))?;
    let prev: Option<f64> = conn
        .query_row("SELECT MAX(queue_rank) FROM tasks WHERE queue_rank<?1", [r], |r| r.get(0))
        .unwrap_or(None);
    Ok(prev.map_or(r - 1.0, |p| (p + r) / 2.0))
}

fn top_rank(conn: &Connection) -> f64 {
    conn.query_row("SELECT COALESCE(MIN(queue_rank),1)-1 FROM tasks", [], |r| r.get(0)).unwrap_or(0.0)
}

pub fn get_task_row(conn: &Connection, id: i64) -> R<Value> {
    query_one_json(conn, &format!("{TASK_SQL} WHERE t.id=?1"), &[&id])?
        .ok_or(Err::NotFound(format!("no task {id}")))
}

pub fn task_path(conn: &Connection, id: i64) -> Vec<String> {
    let mut path = vec![];
    let mut cur: Option<i64> = conn.query_row("SELECT parent_id FROM tasks WHERE id=?1", [id], |r| r.get(0)).unwrap_or(None);
    let mut guard = 0;
    while let Some(p) = cur {
        guard += 1;
        if guard > 50 {
            break;
        }
        match conn.query_row("SELECT title, parent_id FROM tasks WHERE id=?1", [p], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?))) {
            Ok((t, par)) => {
                path.push(t);
                cur = par;
            }
            Err(_) => break,
        }
    }
    path.reverse();
    path
}

fn is_descendant(conn: &Connection, node: i64, ancestor: i64) -> bool {
    let mut cur = Some(node);
    let mut guard = 0;
    while let Some(c) = cur {
        if c == ancestor {
            return true;
        }
        guard += 1;
        if guard > 100 {
            return true;
        }
        cur = conn.query_row("SELECT parent_id FROM tasks WHERE id=?1", [c], |r| r.get(0)).unwrap_or(None);
    }
    false
}

fn check_goal(conn: &Connection, id: i64) -> R<()> {
    conn.query_row("SELECT 1 FROM goals WHERE id=?1", [id], |_| Ok(()))
        .map_err(|_| Err::NotFound(format!("no goal {id}")))
}

fn anchor_from(b: &Value) -> R<Option<(i64, String, i64)>> {
    match b.get("anchor") {
        None | Some(Value::Null) => Ok(None),
        Some(a) => {
            let g = opt_i64(a, "goal_id")?.ok_or(Err::Bad("anchor.goal_id required".into()))?;
            let edge = opt_str(a, "edge")?.ok_or(Err::Bad("anchor.edge required (start|end)".into()))?;
            if edge != "start" && edge != "end" {
                return bad("anchor.edge must be 'start' or 'end'");
            }
            Ok(Some((g, edge, opt_i64(a, "offset_days")?.unwrap_or(0))))
        }
    }
}

/// Recompute scheduled_date of every task anchored to this goal.
pub fn reanchor(conn: &Connection, goal_id: i64) -> R<()> {
    let (s, e): (Option<String>, Option<String>) =
        conn.query_row("SELECT start_date,end_date FROM goals WHERE id=?1", [goal_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let tasks = query_json(conn, "SELECT id,anchor_edge,anchor_offset FROM tasks WHERE anchor_goal_id=?1 AND status='queued'", &[&goal_id])?;
    for t in tasks {
        let base = if t["anchor_edge"] == "start" { &s } else { &e };
        let date = match base {
            Some(d) => Some(ds(parse_date(d)? + Duration::days(t["anchor_offset"].as_i64().unwrap_or(0)))),
            None => None,
        };
        conn.execute("UPDATE tasks SET scheduled_date=?1 WHERE id=?2", params![date, t["id"].as_i64()])?;
    }
    Ok(())
}

pub fn create_task(conn: &Connection, b: &Value, now: NaiveDateTime) -> R<Value> {
    let title = opt_str(b, "title")?.ok_or(Err::Bad("title required".into()))?;
    let parent = opt_i64(b, "parent_id")?;
    if let Some(p) = parent {
        get_task_row(conn, p)?;
    }
    let effort = opt_i64(b, "effort")?.unwrap_or(2);
    if !(1..=5).contains(&effort) {
        return bad("effort must be 1-5");
    }
    let mut area = area_id(conn, b.get("area"))?;
    if area.is_none() {
        if let Some(p) = parent {
            area = conn.query_row("SELECT area_id FROM tasks WHERE id=?1", [p], |r| r.get(0)).unwrap_or(None);
        }
    }
    let mut goal = opt_i64(b, "goal_id")?;
    if goal.is_none() {
        if let Some(p) = parent {
            goal = conn.query_row("SELECT goal_id FROM tasks WHERE id=?1", [p], |r| r.get(0)).unwrap_or(None);
        }
    }
    if let Some(g) = goal {
        check_goal(conn, g)?;
    }
    let anchor = anchor_from(b)?;
    if let Some((g, _, _)) = &anchor {
        check_goal(conn, *g)?;
    }
    let rank = if let Some(bf) = opt_i64(b, "before_id")? {
        rank_before(conn, bf)?
    } else if b.get("position").and_then(|v| v.as_str()) == Some("top") {
        top_rank(conn)
    } else {
        next_rank(conn)
    };
    conn.execute(
        "INSERT INTO tasks(parent_id,title,notes,effort,area_id,goal_id,queue_rank,scheduled_date,due_date,
           anchor_goal_id,anchor_edge,anchor_offset,measure_prompt,created_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
        params![
            parent,
            title,
            opt_str(b, "notes")?.unwrap_or_default(),
            effort,
            area,
            goal,
            rank,
            opt_date(b, "scheduled_date")?,
            opt_date(b, "due_date")?,
            anchor.as_ref().map(|a| a.0),
            anchor.as_ref().map(|a| a.1.clone()),
            anchor.as_ref().map(|a| a.2).unwrap_or(0),
            b.get("measure_prompt").and_then(|v| v.as_bool()).unwrap_or(false) as i64,
            ts(now),
        ],
    )?;
    let id = conn.last_insert_rowid();
    log_event(conn, id, now, "created", &title)?;
    if let Some((g, _, _)) = anchor {
        reanchor(conn, g)?;
    }
    get_task_row(conn, id)
}

pub fn patch_task(conn: &Connection, id: i64, b: &Value, now: NaiveDateTime) -> R<Value> {
    let cur = get_task_row(conn, id)?;
    let mut changes: Vec<String> = vec![];
    if has(b, "title") {
        let t = opt_str(b, "title")?.ok_or(Err::Bad("title cannot be empty".into()))?;
        conn.execute("UPDATE tasks SET title=?1 WHERE id=?2", params![t, id])?;
        changes.push(format!("title: {} -> {}", cur["title"].as_str().unwrap_or(""), t));
    }
    if has(b, "notes") {
        conn.execute("UPDATE tasks SET notes=?1 WHERE id=?2", params![opt_str(b, "notes")?.unwrap_or_default(), id])?;
        changes.push("notes".into());
    }
    if has(b, "effort") {
        let e = opt_i64(b, "effort")?.ok_or(Err::Bad("effort must be 1-5".into()))?;
        if !(1..=5).contains(&e) {
            return bad("effort must be 1-5");
        }
        conn.execute("UPDATE tasks SET effort=?1 WHERE id=?2", params![e, id])?;
        changes.push(format!("effort -> {e}"));
    }
    if has(b, "area") {
        conn.execute("UPDATE tasks SET area_id=?1 WHERE id=?2", params![area_id(conn, b.get("area"))?, id])?;
        changes.push("area".into());
    }
    if has(b, "goal_id") {
        let g = opt_i64(b, "goal_id")?;
        if let Some(g) = g {
            check_goal(conn, g)?;
        }
        conn.execute("UPDATE tasks SET goal_id=?1 WHERE id=?2", params![g, id])?;
        changes.push("goal".into());
    }
    if has(b, "scheduled_date") {
        // an explicit date detaches any anchor
        conn.execute(
            "UPDATE tasks SET scheduled_date=?1, anchor_goal_id=NULL, anchor_edge=NULL, anchor_offset=0 WHERE id=?2",
            params![opt_date(b, "scheduled_date")?, id],
        )?;
        changes.push("scheduled_date".into());
    }
    if has(b, "due_date") {
        conn.execute("UPDATE tasks SET due_date=?1 WHERE id=?2", params![opt_date(b, "due_date")?, id])?;
        changes.push("due_date".into());
    }
    if has(b, "measure_prompt") {
        conn.execute("UPDATE tasks SET measure_prompt=?1 WHERE id=?2", params![b["measure_prompt"].as_bool().unwrap_or(false) as i64, id])?;
    }
    if has(b, "anchor") {
        match anchor_from(b)? {
            Some((g, e, o)) => {
                check_goal(conn, g)?;
                conn.execute("UPDATE tasks SET anchor_goal_id=?1, anchor_edge=?2, anchor_offset=?3 WHERE id=?4", params![g, e, o, id])?;
                reanchor(conn, g)?;
                changes.push("anchor".into());
            }
            None => {
                conn.execute("UPDATE tasks SET anchor_goal_id=NULL, anchor_edge=NULL, anchor_offset=0 WHERE id=?1", [id])?;
                changes.push("anchor removed".into());
            }
        }
    }
    if !changes.is_empty() {
        log_event(conn, id, now, "edited", changes.join("; "))?;
    }
    get_task_row(conn, id)
}

/// Reparent (and optionally position) a task; `parent` None = top level.
pub fn move_task(conn: &Connection, id: i64, parent: Option<i64>, before: Option<i64>, now: NaiveDateTime) -> R<Value> {
    get_task_row(conn, id)?;
    if let Some(p) = parent {
        get_task_row(conn, p)?;
        if is_descendant(conn, p, id) {
            return bad("cannot move a task under itself or its own subtask");
        }
    }
    if before == Some(id) {
        return bad("before_id cannot be the task itself");
    }
    conn.execute("UPDATE tasks SET parent_id=?1 WHERE id=?2", params![parent, id])?;
    if let Some(bf) = before {
        let r = rank_before(conn, bf)?;
        conn.execute("UPDATE tasks SET queue_rank=?1 WHERE id=?2", params![r, id])?;
    }
    log_event(conn, id, now, "moved", format!("parent -> {:?}", parent))?;
    get_task_row(conn, id)
}

/// Split a task into subtasks (the original stays as the parent/project).
pub fn split_task(conn: &Connection, id: i64, titles: &[String], now: NaiveDateTime) -> R<Value> {
    let t = get_task_row(conn, id)?;
    if titles.is_empty() {
        return bad("titles required");
    }
    let mut out = vec![];
    for title in titles {
        out.push(create_task(
            conn,
            &json!({"title": title, "parent_id": id, "effort": t["effort"], "area": t["area_id"], "goal_id": t["goal_id"]}),
            now,
        )?);
    }
    log_event(conn, id, now, "split", format!("{} subtasks", out.len()))?;
    Ok(json!({"parent": get_task_row(conn, id)?, "subtasks": out}))
}

fn descendants(conn: &Connection, id: i64) -> Vec<i64> {
    let mut out = vec![];
    let mut stack = vec![id];
    while let Some(c) = stack.pop() {
        if let Ok(rows) = query_json(conn, "SELECT id FROM tasks WHERE parent_id=?1", &[&c]) {
            for r in rows {
                let i = r["id"].as_i64().unwrap();
                out.push(i);
                stack.push(i);
            }
        }
    }
    out
}

/// Dropping = "plan changed". It carries no score penalty and keeps history.
pub fn drop_task(conn: &Connection, id: i64, cascade: bool, now: NaiveDateTime) -> R<Value> {
    let t = get_task_row(conn, id)?;
    if t["status"] == "done" {
        return Err(Err::Conflict("task is already done; reopen it first".into()));
    }
    let mut ids = vec![id];
    if cascade {
        ids.extend(descendants(conn, id));
    }
    for i in ids {
        conn.execute("UPDATE tasks SET status='dropped' WHERE id=?1 AND status='queued'", [i])?;
        log_event(conn, i, now, "dropped", "")?;
    }
    get_task_row(conn, id)
}

pub fn restore_task(conn: &Connection, id: i64, now: NaiveDateTime) -> R<Value> {
    let t = get_task_row(conn, id)?;
    if t["status"] != "dropped" {
        return Err(Err::Conflict("task is not dropped".into()));
    }
    conn.execute("UPDATE tasks SET status='queued' WHERE id=?1", [id])?;
    log_event(conn, id, now, "restored", "")?;
    get_task_row(conn, id)
}

pub fn get_task(conn: &Connection, id: i64) -> R<Value> {
    let mut t = get_task_row(conn, id)?;
    t["path"] = json!(task_path(conn, id));
    t["subtasks"] = json!(query_json(conn, &format!("{TASK_SQL} WHERE t.parent_id=?1 ORDER BY t.queue_rank"), &[&id])?);
    t["events"] = json!(query_json(conn, "SELECT at,kind,detail FROM task_events WHERE task_id=?1 ORDER BY id", &[&id])?);
    Ok(t)
}

pub fn list_tasks(conn: &Connection, status: Option<&str>, goal: Option<i64>, parent: Option<&str>) -> R<Value> {
    let mut sql = format!("{TASK_SQL} WHERE 1=1");
    let mut ps: Vec<Box<dyn rusqlite::ToSql>> = vec![];
    if let Some(s) = status {
        sql += " AND t.status=?";
        ps.push(Box::new(s.to_string()));
    }
    if let Some(g) = goal {
        sql += " AND t.goal_id=?";
        ps.push(Box::new(g));
    }
    match parent {
        Some("none") | Some("null") => sql += " AND t.parent_id IS NULL",
        Some(p) => {
            sql += " AND t.parent_id=?";
            ps.push(Box::new(p.parse::<i64>().map_err(|_| Err::Bad("parent must be an id or 'none'".into()))?));
        }
        None => {}
    }
    sql += " ORDER BY t.queue_rank";
    let refs: Vec<&dyn rusqlite::ToSql> = ps.iter().map(|b| b.as_ref()).collect();
    Ok(json!(query_json(conn, &sql, &refs)?))
}

/// Nested project view of everything not dropped (or including dropped).
pub fn task_tree(conn: &Connection, include_dropped: bool) -> R<Value> {
    let rows = query_json(conn, &format!("{TASK_SQL} ORDER BY t.queue_rank"), &[])?;
    let rows: Vec<Value> = rows.into_iter().filter(|r| include_dropped || r["status"] != "dropped").collect();
    fn build(rows: &[Value], parent: Option<i64>) -> Vec<Value> {
        rows.iter()
            .filter(|r| r["parent_id"].as_i64() == parent)
            .map(|r| {
                let mut r = r.clone();
                let kids = build(rows, r["id"].as_i64());
                let done = kids.iter().filter(|k| k["status"] == "done").count();
                r["progress"] = json!({"done": done, "total": kids.len()});
                r["subtasks"] = json!(kids);
                r
            })
            .collect()
    }
    Ok(json!(build(&rows, None)))
}

/// Actionable queue: ready tasks by rank first, then future-scheduled by date.
pub fn queue(conn: &Connection, today: NaiveDate, include_parents: bool) -> R<Value> {
    let t = ds(today);
    let mut rows = query_json(conn, &format!("{TASK_SQL} WHERE t.status='queued' ORDER BY t.queue_rank"), &[])?;
    if !include_parents {
        rows.retain(|r| r["open_children"].as_i64() == Some(0));
    }
    for r in rows.iter_mut() {
        let ready = r["scheduled_date"].as_str().map_or(true, |d| d <= t.as_str());
        r["ready"] = json!(ready);
        let id = r["id"].as_i64().unwrap();
        r["path"] = json!(task_path(conn, id));
        r["overdue"] = json!(r["due_date"].as_str().map_or(false, |d| d < t.as_str()));
    }
    let (mut ready, mut later): (Vec<Value>, Vec<Value>) = rows.into_iter().partition(|r| r["ready"] == true);
    later.sort_by(|a, b| a["scheduled_date"].as_str().cmp(&b["scheduled_date"].as_str()));
    ready.extend(later);
    Ok(json!(ready))
}

pub fn queue_move(conn: &Connection, id: i64, before: Option<i64>, top: bool) -> R<Value> {
    get_task_row(conn, id)?;
    let r = match (before, top) {
        (Some(b), _) => {
            if b == id {
                return bad("before_id cannot be the task itself");
            }
            rank_before(conn, b)?
        }
        (None, true) => top_rank(conn),
        (None, false) => next_rank(conn),
    };
    conn.execute("UPDATE tasks SET queue_rank=?1 WHERE id=?2", params![r, id])?;
    get_task_row(conn, id)
}

pub fn queue_reorder(conn: &Connection, ids: &[i64]) -> R<Value> {
    let base = top_rank(conn) - ids.len() as f64;
    for (i, id) in ids.iter().enumerate() {
        get_task_row(conn, *id)?;
        conn.execute("UPDATE tasks SET queue_rank=?1 WHERE id=?2", params![base + i as f64, id])?;
    }
    Ok(json!({"reordered": ids.len()}))
}

// ================================================================ hand

pub fn hand_size(conn: &Connection) -> i64 {
    kv_i64(conn, "hand_size", 5)
}

pub fn hand_tasks(conn: &Connection, today: NaiveDate) -> R<Vec<Value>> {
    let mut rows = query_json(
        conn,
        &format!("{TASK_SQL} JOIN hand h ON h.task_id=t.id WHERE h.date=?1 AND t.status!='dropped' ORDER BY (t.status='done'), t.queue_rank"),
        &[&ds(today)],
    )?;
    for r in rows.iter_mut() {
        let id = r["id"].as_i64().unwrap();
        r["path"] = json!(task_path(conn, id));
    }
    Ok(rows)
}

pub fn hand_draw(conn: &Connection, today: NaiveDate, ids: Option<Vec<i64>>, count: Option<i64>, force: bool) -> R<Value> {
    let d = ds(today);
    let held: i64 = conn.query_row(
        "SELECT COUNT(*) FROM hand h JOIN tasks t ON t.id=h.task_id WHERE h.date=?1 AND t.status='queued'",
        [&d],
        |r| r.get(0),
    )?;
    let room = (hand_size(conn) - held).max(0);
    let picks: Vec<i64> = match ids {
        Some(ids) => {
            if !force && ids.len() as i64 > room {
                return bad(format!("only {room} free hand slot(s); use force=true to overfill or return a card"));
            }
            ids
        }
        None => {
            let n = count.unwrap_or(room).min(room);
            let q = queue(conn, today, false)?;
            let in_hand: HashSet<i64> = hand_tasks(conn, today)?.iter().map(|t| t["id"].as_i64().unwrap()).collect();
            q.as_array()
                .unwrap()
                .iter()
                .filter(|t| t["ready"] == true)
                .map(|t| t["id"].as_i64().unwrap())
                .filter(|i| !in_hand.contains(i))
                .take(n.max(0) as usize)
                .collect()
        }
    };
    for id in &picks {
        let t = get_task_row(conn, *id)?;
        if t["status"] != "queued" {
            return bad(format!("task {id} is not queued"));
        }
        conn.execute("INSERT OR IGNORE INTO hand(date,task_id) VALUES(?1,?2)", params![d, id])?;
    }
    Ok(json!({"drawn": picks, "hand_size": hand_size(conn)}))
}

pub fn hand_return(conn: &Connection, today: NaiveDate, id: i64) -> R<Value> {
    conn.execute(
        "DELETE FROM hand WHERE date=?1 AND task_id=?2 AND task_id IN (SELECT id FROM tasks WHERE status='queued')",
        params![ds(today), id],
    )?;
    Ok(json!({"returned": id}))
}

// ================================================================ coins / jokers

pub fn coins(conn: &Connection) -> i64 {
    kv_i64(conn, "coins", 0)
}
fn add_coins(conn: &Connection, n: i64) -> R<()> {
    kv_set(conn, "coins", &(coins(conn) + n).to_string())?;
    Ok(())
}

pub fn owned_jokers(conn: &Connection) -> R<Vec<Joker>> {
    let rows = query_json(
        conn,
        "SELECT j.id,j.name,j.def FROM owned_jokers o JOIN jokers j ON j.id=o.joker_id ORDER BY o.slot",
        &[],
    )?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let def: JokerDef = serde_json::from_str(r["def"].as_str()?).ok()?;
            Some(Joker { id: r["id"].as_str()?.into(), name: r["name"].as_str()?.into(), def })
        })
        .collect())
}

pub fn jokers_state(conn: &Connection) -> R<Value> {
    let mut owned = query_json(
        conn,
        "SELECT o.slot,j.id,j.name,j.description,j.rarity,j.price FROM owned_jokers o JOIN jokers j ON j.id=o.joker_id ORDER BY o.slot",
        &[],
    )?;
    for o in owned.iter_mut() {
        o["sell_value"] = json!((o["price"].as_i64().unwrap_or(2) / 2).max(1));
    }
    Ok(json!({"slots": 5, "owned": owned, "coins": coins(conn),
              "catalog": query_json(conn, "SELECT id,name,description,rarity,price FROM jokers ORDER BY price,name", &[])?}))
}

pub fn jokers_reorder(conn: &Connection, order: &[String]) -> R<Value> {
    let cur: Vec<String> = owned_jokers(conn)?.into_iter().map(|j| j.id).collect();
    let mut a = cur.clone();
    let mut b = order.to_vec();
    a.sort();
    b.sort();
    if a != b {
        return bad(format!("order must be a permutation of your owned jokers: {}", cur.join(", ")));
    }
    conn.execute("DELETE FROM owned_jokers", [])?;
    for (i, id) in order.iter().enumerate() {
        conn.execute("INSERT INTO owned_jokers(slot,joker_id) VALUES(?1,?2)", params![i as i64, id])?;
    }
    jokers_state(conn)
}

fn shop_generate(conn: &Connection, today: NaiveDate, reroll: i64) -> R<()> {
    conn.execute("DELETE FROM shop", [])?;
    let pool = query_json(
        conn,
        "SELECT id,rarity FROM jokers WHERE id NOT IN (SELECT joker_id FROM owned_jokers)",
        &[],
    )?;
    let weight = |r: &Value| match r["rarity"].as_str() {
        Some("common") => 60.0,
        Some("uncommon") => 30.0,
        Some("rare") => 9.0,
        _ => 1.0,
    };
    let mut rng = rand::thread_rng();
    let picks: Vec<&Value> = pool
        .choose_multiple_weighted(&mut rng, 3.min(pool.len()), weight)
        .map(|it| it.collect())
        .unwrap_or_default();
    for (i, p) in picks.iter().enumerate() {
        conn.execute("INSERT INTO shop(slot,joker_id) VALUES(?1,?2)", params![i as i64, p["id"].as_str()])?;
    }
    kv_set(conn, "shop_date", &ds(today))?;
    kv_set(conn, "shop_rerolls", &reroll.to_string())?;
    Ok(())
}

pub fn shop_state(conn: &Connection, today: NaiveDate) -> R<Value> {
    if kv_get(conn, "shop_date").as_deref() != Some(ds(today).as_str()) {
        shop_generate(conn, today, 0)?;
    }
    let items = query_json(
        conn,
        "SELECT s.slot,s.sold,j.id,j.name,j.description,j.rarity,j.price FROM shop s JOIN jokers j ON j.id=s.joker_id ORDER BY s.slot",
        &[],
    )?;
    let rerolls = kv_i64(conn, "shop_rerolls", 0);
    Ok(json!({"coins": coins(conn), "items": items, "reroll_cost": 2 + rerolls, "jokers": jokers_state(conn)?["owned"]}))
}

pub fn shop_buy(conn: &Connection, today: NaiveDate, slot: i64) -> R<Value> {
    shop_state(conn, today)?;
    let item = query_one_json(
        conn,
        "SELECT s.sold,j.id,j.price,j.name FROM shop s JOIN jokers j ON j.id=s.joker_id WHERE s.slot=?1",
        &[&slot],
    )?
    .ok_or(Err::NotFound("no such shop slot".into()))?;
    if item["sold"].as_i64() == Some(1) {
        return Err(Err::Conflict("already bought".into()));
    }
    let owned: i64 = conn.query_row("SELECT COUNT(*) FROM owned_jokers", [], |r| r.get(0))?;
    if owned >= 5 {
        return Err(Err::Conflict("all 5 joker slots are full; sell one first".into()));
    }
    let price = item["price"].as_i64().unwrap();
    if coins(conn) < price {
        return Err(Err::Conflict(format!("costs {price} coins, you have {}", coins(conn))));
    }
    add_coins(conn, -price)?;
    conn.execute("INSERT INTO owned_jokers(slot,joker_id) VALUES(?1,?2)", params![owned, item["id"].as_str()])?;
    conn.execute("UPDATE shop SET sold=1 WHERE slot=?1", [slot])?;
    Ok(json!({"bought": item["name"], "coins": coins(conn)}))
}

pub fn shop_sell(conn: &Connection, slot: i64) -> R<Value> {
    let j = query_one_json(
        conn,
        "SELECT o.joker_id,j.price,j.name FROM owned_jokers o JOIN jokers j ON j.id=o.joker_id WHERE o.slot=?1",
        &[&slot],
    )?
    .ok_or(Err::NotFound("no joker in that slot".into()))?;
    let v = (j["price"].as_i64().unwrap() / 2).max(1);
    conn.execute("DELETE FROM owned_jokers WHERE slot=?1", [slot])?;
    // close the gap so slots stay contiguous
    let rest_all = query_json(conn, "SELECT joker_id FROM owned_jokers ORDER BY slot", &[])?;
    let ids: Vec<String> = rest_all.iter().map(|r| r["joker_id"].as_str().unwrap().to_string()).collect();
    conn.execute("DELETE FROM owned_jokers", [])?;
    for (i, id) in ids.iter().enumerate() {
        conn.execute("INSERT INTO owned_jokers(slot,joker_id) VALUES(?1,?2)", params![i as i64, id])?;
    }
    add_coins(conn, v)?;
    Ok(json!({"sold": j["name"], "refund": v, "coins": coins(conn)}))
}

pub fn shop_reroll(conn: &Connection, today: NaiveDate) -> R<Value> {
    shop_state(conn, today)?;
    let n = kv_i64(conn, "shop_rerolls", 0);
    let cost = 2 + n;
    if coins(conn) < cost {
        return Err(Err::Conflict(format!("reroll costs {cost} coins, you have {}", coins(conn))));
    }
    add_coins(conn, -cost)?;
    shop_generate(conn, today, n + 1)?;
    shop_state(conn, today)
}

// ================================================================ blinds & badges

pub fn settle_blinds(conn: &Connection, today: NaiveDate) -> R<()> {
    let settled = match kv_get(conn, "settled_through") {
        Some(s) => parse_date(&s)?,
        None => today - Duration::days(1),
    };
    let mut d = settled + Duration::days(1);
    let mut guard = 0;
    while d < today && guard < 800 {
        guard += 1;
        let beaten: bool = conn
            .query_row("SELECT beaten_at IS NOT NULL FROM blinds WHERE date=?1", [ds(d)], |r| r.get(0))
            .unwrap_or(false);
        let mut streak = kv_i64(conn, "blind_streak", 0);
        if beaten {
            streak += 1;
            if streak % 5 == 0 {
                kv_set(conn, "ante", &(kv_i64(conn, "ante", 1) + 1).to_string())?;
            }
            if streak > kv_i64(conn, "best_blind_streak", 0) {
                kv_set(conn, "best_blind_streak", &streak.to_string())?;
            }
        } else {
            streak = 0;
        }
        kv_set(conn, "blind_streak", &streak.to_string())?;
        d += Duration::days(1);
    }
    kv_set(conn, "settled_through", &ds(today - Duration::days(1)))?;
    Ok(())
}

fn ensure_blind(conn: &Connection, today: NaiveDate) -> R<Value> {
    let ante = kv_i64(conn, "ante", 1);
    conn.execute(
        "INSERT OR IGNORE INTO blinds(date,target,ante) VALUES(?1,?2,?3)",
        params![ds(today), scoring::blind_target(ante), ante],
    )?;
    Ok(query_one_json(conn, "SELECT * FROM blinds WHERE date=?1", &[&ds(today)])?.unwrap())
}

pub fn day_total(conn: &Connection, date: NaiveDate) -> i64 {
    conn.query_row("SELECT COALESCE(SUM(score),0) FROM plays WHERE date=?1", [ds(date)], |r| r.get(0)).unwrap_or(0)
}

pub fn score_today(conn: &Connection, today: NaiveDate) -> R<Value> {
    settle_blinds(conn, today)?;
    let blind = ensure_blind(conn, today)?;
    let mut plays = query_json(
        conn,
        "SELECT id,at,kind,ref_id,label,base_chips,chips,mult,score,coins,trace FROM plays WHERE date=?1 ORDER BY id",
        &[&ds(today)],
    )?;
    parse_json_cols(&mut plays, &["trace"]);
    Ok(json!({
        "date": ds(today),
        "total": day_total(conn, today),
        "blind": {"target": blind["target"], "ante": blind["ante"], "beaten": !blind["beaten_at"].is_null(),
                  "reward": scoring::blind_reward(blind["ante"].as_i64().unwrap_or(1)),
                  "streak": kv_i64(conn, "blind_streak", 0)},
        "coins": coins(conn),
        "plays": plays,
    }))
}

pub fn score_history(conn: &Connection, days: i64, today: NaiveDate) -> R<Value> {
    let from = ds(today - Duration::days(days.max(1) - 1));
    Ok(json!(query_json(
        conn,
        "SELECT p.date, SUM(p.score) AS score, COUNT(*) AS plays, b.target, (b.beaten_at IS NOT NULL) AS beaten
         FROM plays p LEFT JOIN blinds b ON b.date=p.date WHERE p.date>=?1 GROUP BY p.date ORDER BY p.date",
        &[&from]
    )?))
}

fn aggregate(conn: &Connection) -> Agg {
    let q = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
    Agg {
        best_day: q("SELECT COALESCE(MAX(s),0) FROM (SELECT SUM(score) s FROM plays GROUP BY date)"),
        best_play: q("SELECT COALESCE(MAX(score),0) FROM plays"),
        total_plays: q("SELECT COUNT(*) FROM plays"),
        blinds_beaten: q("SELECT COUNT(*) FROM blinds WHERE beaten_at IS NOT NULL"),
        ante: kv_i64(conn, "ante", 1),
        best_blind_streak: kv_i64(conn, "best_blind_streak", 0),
        best_habit_streak: kv_i64(conn, "best_habit_streak", 0),
        jokers_owned: q("SELECT COUNT(*) FROM owned_jokers"),
        goals_completed: q("SELECT COUNT(*) FROM goals WHERE status='completed'"),
    }
}

pub fn check_badges(conn: &Connection, now: NaiveDateTime) -> R<Vec<Value>> {
    let agg = aggregate(conn);
    let mut new = vec![];
    for b in scoring::BADGES {
        if (b.test)(&agg) {
            let n = conn.execute("INSERT OR IGNORE INTO badges_earned(id,at) VALUES(?1,?2)", params![b.id, ts(now)])?;
            if n > 0 {
                new.push(json!({"id": b.id, "name": b.name, "rarity": b.rarity, "description": b.desc}));
            }
        }
    }
    Ok(new)
}

pub fn badges(conn: &Connection) -> R<Value> {
    let earned = query_json(conn, "SELECT id,at FROM badges_earned", &[])?;
    let out: Vec<Value> = scoring::BADGES
        .iter()
        .map(|b| {
            let e = earned.iter().find(|e| e["id"] == b.id);
            json!({"id": b.id, "name": b.name, "rarity": b.rarity, "description": b.desc,
                   "earned": e.is_some(), "earned_at": e.map(|e| e["at"].clone())})
        })
        .collect();
    Ok(json!(out))
}

// ================================================================ plays

struct PlayInput<'a> {
    kind: PlayKind,
    ref_id: i64,
    label: &'a str,
    effort: u8,
    area: Option<i64>,
    streak: u32,
    is_subtask: bool,
    has_goal: bool,
}

fn record_play(conn: &Connection, now: NaiveDateTime, p: PlayInput) -> R<Value> {
    let today = now.date();
    settle_blinds(conn, today)?;
    ensure_blind(conn, today)?;
    let area_name: String = match p.area {
        Some(a) => conn.query_row("SELECT name FROM areas WHERE id=?1", [a], |r| r.get(0)).unwrap_or_default(),
        None => String::new(),
    };
    let nth: i64 = conn.query_row("SELECT COUNT(*) FROM plays WHERE date=?1", [ds(today)], |r| r.get(0))?;
    let ctx = PlayCtx {
        kind: p.kind,
        effort: p.effort,
        area: area_name,
        minutes: now.hour() * 60 + now.minute(),
        weekday: now.weekday().number_from_monday(),
        streak: p.streak,
        nth_today: nth as u32 + 1,
        is_subtask: p.is_subtask,
        has_goal: p.has_goal,
    };
    let res = scoring::score_play(&ctx, &owned_jokers(conn)?);
    conn.execute(
        "INSERT INTO plays(at,date,kind,ref_id,label,area_id,base_chips,chips,mult,score,coins,trace) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        params![
            ts(now),
            ds(today),
            match p.kind { PlayKind::Task => "task", PlayKind::Habit => "habit" },
            p.ref_id,
            p.label,
            p.area,
            res.base_chips,
            res.chips,
            res.mult,
            res.score,
            res.coins,
            serde_json::to_string(&res.steps).unwrap()
        ],
    )?;
    let play_id = conn.last_insert_rowid();
    add_coins(conn, res.coins)?;

    // stats: area points, plus half-points toward Focus for demanding work
    let pts = scoring::stat_points(p.kind, p.effort);
    if let Some(a) = p.area {
        conn.execute("INSERT INTO stat_events(play_id,date,area_id,amount) VALUES(?1,?2,?3,?4)", params![play_id, ds(today), a, pts])?;
    }
    if p.kind == PlayKind::Task && p.effort >= 4 {
        if let Ok(f) = conn.query_row("SELECT id FROM areas WHERE name='Focus'", [], |r| r.get::<_, i64>(0)) {
            if Some(f) != p.area {
                conn.execute("INSERT INTO stat_events(play_id,date,area_id,amount) VALUES(?1,?2,?3,?4)", params![play_id, ds(today), f, pts / 2.0])?;
            }
        }
    }

    // blind
    let total = day_total(conn, today);
    let blind = ensure_blind(conn, today)?;
    let mut blind_reward = 0;
    if blind["beaten_at"].is_null() && total >= blind["target"].as_i64().unwrap() {
        blind_reward = scoring::blind_reward(blind["ante"].as_i64().unwrap());
        conn.execute("UPDATE blinds SET beaten_at=?1, reward=?2 WHERE date=?3", params![ts(now), blind_reward, ds(today)])?;
        add_coins(conn, blind_reward)?;
    }
    let new_badges = check_badges(conn, now)?;
    let out = json!({
        "play": {"id": play_id, "label": p.label, "base_chips": res.base_chips, "chips": res.chips, "mult": res.mult,
                 "score": res.score, "coins": res.coins, "steps": res.steps},
        "day_total": total,
        "blind": {"target": blind["target"], "beaten": total >= blind["target"].as_i64().unwrap(), "just_beaten": blind_reward > 0, "reward": blind_reward},
        "new_badges": new_badges,
        "coins_total": coins(conn),
    });
    kv_set(conn, "last_play", &out.to_string())?;
    Ok(out)
}

pub fn take_last_play(conn: &Connection) -> Option<Value> {
    let v = kv_get(conn, "last_play")?;
    let _ = conn.execute("DELETE FROM kv WHERE key='last_play'", []);
    serde_json::from_str(&v).ok()
}

pub fn complete_task(conn: &Connection, id: i64, value: Option<f64>, now: NaiveDateTime) -> R<Value> {
    let t = get_task_row(conn, id)?;
    match t["status"].as_str() {
        Some("done") => return Err(Err::Conflict("task already completed".into())),
        Some("dropped") => return Err(Err::Conflict("task was dropped; restore it first".into())),
        _ => {}
    }
    let measure = t["measure_prompt"].as_i64() == Some(1) && t["goal_id"].as_i64().is_some();
    if measure && value.is_none() {
        return bad("this task records a goal measurement: pass \"value\" (e.g. your max reps)");
    }
    conn.execute("UPDATE tasks SET status='done', done_at=?1 WHERE id=?2", params![ts(now), id])?;
    log_event(conn, id, now, "completed", "")?;
    if measure {
        conn.execute(
            "INSERT INTO goal_measurements(goal_id,at,value,label,task_id) VALUES(?1,?2,?3,?4,?5)",
            params![t["goal_id"].as_i64(), ts(now), value.unwrap(), t["title"].as_str(), id],
        )?;
    }
    let mut out = record_play(
        conn,
        now,
        PlayInput {
            kind: PlayKind::Task,
            ref_id: id,
            label: t["title"].as_str().unwrap_or(""),
            effort: t["effort"].as_i64().unwrap_or(2) as u8,
            area: t["area_id"].as_i64(),
            streak: 0,
            is_subtask: !t["parent_id"].is_null(),
            has_goal: !t["goal_id"].is_null(),
        },
    )?;
    if let Some(g) = t["goal_id"].as_i64() {
        let open: i64 = conn.query_row("SELECT COUNT(*) FROM tasks WHERE goal_id=?1 AND status='queued'", [g], |r| r.get(0))?;
        if open == 0 {
            conn.execute("UPDATE goals SET status='completed' WHERE id=?1 AND status='active' AND end_date IS NOT NULL AND end_date<=?2", params![g, ds(now.date())])?;
            let more = check_badges(conn, now)?;
            if let Some(a) = out["new_badges"].as_array_mut() {
                a.extend(more);
            }
        }
    }
    Ok(out)
}

pub fn reopen_task(conn: &Connection, id: i64, now: NaiveDateTime) -> R<Value> {
    let t = get_task_row(conn, id)?;
    if t["status"] != "done" {
        return Err(Err::Conflict("task is not done".into()));
    }
    conn.execute("UPDATE tasks SET status='queued', done_at=NULL WHERE id=?1", [id])?;
    undo_plays(conn, "task", id, None)?;
    conn.execute("DELETE FROM goal_measurements WHERE task_id=?1", [id])?;
    log_event(conn, id, now, "reopened", "")?;
    get_task_row(conn, id)
}

fn undo_plays(conn: &Connection, kind: &str, ref_id: i64, date: Option<&str>) -> R<()> {
    let plays = query_json(
        conn,
        "SELECT id,coins FROM plays WHERE kind=?1 AND ref_id=?2 AND (?3 IS NULL OR date=?3)",
        &[&kind, &ref_id, &date],
    )?;
    for p in plays {
        let pid = p["id"].as_i64().unwrap();
        add_coins(conn, -p["coins"].as_i64().unwrap_or(0))?;
        conn.execute("DELETE FROM stat_events WHERE play_id=?1", [pid])?;
        conn.execute("DELETE FROM plays WHERE id=?1", [pid])?;
    }
    Ok(())
}

// ================================================================ goals

pub fn create_goal(conn: &Connection, b: &Value, now: NaiveDateTime) -> R<Value> {
    let title = opt_str(b, "title")?.ok_or(Err::Bad("title required".into()))?;
    let (s, e) = (opt_date(b, "start_date")?, opt_date(b, "end_date")?);
    if let (Some(s), Some(e)) = (&s, &e) {
        if e < s {
            return bad("end_date is before start_date");
        }
    }
    conn.execute(
        "INSERT INTO goals(title,notes,start_date,end_date,metric_name,metric_unit,target_value,area_id,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            title,
            opt_str(b, "notes")?.unwrap_or_default(),
            s,
            e,
            opt_str(b, "metric_name")?,
            opt_str(b, "metric_unit")?,
            opt_f64(b, "target_value")?,
            area_id(conn, b.get("area"))?,
            ts(now)
        ],
    )?;
    get_goal(conn, conn.last_insert_rowid(), now.date())
}

pub fn patch_goal(conn: &Connection, id: i64, b: &Value, now: NaiveDateTime) -> R<Value> {
    get_goal_row(conn, id)?;
    if has(b, "title") {
        conn.execute("UPDATE goals SET title=?1 WHERE id=?2", params![opt_str(b, "title")?, id])?;
    }
    if has(b, "notes") {
        conn.execute("UPDATE goals SET notes=?1 WHERE id=?2", params![opt_str(b, "notes")?.unwrap_or_default(), id])?;
    }
    if has(b, "start_date") {
        conn.execute("UPDATE goals SET start_date=?1 WHERE id=?2", params![opt_date(b, "start_date")?, id])?;
    }
    if has(b, "end_date") {
        conn.execute("UPDATE goals SET end_date=?1 WHERE id=?2", params![opt_date(b, "end_date")?, id])?;
    }
    if has(b, "target_value") {
        conn.execute("UPDATE goals SET target_value=?1 WHERE id=?2", params![opt_f64(b, "target_value")?, id])?;
    }
    if let Some(s) = opt_str(b, "status")? {
        if !["active", "completed", "abandoned"].contains(&s.as_str()) {
            return bad("status must be active, completed or abandoned");
        }
        conn.execute("UPDATE goals SET status=?1 WHERE id=?2", params![s, id])?;
    }
    let g = get_goal_row(conn, id)?;
    if let (Some(s), Some(e)) = (g["start_date"].as_str(), g["end_date"].as_str()) {
        if e < s {
            return bad("end_date is before start_date");
        }
    }
    reanchor(conn, id)?; // anchored tasks follow the new dates
    check_badges(conn, now)?;
    get_goal(conn, id, now.date())
}

fn get_goal_row(conn: &Connection, id: i64) -> R<Value> {
    query_one_json(
        conn,
        "SELECT g.*, a.name AS area FROM goals g LEFT JOIN areas a ON a.id=g.area_id WHERE g.id=?1",
        &[&id],
    )?
    .ok_or(Err::NotFound(format!("no goal {id}")))
}

pub fn get_goal(conn: &Connection, id: i64, today: NaiveDate) -> R<Value> {
    let mut g = get_goal_row(conn, id)?;
    g["measurements"] = json!(query_json(conn, "SELECT at,value,label,task_id FROM goal_measurements WHERE goal_id=?1 ORDER BY at", &[&id])?);
    g["tasks"] = json!(query_json(
        conn,
        &format!("{TASK_SQL} WHERE t.goal_id=?1 OR t.anchor_goal_id=?1 ORDER BY (t.scheduled_date IS NULL), t.scheduled_date, t.queue_rank"),
        &[&id]
    )?);
    g["habits"] = json!(list_habits(conn, today, Some(id))?);
    let (open, total): (i64, i64) = conn.query_row(
        "SELECT SUM(status='queued'), COUNT(*) FROM tasks WHERE (goal_id=?1 OR anchor_goal_id=?1) AND status!='dropped'",
        [id],
        |r| Ok((r.get::<_, Option<i64>>(0)?.unwrap_or(0), r.get(1)?)),
    )?;
    g["progress"] = json!({"tasks_done": total - open, "tasks_total": total});
    if let (Some(s), Some(e)) = (g["start_date"].as_str(), g["end_date"].as_str()) {
        let (s, e) = (parse_date(s)?, parse_date(e)?);
        let len = (e - s).num_days().max(1) as f64;
        g["time_elapsed_pct"] = json!((((today - s).num_days() as f64 / len) * 100.0).clamp(0.0, 100.0).round() as i64);
        g["days_left"] = json!((e - today).num_days());
    }
    Ok(g)
}

pub fn list_goals(conn: &Connection, today: NaiveDate) -> R<Value> {
    let ids = query_json(conn, "SELECT id FROM goals ORDER BY (status='active') DESC, end_date, id", &[])?;
    let mut out = vec![];
    for r in ids {
        out.push(get_goal(conn, r["id"].as_i64().unwrap(), today)?);
    }
    Ok(json!(out))
}

pub fn add_measurement(conn: &Connection, goal: i64, b: &Value, now: NaiveDateTime) -> R<Value> {
    get_goal_row(conn, goal)?;
    let v = opt_f64(b, "value")?.ok_or(Err::Bad("value required".into()))?;
    conn.execute(
        "INSERT INTO goal_measurements(goal_id,at,value,label) VALUES(?1,?2,?3,?4)",
        params![goal, ts(now), v, opt_str(b, "label")?.unwrap_or_default()],
    )?;
    get_goal(conn, goal, now.date())
}

/// One call builds the pattern "test at the start, train in between, re-test at the end".
/// Both test tasks are *anchored* to the goal's dates, so moving the goal moves them.
pub fn goal_template(conn: &Connection, b: &Value, now: NaiveDateTime) -> R<Value> {
    let title = opt_str(b, "title")?.ok_or(Err::Bad("title required".into()))?;
    let start = opt_date(b, "start_date")?.unwrap_or_else(|| ds(now.date()));
    let end = match (opt_date(b, "end_date")?, opt_i64(b, "weeks")?) {
        (Some(e), _) => e,
        (None, Some(w)) => ds(parse_date(&start)? + Duration::weeks(w)),
        _ => return bad("give end_date or weeks"),
    };
    let metric = opt_str(b, "metric_name")?.unwrap_or_else(|| "result".into());
    let mut gb = b.clone();
    gb["start_date"] = json!(start);
    gb["end_date"] = json!(end);
    gb["metric_name"] = json!(metric);
    let goal = create_goal(conn, &gb, now)?;
    let gid = goal["id"].as_i64().unwrap();
    let area = b.get("area").cloned().unwrap_or(Value::Null);
    let effort = opt_i64(b, "test_effort")?.unwrap_or(3);

    let base = create_task(conn, &json!({
        "title": opt_str(b, "baseline_title")?.unwrap_or_else(|| format!("Baseline test: {metric} ({title})")),
        "effort": effort, "area": area, "goal_id": gid, "measure_prompt": true,
        "anchor": {"goal_id": gid, "edge": "start", "offset_days": 0}}), now)?;
    let fin = create_task(conn, &json!({
        "title": opt_str(b, "final_title")?.unwrap_or_else(|| format!("Final test: {metric} ({title})")),
        "effort": effort, "area": area, "goal_id": gid, "measure_prompt": true,
        "anchor": {"goal_id": gid, "edge": "end", "offset_days": 0}}), now)?;
    let mut checkpoints = vec![];
    if let Some(cps) = b.get("checkpoints").and_then(|v| v.as_array()) {
        for cp in cps {
            checkpoints.push(create_task(conn, &json!({
                "title": cp["title"], "effort": cp.get("effort").cloned().unwrap_or(json!(effort)), "area": area, "goal_id": gid,
                "measure_prompt": cp.get("measure").cloned().unwrap_or(json!(false)),
                "anchor": {"goal_id": gid, "edge": cp.get("edge").cloned().unwrap_or(json!("start")),
                           "offset_days": cp.get("offset_days").cloned().unwrap_or(json!(0))}}), now)?);
        }
    }
    let mut habit = Value::Null;
    if let Some(h) = b.get("habit") {
        let mut h = h.clone();
        h["goal_id"] = json!(gid);
        if h.get("area").is_none() {
            h["area"] = area.clone();
        }
        habit = create_habit(conn, &h, now)?;
    }
    Ok(json!({"goal": get_goal(conn, gid, now.date())?, "baseline_task": base, "final_task": fin, "checkpoints": checkpoints, "habit": habit}))
}

// ================================================================ habits

fn recur_from_row<'a>(h: &Value, wd: &'a [u32]) -> Recur<'a> {
    match h["kind"].as_str() {
        Some("weekdays") => Recur::Weekdays(wd),
        Some("weekly_n") => Recur::WeeklyN(h["per_week"].as_i64().unwrap_or(3) as u32),
        _ => Recur::Daily,
    }
}
fn parse_weekdays(s: &str) -> Vec<u32> {
    s.split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

const HABIT_SQL: &str = "SELECT h.id,h.title,h.area_id,h.goal_id,h.kind,h.per_week,h.weekdays,h.effort,h.archived,
   COALESCE(h.starts_on,g.start_date) AS starts_on, COALESCE(h.ends_on,g.end_date) AS ends_on, a.name AS area
   FROM habits h LEFT JOIN goals g ON g.id=h.goal_id LEFT JOIN areas a ON a.id=h.area_id";

fn habit_dates(conn: &Connection, id: i64) -> R<(HashSet<NaiveDate>, HashSet<NaiveDate>)> {
    let (mut done, mut skips) = (HashSet::new(), HashSet::new());
    for r in query_json(conn, "SELECT date,kind FROM habit_logs WHERE habit_id=?1", &[&id])? {
        if let Ok(d) = parse_date(r["date"].as_str().unwrap_or("")) {
            if r["kind"] == "done" { done.insert(d); } else { skips.insert(d); }
        }
    }
    Ok((done, skips))
}

fn decorate_habit(conn: &Connection, mut h: Value, today: NaiveDate) -> R<Value> {
    let id = h["id"].as_i64().unwrap();
    let wd = parse_weekdays(h["weekdays"].as_str().unwrap_or(""));
    let r = recur_from_row(&h, &wd);
    let (done, skips) = habit_dates(conn, id)?;
    let starts = h["starts_on"].as_str().and_then(|s| parse_date(s).ok());
    let ends = h["ends_on"].as_str().and_then(|s| parse_date(s).ok());
    let active = starts.map_or(true, |s| today >= s) && ends.map_or(true, |e| today <= e) && h["archived"] == 0;
    h["streak"] = json!(scoring::streak(r, &done, &skips, starts, today));
    h["active"] = json!(active);
    h["done_today"] = json!(done.contains(&today));
    h["skipped_today"] = json!(skips.contains(&today));
    h["due_today"] = json!(active && scoring::due_today(r, &done, &skips, today));
    let ws = scoring::week_start(today);
    h["done_this_week"] = json!((0..7).filter(|i| done.contains(&(ws + Duration::days(*i)))).count());
    Ok(h)
}

pub fn list_habits(conn: &Connection, today: NaiveDate, goal: Option<i64>) -> R<Vec<Value>> {
    let rows = match goal {
        Some(g) => query_json(conn, &format!("{HABIT_SQL} WHERE h.archived=0 AND h.goal_id=?1 ORDER BY h.id"), &[&g])?,
        None => query_json(conn, &format!("{HABIT_SQL} WHERE h.archived=0 ORDER BY h.id"), &[])?,
    };
    rows.into_iter().map(|h| decorate_habit(conn, h, today)).collect()
}

pub fn get_habit(conn: &Connection, id: i64, today: NaiveDate) -> R<Value> {
    let h = query_one_json(conn, &format!("{HABIT_SQL} WHERE h.id=?1"), &[&id])?.ok_or(Err::NotFound(format!("no habit {id}")))?;
    decorate_habit(conn, h, today)
}

pub fn create_habit(conn: &Connection, b: &Value, now: NaiveDateTime) -> R<Value> {
    let title = opt_str(b, "title")?.ok_or(Err::Bad("title required".into()))?;
    let kind = opt_str(b, "kind")?.unwrap_or_else(|| "daily".into());
    if !["daily", "weekly_n", "weekdays"].contains(&kind.as_str()) {
        return bad("kind must be daily, weekly_n or weekdays");
    }
    let per_week = opt_i64(b, "per_week")?.unwrap_or(3);
    if kind == "weekly_n" && !(1..=7).contains(&per_week) {
        return bad("per_week must be 1-7");
    }
    let weekdays: String = match b.get("weekdays") {
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_i64()).map(|n| n.to_string()).collect::<Vec<_>>().join(","),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    if kind == "weekdays" && parse_weekdays(&weekdays).is_empty() {
        return bad("weekdays required for kind=weekdays, e.g. [1,3,5] (1=Mon..7=Sun)");
    }
    let goal = opt_i64(b, "goal_id")?;
    if let Some(g) = goal {
        check_goal(conn, g)?;
    }
    conn.execute(
        "INSERT INTO habits(title,area_id,goal_id,kind,per_week,weekdays,starts_on,ends_on,effort,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            title,
            area_id(conn, b.get("area"))?,
            goal,
            kind,
            per_week,
            weekdays,
            opt_date(b, "starts_on")?,
            opt_date(b, "ends_on")?,
            opt_i64(b, "effort")?.unwrap_or(1).clamp(1, 5),
            ts(now)
        ],
    )?;
    get_habit(conn, conn.last_insert_rowid(), now.date())
}

pub fn patch_habit(conn: &Connection, id: i64, b: &Value, now: NaiveDateTime) -> R<Value> {
    get_habit(conn, id, now.date())?;
    if has(b, "title") {
        conn.execute("UPDATE habits SET title=?1 WHERE id=?2", params![opt_str(b, "title")?, id])?;
    }
    if has(b, "per_week") {
        conn.execute("UPDATE habits SET per_week=?1 WHERE id=?2", params![opt_i64(b, "per_week")?.unwrap_or(3).clamp(1, 7), id])?;
    }
    if has(b, "starts_on") {
        conn.execute("UPDATE habits SET starts_on=?1 WHERE id=?2", params![opt_date(b, "starts_on")?, id])?;
    }
    if has(b, "ends_on") {
        conn.execute("UPDATE habits SET ends_on=?1 WHERE id=?2", params![opt_date(b, "ends_on")?, id])?;
    }
    if has(b, "area") {
        conn.execute("UPDATE habits SET area_id=?1 WHERE id=?2", params![area_id(conn, b.get("area"))?, id])?;
    }
    if let Some(a) = b.get("archived").and_then(|v| v.as_bool()) {
        conn.execute("UPDATE habits SET archived=?1 WHERE id=?2", params![a as i64, id])?;
    }
    get_habit(conn, id, now.date())
}

pub fn check_habit(conn: &Connection, id: i64, date: Option<NaiveDate>, now: NaiveDateTime) -> R<Value> {
    let today = now.date();
    let date = date.unwrap_or(today);
    if date > today {
        return bad("cannot check in for a future date");
    }
    let h = get_habit(conn, id, today)?;
    if conn.execute("INSERT OR IGNORE INTO habit_logs(habit_id,date,kind) VALUES(?1,?2,'done')", params![id, ds(date)])? == 0 {
        return Err(Err::Conflict("already logged for that date (undo it first)".into()));
    }
    let h2 = get_habit(conn, id, today)?;
    let streak = h2["streak"].as_i64().unwrap_or(0);
    if streak > kv_i64(conn, "best_habit_streak", 0) {
        kv_set(conn, "best_habit_streak", &streak.to_string())?;
    }
    if date != today {
        // back-filled check-ins keep the streak but are not scored
        return Ok(json!({"habit": h2, "scored": false}));
    }
    let mut out = record_play(
        conn,
        now,
        PlayInput {
            kind: PlayKind::Habit,
            ref_id: id,
            label: h["title"].as_str().unwrap_or(""),
            effort: h["effort"].as_i64().unwrap_or(1) as u8,
            area: h["area_id"].as_i64(),
            streak: streak as u32,
            is_subtask: false,
            has_goal: !h["goal_id"].is_null(),
        },
    )?;
    out["habit"] = get_habit(conn, id, today)?;
    Ok(out)
}

pub fn skip_habit(conn: &Connection, id: i64, date: Option<NaiveDate>, today: NaiveDate) -> R<Value> {
    let date = date.unwrap_or(today);
    get_habit(conn, id, today)?;
    if conn.execute("INSERT OR IGNORE INTO habit_logs(habit_id,date,kind) VALUES(?1,?2,'skip')", params![id, ds(date)])? == 0 {
        return Err(Err::Conflict("already logged for that date".into()));
    }
    get_habit(conn, id, today)
}

pub fn uncheck_habit(conn: &Connection, id: i64, date: Option<NaiveDate>, today: NaiveDate) -> R<Value> {
    let date = date.unwrap_or(today);
    let d = ds(date);
    conn.execute("DELETE FROM habit_logs WHERE habit_id=?1 AND date=?2", params![id, d])?;
    undo_plays(conn, "habit", id, Some(&d))?;
    get_habit(conn, id, today)
}

// ================================================================ stats

pub fn stats(conn: &Connection, today: NaiveDate) -> R<Value> {
    let areas = query_json(conn, "SELECT id,name,color,weekly_target FROM areas WHERE archived=0 ORDER BY id", &[])?;
    let mut out = vec![];
    for a in areas {
        let id = a["id"].as_i64().unwrap();
        let xp: f64 = conn.query_row("SELECT COALESCE(SUM(amount),0) FROM stat_events WHERE area_id=?1", [id], |r| r.get(0))?;
        let ev: Vec<(i64, f64)> = query_json(conn, "SELECT date,amount FROM stat_events WHERE area_id=?1 AND date>=?2", &[&id, &ds(today - Duration::days(60))])?
            .iter()
            .map(|r| ((today - parse_date(r["date"].as_str().unwrap()).unwrap_or(today)).num_days(), r["amount"].as_f64().unwrap_or(0.0)))
            .collect();
        let (lvl, prog, to_next) = scoring::level_for_xp(xp);
        out.push(json!({"id": id, "name": a["name"], "color": a["color"], "level": lvl, "xp": xp,
                        "level_progress": prog, "points_to_next": to_next,
                        "meter": scoring::vigor(&ev, a["weekly_target"].as_f64().unwrap_or(100.0)).round()}));
    }
    let find = |n: &str| out.iter().find(|a| a["name"].as_str().map_or(false, |x| x.eq_ignore_ascii_case(n))).cloned();
    Ok(json!({"health": find("Health"), "focus": find("Focus"), "areas": out}))
}

pub fn radar(conn: &Connection, today: NaiveDate, days: i64) -> R<Value> {
    let days = days.clamp(1, 365);
    let from = ds(today - Duration::days(days - 1));
    let areas = query_json(conn, "SELECT id,name,color,weekly_target FROM areas WHERE archived=0 ORDER BY id", &[])?;
    let mut axes = vec![];
    for a in areas {
        let id = a["id"].as_i64().unwrap();
        let pts: f64 = conn.query_row("SELECT COALESCE(SUM(amount),0) FROM stat_events WHERE area_id=?1 AND date>=?2", params![id, from], |r| r.get(0))?;
        axes.push(json!({"name": a["name"], "color": a["color"], "points": pts,
                         "value": scoring::radar_value(pts, a["weekly_target"].as_f64().unwrap_or(100.0), days).round()}));
    }
    Ok(json!({"days": days, "axes": axes}))
}

// ================================================================ today bundle

pub fn today_view(conn: &Connection, now: NaiveDateTime) -> R<Value> {
    let today = now.date();
    let score = score_today(conn, today)?;
    let habits: Vec<Value> = list_habits(conn, today, None)?.into_iter().filter(|h| h["active"] == true).collect();
    Ok(json!({
        "date": ds(today),
        "score": score,
        "hand_size": hand_size(conn),
        "hand": hand_tasks(conn, today)?,
        "habits_due": habits.iter().filter(|h| h["due_today"] == true).collect::<Vec<_>>(),
        "habits_done": habits.iter().filter(|h| h["done_today"] == true).collect::<Vec<_>>(),
        "jokers": jokers_state(conn)?["owned"],
        "stats": stats(conn, today)?,
        "queue_preview": queue(conn, today, false)?.as_array().unwrap().iter().filter(|t| t["ready"] == true).take(5).cloned().collect::<Vec<_>>(),
    }))
}

pub fn set_setting(conn: &Connection, b: &Value) -> R<Value> {
    if let Some(n) = opt_i64(b, "hand_size")? {
        if !(1..=15).contains(&n) {
            return bad("hand_size must be 1-15");
        }
        kv_set(conn, "hand_size", &n.to_string())?;
    }
    Ok(json!({"hand_size": hand_size(conn), "coins": coins(conn)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(y: i32, m: u32, d: u32, h: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, 0, 0).unwrap()
    }
    fn conn() -> Connection {
        crate::db::open_memory().unwrap()
    }
    fn give(c: &Connection, id: &str) {
        let n: i64 = c.query_row("SELECT COUNT(*) FROM owned_jokers", [], |r| r.get(0)).unwrap();
        c.execute("INSERT INTO owned_jokers(slot,joker_id) VALUES(?1,?2)", params![n, id]).unwrap();
    }

    #[test]
    fn new_tasks_queue_up_and_are_not_scheduled_today() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        for t in ["a", "b", "c"] {
            create_task(&c, &json!({"title": t}), now).unwrap();
        }
        let q = queue(&c, now.date(), false).unwrap();
        let titles: Vec<_> = q.as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap()).collect();
        assert_eq!(titles, ["a", "b", "c"]);
        assert!(q[0]["scheduled_date"].is_null());
        assert!(hand_tasks(&c, now.date()).unwrap().is_empty()); // nothing defaults to today
        queue_move(&c, 3, Some(1), false).unwrap();
        let q = queue(&c, now.date(), false).unwrap();
        assert_eq!(q[0]["title"], "c");
    }

    #[test]
    fn subtasks_replan_and_cycles() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        let p = create_task(&c, &json!({"title": "Project", "area": "Work"}), now).unwrap();
        let pid = p["id"].as_i64().unwrap();
        let s = split_task(&c, pid, &["one".into(), "two".into()], now).unwrap();
        assert_eq!(s["subtasks"][0]["area"], "Work"); // inherited
        // the queue shows leaves only
        assert_eq!(queue(&c, now.date(), false).unwrap().as_array().unwrap().len(), 2);
        // mid-task plan change: drop one, re-parent another
        drop_task(&c, 2, true, now).unwrap();
        assert_eq!(queue(&c, now.date(), false).unwrap().as_array().unwrap().len(), 1);
        assert!(move_task(&c, pid, Some(3), None, now).is_err()); // cannot move under own child
        let tree = task_tree(&c, false).unwrap();
        assert_eq!(tree[0]["subtasks"].as_array().unwrap().len(), 1);
        restore_task(&c, 2, now).unwrap();
        assert_eq!(task_tree(&c, false).unwrap()[0]["subtasks"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn pull_ups_goal_final_test_is_scheduled_and_follows_goal() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        let r = goal_template(&c, &json!({
            "title": "Pull-ups", "weeks": 6, "metric_name": "max pull-ups", "metric_unit": "reps",
            "area": "Health", "habit": {"title": "Pull-up session", "kind": "weekdays", "weekdays": [1, 3, 5]},
            "checkpoints": [{"title": "Mid test", "offset_days": 21, "measure": true}]
        }), now).unwrap();
        let g = r["goal"]["id"].as_i64().unwrap();
        assert_eq!(r["goal"]["end_date"], "2027-01-19");
        assert_eq!(r["baseline_task"]["scheduled_date"], "2026-12-08");
        assert_eq!(r["final_task"]["scheduled_date"], "2027-01-19");
        assert_eq!(r["checkpoints"][0]["scheduled_date"], "2026-12-29");
        assert_eq!(r["habit"]["ends_on"], "2027-01-19"); // habit window comes from the goal
        // the final test is not in today's queue yet, but is queued for its date
        let q = queue(&c, now.date(), false).unwrap();
        let fin = q.as_array().unwrap().iter().find(|t| t["title"].as_str().unwrap().starts_with("Final")).unwrap();
        assert_eq!(fin["ready"], false);
        // move the goal; anchored tasks follow
        patch_goal(&c, g, &json!({"end_date": "2027-02-02"}), now).unwrap();
        let t = get_task_row(&c, r["final_task"]["id"].as_i64().unwrap()).unwrap();
        assert_eq!(t["scheduled_date"], "2027-02-02");
        // completing a measured test needs a value, then records it
        let bid = r["baseline_task"]["id"].as_i64().unwrap();
        assert!(complete_task(&c, bid, None, now).is_err());
        complete_task(&c, bid, Some(6.0), now).unwrap();
        assert_eq!(get_goal(&c, g, now.date()).unwrap()["measurements"][0]["value"], 6.0);
    }

    #[test]
    fn complete_scores_with_jokers_pays_coins_and_beats_blind() {
        let c = conn();
        let now = dt(2026, 12, 8, 8); // before 09:00, Tuesday
        give(&c, "early_bird"); // +4 mult before 09:00
        give(&c, "jackpot"); // x2 on effort 5, fires after
        let t = create_task(&c, &json!({"title": "Big", "effort": 5, "area": "Health"}), now).unwrap();
        let r = complete_task(&c, t["id"].as_i64().unwrap(), None, now).unwrap();
        // 80 chips x ((1+4)*2 = 10) = 800
        assert_eq!(r["play"]["score"], 800);
        assert_eq!(r["blind"]["just_beaten"], true); // target 100
        assert!(r["play"]["coins"].as_i64().unwrap() >= 3);
        let names: Vec<_> = r["new_badges"].as_array().unwrap().iter().map(|b| b["id"].as_str().unwrap().to_string()).collect();
        assert!(names.contains(&"day_500".to_string()) && names.contains(&"blind_1".to_string()));
        // reopening refunds coins and removes the play
        let coins_before = coins(&c);
        reopen_task(&c, t["id"].as_i64().unwrap(), now).unwrap();
        assert!(coins(&c) < coins_before);
        assert_eq!(day_total(&c, now.date()), 0);
        // can't complete twice
        complete_task(&c, t["id"].as_i64().unwrap(), None, now).unwrap();
        assert!(complete_task(&c, t["id"].as_i64().unwrap(), None, now).is_err());
    }

    #[test]
    fn hand_respects_size_and_playing_frees_a_slot() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        kv_set(&c, "hand_size", "2").unwrap();
        for t in ["a", "b", "c"] {
            create_task(&c, &json!({"title": t}), now).unwrap();
        }
        let r = hand_draw(&c, now.date(), None, None, false).unwrap();
        assert_eq!(r["drawn"].as_array().unwrap().len(), 2);
        assert!(hand_draw(&c, now.date(), Some(vec![3]), None, false).is_err());
        complete_task(&c, 1, None, now).unwrap();
        assert_eq!(hand_draw(&c, now.date(), None, None, false).unwrap()["drawn"], json!([3]));
    }

    #[test]
    fn habits_streak_skip_and_scoring() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        let h = create_habit(&c, &json!({"title": "Stretch", "area": "Health"}), now).unwrap();
        let id = h["id"].as_i64().unwrap();
        for back in [3, 2] {
            check_habit(&c, id, Some(now.date() - Duration::days(back)), now).unwrap();
        }
        skip_habit(&c, id, Some(now.date() - Duration::days(1)), now.date()).unwrap();
        let r = check_habit(&c, id, None, now).unwrap();
        assert_eq!(r["habit"]["streak"], 3); // skip protects but doesn't count
        assert!(r["play"]["score"].as_i64().unwrap() > 0);
        assert!(check_habit(&c, id, None, now).is_err()); // no double check-in
        uncheck_habit(&c, id, None, now.date()).unwrap();
        assert_eq!(day_total(&c, now.date()), 0);
    }

    #[test]
    fn blind_streak_raises_ante_and_misses_are_soft() {
        let c = conn();
        give(&c, "jackpot"); // x2 on effort 5, so one task beats the blind
        // beat the blind 5 days in a row
        for day in 1..=5 {
            let now = dt(2026, 12, day, 10);
            let t = create_task(&c, &json!({"title": format!("t{day}"), "effort": 5}), now).unwrap();
            let r = complete_task(&c, t["id"].as_i64().unwrap(), None, now).unwrap();
            assert_eq!(r["blind"]["just_beaten"], true);
        }
        score_today(&c, NaiveDate::from_ymd_opt(2026, 12, 6).unwrap()).unwrap();
        assert_eq!(kv_i64(&c, "ante", 1), 2);
        // a missed day resets the streak but never lowers the ante
        score_today(&c, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()).unwrap();
        assert_eq!(kv_i64(&c, "blind_streak", 9), 0);
        assert_eq!(kv_i64(&c, "ante", 1), 2);
        assert_eq!(score_today(&c, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()).unwrap()["blind"]["target"], 150);
    }

    #[test]
    fn shop_buy_sell_and_limits() {
        let c = conn();
        let today = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let s = shop_state(&c, today).unwrap();
        assert_eq!(s["items"].as_array().unwrap().len(), 3);
        kv_set(&c, "coins", "0").unwrap();
        assert!(shop_buy(&c, today, 0).is_err()); // can't afford
        kv_set(&c, "coins", "100").unwrap();
        let before = coins(&c);
        let _ = shop_buy(&c, today, 1).unwrap();
        assert!(coins(&c) < before);
        assert!(shop_buy(&c, today, 1).is_err()); // already bought
        let sold = shop_sell(&c, 0).unwrap();
        assert!(sold["refund"].as_i64().unwrap() >= 1);
        assert_eq!(jokers_state(&c).unwrap()["owned"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn stats_and_radar_reflect_activity() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        let t = create_task(&c, &json!({"title": "Run", "effort": 5, "area": "Health"}), now).unwrap();
        complete_task(&c, t["id"].as_i64().unwrap(), None, now).unwrap();
        let s = stats(&c, now.date()).unwrap();
        assert!(s["health"]["xp"].as_f64().unwrap() >= 50.0);
        assert!(s["focus"]["xp"].as_f64().unwrap() >= 25.0); // effort 5 feeds Focus
        let r = radar(&c, now.date(), 30).unwrap();
        assert_eq!(r["axes"].as_array().unwrap().len(), 6);
    }
}
