//! Domain logic shared by the JSON API and the web UI.

use crate::db::*;
use crate::scoring::{self, Agg, CardMods, Joker, JokerDef, PlayCtx};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use rand::seq::SliceRandom;
use rand::Rng;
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

const TASK_SQL: &str = "SELECT t.*, a.name AS area, pj.title AS project,
   (SELECT COUNT(*) FROM tasks c WHERE c.parent_id=t.id AND c.status='queued') AS open_children,
   (SELECT COUNT(*) FROM tasks c WHERE c.parent_id=t.id AND c.status!='dropped') AS children
   FROM tasks t LEFT JOIN areas a ON a.id=t.area_id LEFT JOIN projects pj ON pj.id=t.project_id";

/// Steps that wait their turn: in an in-order project, every open step after the first,
/// and every step of a project that is not active.
const LOCKED_STEP: &str = "(t.project_id IS NOT NULL AND (
     EXISTS(SELECT 1 FROM projects p WHERE p.id=t.project_id AND p.status!='active')
  OR EXISTS(SELECT 1 FROM projects p JOIN tasks s ON s.project_id=p.id
            WHERE p.id=t.project_id AND p.in_order=1 AND s.status='queued' AND s.id!=t.id
              AND (s.step_rank<t.step_rank OR (s.step_rank=t.step_rank AND s.id<t.id)))))";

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
    // the root task's project, if any, heads the path
    let root = conn
        .query_row(
            "SELECT p.title FROM tasks t JOIN projects p ON p.id=t.project_id WHERE t.id=?1",
            [path_root_id(conn, id).unwrap_or(id)],
            |r| r.get::<_, String>(0),
        )
        .ok();
    if let Some(p) = root {
        path.insert(0, p);
    }
    path
}

fn path_root_id(conn: &Connection, id: i64) -> Option<i64> {
    let mut cur = id;
    for _ in 0..50 {
        match conn.query_row("SELECT parent_id FROM tasks WHERE id=?1", [cur], |r| r.get::<_, Option<i64>>(0)) {
            Ok(Some(p)) => cur = p,
            Ok(None) => return Some(cur),
            Err(_) => return None,
        }
    }
    Some(cur)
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
    let project = opt_i64(b, "project_id")?;
    if let Some(p) = project {
        if parent.is_some() {
            return bad("a project step cannot also have a parent task");
        }
        get_project_row(conn, p)?;
    }
    let mut area = area_id(conn, b.get("area"))?;
    if area.is_none() {
        if let Some(p) = parent {
            area = conn.query_row("SELECT area_id FROM tasks WHERE id=?1", [p], |r| r.get(0)).unwrap_or(None);
        }
        if let Some(p) = project {
            area = conn.query_row("SELECT area_id FROM projects WHERE id=?1", [p], |r| r.get(0)).unwrap_or(None);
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
    let sets = opt_i64(b, "sets")?.unwrap_or(1);
    if !(1..=20).contains(&sets) {
        return bad("sets must be 1-20");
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
    conn.execute("UPDATE tasks SET sets_total=?1 WHERE id=?2", params![sets, id])?;
    if has(b, "enhancement") || has(b, "edition") {
        set_wrappers(conn, id, b)?;
    }
    if let Some(p) = project {
        let step: f64 = conn.query_row("SELECT COALESCE(MAX(step_rank),0)+1 FROM tasks WHERE project_id=?1", [p], |r| r.get(0))?;
        conn.execute("UPDATE tasks SET project_id=?1, step_rank=?2 WHERE id=?3", params![p, step, id])?;
        // adding a step reopens a cleared project
        conn.execute("UPDATE projects SET status='active', completed_at=NULL WHERE id=?1 AND status='completed'", [p])?;
    }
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
            "UPDATE tasks SET scheduled_date=?1, dealt_on=NULL, anchor_goal_id=NULL, anchor_edge=NULL, anchor_offset=0 WHERE id=?2",
            params![opt_date(b, "scheduled_date")?, id],
        )?;
        // moved to a later day: it leaves today's hand and waits for its day
        if let Some(d) = opt_date(b, "scheduled_date")? {
            if d > ds(now.date()) {
                conn.execute("DELETE FROM hand WHERE date=?1 AND task_id=?2", params![ds(now.date()), id])?;
            }
        }
        changes.push("scheduled_date".into());
    }
    if has(b, "due_date") {
        conn.execute("UPDATE tasks SET due_date=?1 WHERE id=?2", params![opt_date(b, "due_date")?, id])?;
        changes.push("due_date".into());
    }
    if has(b, "sets") {
        let n = opt_i64(b, "sets")?.unwrap_or(1);
        if !(1..=20).contains(&n) {
            return bad("sets must be 1-20");
        }
        conn.execute("UPDATE tasks SET sets_total=?1, sets_done=MIN(sets_done, ?1 - 1) WHERE id=?2", params![n, id])?;
        if n == 1 {
            conn.execute("UPDATE tasks SET enhancement=NULL WHERE id=?1 AND enhancement='steel'", [id])?;
        }
        changes.push(format!("sets -> {n}"));
    }
    if has(b, "enhancement") || has(b, "edition") {
        set_wrappers(conn, id, b)?;
        changes.push("wrapper".into());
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
    if let Some(p) = t["project_id"].as_i64() {
        // dropping the last open step closes the project, without the clear bonus
        if open_steps(conn, p)? == 0 && done_steps(conn, p)? > 0 {
            conn.execute("UPDATE projects SET status='completed', completed_at=?1 WHERE id=?2 AND status='active'", params![ts(now), p])?;
        }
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

/// Nested view of every task outside projects (projects have their own view).
pub fn task_tree(conn: &Connection, include_dropped: bool) -> R<Value> {
    let rows = query_json(conn, &format!("{TASK_SQL} ORDER BY t.queue_rank"), &[])?;
    let rows: Vec<Value> = rows
        .into_iter()
        .filter(|r| (include_dropped || r["status"] != "dropped") && r["project_id"].is_null())
        .collect();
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
    let mut rows = query_json(conn, &format!("{TASK_SQL} WHERE t.status='queued' AND NOT {LOCKED_STEP} ORDER BY t.queue_rank"), &[])?;
    if !include_parents {
        rows.retain(|r| r["open_children"].as_i64() == Some(0));
    }
    for r in rows.iter_mut() {
        let ready = r["scheduled_date"].as_str().map_or(true, |d| d <= t.as_str());
        r["ready"] = json!(ready);
        let id = r["id"].as_i64().unwrap();
        r["path"] = json!(task_path(conn, id));
        r["overdue"] = json!(r["due_date"].as_str().map_or(false, |d| d < t.as_str()));
        r["returned"] = json!(!r["returned_at"].is_null());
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
        "SELECT COUNT(*) FROM hand h JOIN tasks t ON t.id=h.task_id WHERE h.date=?1 AND t.status='queued' AND COALESCE(t.edition,'')!='ghost'",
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
            // From the deck: up to the free slots, or, forced, exactly `count` (one by default)
            // however full the hand is.
            let n = if force { count.unwrap_or(1) } else { count.unwrap_or(room).min(room) };
            let q = queue(conn, today, false)?;
            let in_hand: HashSet<i64> = hand_tasks(conn, today)?.iter().map(|t| t["id"].as_i64().unwrap()).collect();
            q.as_array()
                .unwrap()
                .iter()
                .filter(|t| t["ready"] == true && t["returned"] == false)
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
        conn.execute("UPDATE tasks SET returned_at=NULL WHERE id=?1", [id])?;
    }
    Ok(json!({"drawn": picks, "hand_size": hand_size(conn)}))
}

/// Cards that can be drawn from the deck: ready, not in today's hand, not in the returned pile.
/// Tasks scheduled for a later day stay out of the deck until their day.
pub fn deck(conn: &Connection, today: NaiveDate) -> R<Vec<Value>> {
    let in_hand: HashSet<i64> = hand_tasks(conn, today)?.iter().map(|t| t["id"].as_i64().unwrap()).collect();
    Ok(queue(conn, today, false)?
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["ready"] == true && t["returned"] == false && !in_hand.contains(&t["id"].as_i64().unwrap()))
        .cloned()
        .collect())
}

/// Deal every task scheduled for today (or an earlier day and still open) into today's hand,
/// whatever the hand size. Each task is dealt once a day, so a card the player returns stays out.
pub fn deal_scheduled(conn: &Connection, today: NaiveDate) -> R<Vec<i64>> {
    let t = ds(today);
    let ids: Vec<i64> = deck(conn, today)?
        .iter()
        .filter(|r| r["scheduled_date"].as_str().map_or(false, |d| d <= t.as_str()))
        .filter(|r| r["dealt_on"].as_str() != Some(t.as_str()))
        .map(|r| r["id"].as_i64().unwrap())
        .collect();
    for id in &ids {
        conn.execute("INSERT OR IGNORE INTO hand(date,task_id) VALUES(?1,?2)", params![t, id])?;
        conn.execute("UPDATE tasks SET dealt_on=?1 WHERE id=?2", params![t, id])?;
    }
    Ok(ids)
}

/// Cards waiting in the returned pile, oldest first.
pub fn returned_pile(conn: &Connection) -> R<Vec<Value>> {
    Ok(query_json(conn, &format!("{TASK_SQL} WHERE t.status='queued' AND t.returned_at IS NOT NULL ORDER BY t.returned_at, t.id"), &[])?)
}

/// Shuffle the returned pile back into the deck, at the bottom, in the order the cards came back.
pub fn returned_to_deck(conn: &Connection) -> R<Value> {
    let ids: Vec<i64> = returned_pile(conn)?.iter().map(|t| t["id"].as_i64().unwrap()).collect();
    for id in &ids {
        conn.execute("UPDATE tasks SET returned_at=NULL, queue_rank=?1 WHERE id=?2", params![next_rank(conn), id])?;
    }
    conn.execute("UPDATE tasks SET returned_at=NULL WHERE returned_at IS NOT NULL", [])?;
    Ok(json!({"returned_to_deck": ids}))
}

pub fn hand_return(conn: &Connection, now: NaiveDateTime, id: i64) -> R<Value> {
    let today = now.date();
    let n = conn.execute(
        "DELETE FROM hand WHERE date=?1 AND task_id=?2 AND task_id IN (SELECT id FROM tasks WHERE status='queued')",
        params![ds(today), id],
    )?;
    if n > 0 {
        // into the returned pile, out of the deck until the pile goes back
        conn.execute("UPDATE tasks SET returned_at=?1 WHERE id=?2", params![ts(now), id])?;
    }
    Ok(json!({"returned": id}))
}

// ================================================================ coins / jokers

/// Demo databases have limitless money: the balance shows as this and never moves.
pub const DEMO_COINS: i64 = 999_999;

pub fn is_demo(conn: &Connection) -> bool {
    kv_get(conn, "demo").as_deref() == Some("1")
}

pub fn coins(conn: &Connection) -> i64 {
    if is_demo(conn) {
        return DEMO_COINS;
    }
    kv_i64(conn, "coins", 0)
}
fn add_coins(conn: &Connection, n: i64) -> R<()> {
    if is_demo(conn) {
        return Ok(());
    }
    kv_set(conn, "coins", &(coins(conn) + n).max(0).to_string())?;
    Ok(())
}

pub fn owned_jokers(conn: &Connection) -> R<Vec<Joker>> {
    let rows = query_json(
        conn,
        "SELECT j.id,j.name,j.def,o.edition FROM owned_jokers o JOIN jokers j ON j.id=o.joker_id ORDER BY o.slot",
        &[],
    )?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let def: JokerDef = serde_json::from_str(r["def"].as_str()?).ok()?;
            Some(Joker { id: r["id"].as_str()?.into(), name: r["name"].as_str()?.into(), def, edition: r["edition"].as_str().map(String::from) })
        })
        .collect())
}

pub fn jokers_state(conn: &Connection) -> R<Value> {
    let mut owned = query_json(
        conn,
        "SELECT o.slot,j.id,j.name,j.description,j.rarity,j.price,o.edition FROM owned_jokers o JOIN jokers j ON j.id=o.joker_id ORDER BY o.slot",
        &[],
    )?;
    for o in owned.iter_mut() {
        let price = o["price"].as_i64().unwrap_or(2) + edition_price(o["edition"].as_str());
        o["sell_value"] = json!((price / 2).max(1));
    }
    Ok(json!({"slots": joker_slots(conn), "owned": owned, "coins": coins(conn),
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
    let eds: Vec<(String, Option<String>)> = conn
        .prepare("SELECT joker_id, edition FROM owned_jokers")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    conn.execute("DELETE FROM owned_jokers", [])?;
    for (i, id) in order.iter().enumerate() {
        let e = eds.iter().find(|(j, _)| j == id).and_then(|(_, e)| e.clone());
        conn.execute("INSERT INTO owned_jokers(slot,joker_id,edition) VALUES(?1,?2,?3)", params![i as i64, id, e])?;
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
        conn.execute("INSERT INTO shop(slot,joker_id,edition) VALUES(?1,?2,?3)", params![i as i64, p["id"].as_str(), roll_edition(&mut rng)])?;
    }
    generate_packs(conn, &mut rng)?;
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
        "SELECT s.slot,s.sold,j.id,j.name,j.description,j.rarity,j.price,s.edition FROM shop s JOIN jokers j ON j.id=s.joker_id ORDER BY s.slot",
        &[],
    )?;
    let items: Vec<Value> = items
        .into_iter()
        .map(|mut it| {
            it["price"] = json!(it["price"].as_i64().unwrap_or(0) + edition_price(it["edition"].as_str()));
            it
        })
        .collect();
    let rerolls = kv_i64(conn, "shop_rerolls", 0);
    Ok(json!({"coins": coins(conn), "items": items, "reroll_cost": 2 + rerolls, "jokers": jokers_state(conn)?["owned"],
              "slots": joker_slots(conn), "packs": query_json(conn, "SELECT slot,kind,size,price,sold FROM shop_packs ORDER BY slot", &[])?,
              "open_pack": pack_state(conn)?, "demo": is_demo(conn)}))
}

pub fn shop_buy(conn: &Connection, today: NaiveDate, slot: i64) -> R<Value> {
    shop_state(conn, today)?;
    let item = query_one_json(
        conn,
        "SELECT s.sold,j.id,j.price,j.name,s.edition FROM shop s JOIN jokers j ON j.id=s.joker_id WHERE s.slot=?1",
        &[&slot],
    )?
    .ok_or(Err::NotFound("no such shop slot".into()))?;
    if item["sold"].as_i64() == Some(1) {
        return Err(Err::Conflict("already bought".into()));
    }
    let edition = item["edition"].as_str().map(String::from);
    check_joker_room(conn, edition.as_deref())?;
    let price = item["price"].as_i64().unwrap() + edition_price(edition.as_deref());
    if coins(conn) < price {
        return Err(Err::Conflict(format!("costs {price} coins, you have {}", coins(conn))));
    }
    add_coins(conn, -price)?;
    add_joker(conn, item["id"].as_str().unwrap(), edition.as_deref())?;
    conn.execute("UPDATE shop SET sold=1 WHERE slot=?1", [slot])?;
    Ok(json!({"bought": item["name"], "coins": coins(conn)}))
}

pub fn shop_sell(conn: &Connection, slot: i64) -> R<Value> {
    let j = query_one_json(
        conn,
        "SELECT o.joker_id,j.price,j.name,o.edition FROM owned_jokers o JOIN jokers j ON j.id=o.joker_id WHERE o.slot=?1",
        &[&slot],
    )?
    .ok_or(Err::NotFound("no joker in that slot".into()))?;
    let v = ((j["price"].as_i64().unwrap() + edition_price(j["edition"].as_str())) / 2).max(1);
    conn.execute("DELETE FROM owned_jokers WHERE slot=?1", [slot])?;
    compact_jokers(conn)?;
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
            if kv_get(conn, "double_shift_date").as_deref() == Some(ds(d).as_str()) {
                add_coins(conn, -5)?;
            }
        }
        if kv_get(conn, "double_shift_date").as_deref() == Some(ds(d).as_str()) {
            conn.execute("DELETE FROM kv WHERE key IN ('double_shift_date','double_shift_left')", [])?;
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
        projects_completed: q("SELECT COUNT(*) FROM projects WHERE status='completed'"),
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
    kind: &'a str,
    card: CardMods,
    ref_id: i64,
    label: &'a str,
    effort: u8,
    area: Option<i64>,
    is_subtask: bool,
    has_goal: bool,
    in_project: bool,
    final_step: bool,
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
    let mut card = p.card;
    card.area_level = match p.area {
        Some(a) => conn.query_row("SELECT level FROM areas WHERE id=?1", [a], |r| r.get::<_, i64>(0)).unwrap_or(0).max(0) as u32,
        None => 0,
    };
    card.blind_streak = kv_i64(conn, "blind_streak", 0).max(0) as u32;
    let ds_left = if kv_get(conn, "double_shift_date").as_deref() == Some(ds(today).as_str()) { kv_i64(conn, "double_shift_left", 0) } else { 0 };
    if ds_left > 0 {
        card.double_shift = true;
        kv_set(conn, "double_shift_left", &(ds_left - 1).to_string())?;
    }
    if card.enhancement.as_deref() == Some("lucky") {
        let mut rng = rand::thread_rng();
        card.lucky_mult = rng.gen_ratio(1, 4);
        card.lucky_coin = rng.gen_ratio(1, 8);
    }
    let ctx = PlayCtx {
        card,
        effort: p.effort,
        area: area_name,
        minutes: now.hour() * 60 + now.minute(),
        weekday: now.weekday().number_from_monday(),
        nth_today: nth as u32 + 1,
        is_subtask: p.is_subtask,
        has_goal: p.has_goal,
        in_project: p.in_project,
        final_step: p.final_step,
        blinds_beaten: conn.query_row("SELECT COUNT(*) FROM blinds WHERE beaten_at IS NOT NULL", [], |r| r.get::<_, i64>(0)).unwrap_or(0).max(0) as u32,
    };
    let res = scoring::score_play(&ctx, &owned_jokers(conn)?);
    conn.execute(
        "INSERT INTO plays(at,date,kind,ref_id,label,area_id,base_chips,chips,mult,score,coins,trace) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        params![
            ts(now),
            ds(today),
            p.kind,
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
    let pts = scoring::stat_points(p.effort);
    if let Some(a) = p.area {
        conn.execute("INSERT INTO stat_events(play_id,date,area_id,amount) VALUES(?1,?2,?3,?4)", params![play_id, ds(today), a, pts])?;
    }
    if p.effort >= 4 {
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
    let sets_total = t["sets_total"].as_i64().unwrap_or(1).max(1);
    let set_no = t["sets_done"].as_i64().unwrap_or(0) + 1;
    let last_set = set_no >= sets_total;
    let enhancement = t["enhancement"].as_str().map(String::from);
    let overdue = t["due_date"].as_str().map_or(false, |d| d < ds(now.date()).as_str());
    let card = CardMods {
        enhancement: enhancement.clone(),
        edition: t["edition"].as_str().map(String::from),
        set_no: if sets_total > 1 { set_no as u32 } else { 0 },
        overdue,
        ..Default::default()
    };
    let measure = last_set && t["measure_prompt"].as_i64() == Some(1) && t["goal_id"].as_i64().is_some();
    if measure && value.is_none() {
        return bad("this task records a goal measurement: pass \"value\" (e.g. your max reps)");
    }
    if enhancement.as_deref() == Some("glass") && overdue {
        conn.execute("UPDATE tasks SET enhancement=NULL WHERE id=?1", [id])?;
        log_event(conn, id, now, "shattered", "Glass broke: played after its due date")?;
    }
    let project = t["project_id"].as_i64();
    if !last_set {
        // one set of a repeatable task: it scores and stays in the hand for the next set
        conn.execute("UPDATE tasks SET sets_done=?1 WHERE id=?2", params![set_no, id])?;
        log_event(conn, id, now, "set", format!("set {set_no} of {sets_total}"))?;
        let mut out = record_play(
            conn,
            now,
            PlayInput {
                kind: "task",
                card,
                ref_id: id,
                label: &format!("{} (set {set_no}/{sets_total})", t["title"].as_str().unwrap_or("")),
                effort: t["effort"].as_i64().unwrap_or(2) as u8,
                area: t["area_id"].as_i64(),
                is_subtask: !t["parent_id"].is_null() || project.is_some(),
                has_goal: !t["goal_id"].is_null(),
                in_project: project.is_some(),
                final_step: false,
            },
        )?;
        out["set"] = json!({"done": set_no, "total": sets_total});
        kv_set(conn, "last_play", &out.to_string())?;
        return Ok(out);
    }
    // Steel pays +1 when every set lands on the same day
    let steel_bonus = enhancement.as_deref() == Some("steel")
        && sets_total > 1
        && conn.query_row(
            "SELECT COUNT(*) FROM plays WHERE kind='task' AND ref_id=?1 AND date=?2",
            params![id, ds(now.date())],
            |r| r.get::<_, i64>(0),
        )? == sets_total - 1;
    conn.execute("UPDATE tasks SET status='done', done_at=?1, sets_done=sets_total WHERE id=?2", params![ts(now), id])?;
    log_event(conn, id, now, "completed", "")?;
    if measure {
        conn.execute(
            "INSERT INTO goal_measurements(goal_id,at,value,label,task_id) VALUES(?1,?2,?3,?4,?5)",
            params![t["goal_id"].as_i64(), ts(now), value.unwrap(), t["title"].as_str(), id],
        )?;
    }
    let final_step = match project {
        Some(p) => open_steps(conn, p)? == 0,
        None => false,
    };
    let label = if sets_total > 1 { format!("{} (set {set_no}/{sets_total})", t["title"].as_str().unwrap_or("")) } else { t["title"].as_str().unwrap_or("").to_string() };
    let mut out = record_play(
        conn,
        now,
        PlayInput {
            kind: "task",
            card,
            ref_id: id,
            label: &label,
            effort: t["effort"].as_i64().unwrap_or(2) as u8,
            area: t["area_id"].as_i64(),
            is_subtask: !t["parent_id"].is_null() || project.is_some(),
            has_goal: !t["goal_id"].is_null(),
            in_project: project.is_some(),
            final_step,
        },
    )?;
    if steel_bonus {
        add_coins(conn, 1)?;
        // booked on the play so that reopening the task takes it back
        conn.execute("UPDATE plays SET coins=coins+1 WHERE id=?1", [out["play"]["id"].as_i64()])?;
        out["play"]["coins"] = json!(out["play"]["coins"].as_i64().unwrap_or(0) + 1);
        out["steel_bonus"] = json!(1);
        out["coins_total"] = json!(coins(conn));
    }
    if sets_total > 1 {
        out["set"] = json!({"done": set_no, "total": sets_total});
    }
    if let (Some(p), true) = (project, final_step) {
        let reward = scoring::project_reward(done_steps(conn, p)?);
        let n = conn.execute(
            "UPDATE projects SET status='completed', completed_at=?1, reward=?2 WHERE id=?3 AND status='active'",
            params![ts(now), reward, p],
        )?;
        if n > 0 {
            add_coins(conn, reward)?;
            out["project_cleared"] = json!({"id": p, "title": t["project"], "reward": reward});
            out["coins_total"] = json!(coins(conn));
            let more = check_badges(conn, now)?;
            if let Some(a) = out["new_badges"].as_array_mut() {
                a.extend(more);
            }
        }
    }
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
    kv_set(conn, "last_play", &out.to_string())?;
    Ok(out)
}

pub fn reopen_task(conn: &Connection, id: i64, now: NaiveDateTime) -> R<Value> {
    let t = get_task_row(conn, id)?;
    if t["status"] != "done" {
        return Err(Err::Conflict("task is not done".into()));
    }
    conn.execute("UPDATE tasks SET status='queued', done_at=NULL, sets_done=0 WHERE id=?1", [id])?;
    undo_plays(conn, "task", id)?;
    if let Some(p) = t["project_id"].as_i64() {
        // the project is open again; its clear bonus goes back
        let reward: i64 = conn.query_row("SELECT reward FROM projects WHERE id=?1 AND status='completed'", [p], |r| r.get(0)).unwrap_or(0);
        add_coins(conn, -reward)?;
        conn.execute("UPDATE projects SET status='active', completed_at=NULL, reward=0 WHERE id=?1 AND status='completed'", [p])?;
    }
    conn.execute("DELETE FROM goal_measurements WHERE task_id=?1", [id])?;
    log_event(conn, id, now, "reopened", "")?;
    get_task_row(conn, id)
}

fn undo_plays(conn: &Connection, kind: &str, ref_id: i64) -> R<()> {
    let plays = query_json(conn, "SELECT id,coins FROM plays WHERE kind=?1 AND ref_id=?2", &[&kind, &ref_id])?;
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
    let id = conn.last_insert_rowid();
    habit_fields(conn, id, b)?;
    get_goal(conn, id, now.date())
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
    habit_fields(conn, id, b)?;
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
    let (open, total): (i64, i64) = conn.query_row(
        "SELECT SUM(status='queued'), COUNT(*) FROM tasks WHERE (goal_id=?1 OR anchor_goal_id=?1) AND status!='dropped'",
        [id],
        |r| Ok((r.get::<_, Option<i64>>(0)?.unwrap_or(0), r.get(1)?)),
    )?;
    g["progress"] = json!({"tasks_done": total - open, "tasks_total": total});
    if !g["cadence"].is_null() {
        g["habit"] = habit_info(conn, &g, today);
    }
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

/// One call builds a goal and its milestones. For a number-based goal (a `metric_name`, or
/// `"tests": true`) that is "test at the start, work in between, re-test at the end": both test
/// tasks are *anchored* to the goal's dates, so moving the goal moves them. Goals that are not
/// about a number skip the tests and are driven by their tasks.
pub fn goal_template(conn: &Connection, b: &Value, now: NaiveDateTime) -> R<Value> {
    let title = opt_str(b, "title")?.ok_or(Err::Bad("title required".into()))?;
    let start = opt_date(b, "start_date")?.unwrap_or_else(|| ds(now.date()));
    let end = match (opt_date(b, "end_date")?, opt_i64(b, "weeks")?) {
        (Some(e), _) => e,
        (None, Some(w)) => ds(parse_date(&start)? + Duration::weeks(w)),
        _ => return bad("give end_date or weeks"),
    };
    let metric = opt_str(b, "metric_name")?;
    let tests = b.get("tests").and_then(|v| v.as_bool()).unwrap_or(metric.is_some());
    let metric = if tests { Some(metric.unwrap_or_else(|| "result".into())) } else { metric };
    let mut gb = b.clone();
    gb["start_date"] = json!(start);
    gb["end_date"] = json!(end);
    gb["metric_name"] = json!(metric);
    let goal = create_goal(conn, &gb, now)?;
    let gid = goal["id"].as_i64().unwrap();
    let area = b.get("area").cloned().unwrap_or(Value::Null);
    let effort = opt_i64(b, "test_effort")?.unwrap_or(3);

    let (mut base, mut fin) = (Value::Null, Value::Null);
    if let (true, Some(metric)) = (tests, &metric) {
        base = create_task(conn, &json!({
            "title": opt_str(b, "baseline_title")?.unwrap_or_else(|| format!("Baseline test: {metric} ({title})")),
            "effort": effort, "area": area, "goal_id": gid, "measure_prompt": true,
            "anchor": {"goal_id": gid, "edge": "start", "offset_days": 0}}), now)?;
        fin = create_task(conn, &json!({
            "title": opt_str(b, "final_title")?.unwrap_or_else(|| format!("Final test: {metric} ({title})")),
            "effort": effort, "area": area, "goal_id": gid, "measure_prompt": true,
            "anchor": {"goal_id": gid, "edge": "end", "offset_days": 0}}), now)?;
    }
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
    let mut tasks = vec![];
    if let Some(ts) = b.get("tasks").and_then(|v| v.as_array()) {
        for t in ts {
            let mut t = if t.is_string() { json!({"title": t}) } else { t.clone() };
            t["goal_id"] = json!(gid);
            if t.get("area").is_none() {
                t["area"] = area.clone();
            }
            tasks.push(create_task(conn, &t, now)?);
        }
    }
    Ok(json!({"goal": get_goal(conn, gid, now.date())?, "baseline_task": base, "final_task": fin, "checkpoints": checkpoints, "tasks": tasks}))
}

// ================================================================ projects

const PROJECT_SQL: &str = "SELECT p.*, a.name AS area,
   (SELECT COUNT(*) FROM tasks s WHERE s.project_id=p.id AND s.status='done') AS steps_done,
   (SELECT COUNT(*) FROM tasks s WHERE s.project_id=p.id AND s.status!='dropped') AS steps_total
   FROM projects p LEFT JOIN areas a ON a.id=p.area_id";

fn open_steps(conn: &Connection, project: i64) -> R<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM tasks WHERE project_id=?1 AND status='queued'", [project], |r| r.get(0))?)
}
fn done_steps(conn: &Connection, project: i64) -> R<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM tasks WHERE project_id=?1 AND status='done'", [project], |r| r.get(0))?)
}

fn get_project_row(conn: &Connection, id: i64) -> R<Value> {
    query_one_json(conn, &format!("{PROJECT_SQL} WHERE p.id=?1"), &[&id])?.ok_or(Err::NotFound(format!("no project {id}")))
}

/// A project with its steps in order. `next_step` is the step the queue offers now.
pub fn get_project(conn: &Connection, id: i64, today: NaiveDate) -> R<Value> {
    let mut p = get_project_row(conn, id)?;
    let steps = query_json(conn, &format!("{TASK_SQL} WHERE t.project_id=?1 ORDER BY t.step_rank, t.id"), &[&id])?;
    let unlocked: HashSet<i64> = query_json(
        conn,
        &format!("SELECT t.id FROM tasks t WHERE t.project_id=?1 AND t.status='queued' AND NOT {LOCKED_STEP}"),
        &[&id],
    )?
    .iter()
    .filter_map(|r| r["id"].as_i64())
    .collect();
    let mut n = 0;
    let steps: Vec<Value> = steps
        .into_iter()
        .map(|mut s| {
            if s["status"] != "dropped" {
                n += 1;
                s["step"] = json!(n);
            }
            s["unlocked"] = json!(unlocked.contains(&s["id"].as_i64().unwrap_or(0)));
            s
        })
        .collect();
    p["next_step"] = steps.iter().find(|s| s["status"] == "queued" && s["unlocked"] == true).cloned().unwrap_or(Value::Null);
    if let Some(d) = p["due_date"].as_str() {
        p["days_left"] = json!((parse_date(d)? - today).num_days());
    }
    p["steps"] = json!(steps);
    Ok(p)
}

pub fn list_projects(conn: &Connection, today: NaiveDate, status: Option<&str>) -> R<Value> {
    let ids = query_json(
        conn,
        "SELECT id FROM projects WHERE (?1 IS NULL OR status=?1)
         ORDER BY CASE status WHEN 'active' THEN 0 WHEN 'shelved' THEN 1 ELSE 2 END, (due_date IS NULL), due_date, id",
        &[&status],
    )?;
    let mut out = vec![];
    for r in ids {
        out.push(get_project(conn, r["id"].as_i64().unwrap(), today)?);
    }
    Ok(json!(out))
}

/// Create a project, optionally with its steps (strings, or task bodies with title/effort/notes...).
pub fn create_project(conn: &Connection, b: &Value, now: NaiveDateTime) -> R<Value> {
    let title = opt_str(b, "title")?.ok_or(Err::Bad("title required".into()))?;
    let in_order = b.get("in_order").and_then(|v| v.as_bool()).unwrap_or(true);
    conn.execute(
        "INSERT INTO projects(title,notes,area_id,due_date,in_order,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![
            title,
            opt_str(b, "notes")?.unwrap_or_default(),
            area_id(conn, b.get("area"))?,
            opt_date(b, "due_date")?,
            in_order as i64,
            ts(now)
        ],
    )?;
    let id = conn.last_insert_rowid();
    if let Some(steps) = b.get("steps") {
        add_steps(conn, id, steps, opt_i64(b, "effort")?, now)?;
    }
    get_project(conn, id, now.date())
}

/// Append steps to the end of a project. `steps` is an array of titles or task bodies.
pub fn add_steps(conn: &Connection, id: i64, steps: &Value, effort: Option<i64>, now: NaiveDateTime) -> R<Value> {
    get_project_row(conn, id)?;
    let steps = steps.as_array().ok_or(Err::Bad("steps must be an array".into()))?;
    let mut out = vec![];
    for st in steps {
        let mut t = match st {
            Value::String(s) if s.trim().is_empty() => continue,
            Value::String(s) => json!({"title": s.trim()}),
            Value::Object(_) => st.clone(),
            _ => return bad("each step must be a title or an object with a title"),
        };
        t["project_id"] = json!(id);
        if t.get("effort").is_none() {
            if let Some(e) = effort {
                t["effort"] = json!(e);
            }
        }
        out.push(create_task(conn, &t, now)?);
    }
    Ok(json!(out))
}

pub fn patch_project(conn: &Connection, id: i64, b: &Value, now: NaiveDateTime) -> R<Value> {
    let cur = get_project_row(conn, id)?;
    if has(b, "title") {
        let t = opt_str(b, "title")?.ok_or(Err::Bad("title cannot be empty".into()))?;
        conn.execute("UPDATE projects SET title=?1 WHERE id=?2", params![t, id])?;
    }
    if has(b, "notes") {
        conn.execute("UPDATE projects SET notes=?1 WHERE id=?2", params![opt_str(b, "notes")?.unwrap_or_default(), id])?;
    }
    if has(b, "area") {
        conn.execute("UPDATE projects SET area_id=?1 WHERE id=?2", params![area_id(conn, b.get("area"))?, id])?;
    }
    if has(b, "due_date") {
        conn.execute("UPDATE projects SET due_date=?1 WHERE id=?2", params![opt_date(b, "due_date")?, id])?;
    }
    if let Some(o) = b.get("in_order").and_then(|v| v.as_bool()) {
        conn.execute("UPDATE projects SET in_order=?1 WHERE id=?2", params![o as i64, id])?;
    }
    if let Some(st) = opt_str(b, "status")? {
        match (cur["status"].as_str().unwrap_or(""), st.as_str()) {
            (a, b) if a == b => {}
            ("active", "shelved") | ("shelved", "active") => {
                conn.execute("UPDATE projects SET status=?1 WHERE id=?2", params![st, id])?;
            }
            (_, "completed") => {
                // closing by hand: open steps are dropped, and there is no clear bonus
                for s in query_json(conn, "SELECT id FROM tasks WHERE project_id=?1 AND status='queued'", &[&id])? {
                    drop_task(conn, s["id"].as_i64().unwrap(), true, now)?;
                }
                conn.execute("UPDATE projects SET status='completed', completed_at=?1 WHERE id=?2 AND status!='completed'", params![ts(now), id])?;
                check_badges(conn, now)?;
            }
            ("completed", "active") => {
                if open_steps(conn, id)? == 0 {
                    return Err(Err::Conflict("the project has no open steps; add a step or reopen one".into()));
                }
                conn.execute("UPDATE projects SET status='active', completed_at=NULL WHERE id=?1", [id])?;
            }
            _ => return bad("status must be active, shelved or completed"),
        }
    }
    get_project(conn, id, now.date())
}

/// Set the order of a project's steps; `ids` must list its steps (dropped ones may be left out).
pub fn reorder_steps(conn: &Connection, id: i64, ids: &[i64], now: NaiveDateTime) -> R<Value> {
    get_project_row(conn, id)?;
    for (i, sid) in ids.iter().enumerate() {
        let n = conn.execute("UPDATE tasks SET step_rank=?1 WHERE id=?2 AND project_id=?3", params![(i + 1) as f64, sid, id])?;
        if n == 0 {
            return bad(format!("task {sid} is not a step of project {id}"));
        }
    }
    // anything not listed keeps its relative order after the listed steps
    let rest = query_json(
        conn,
        &format!("SELECT id FROM tasks WHERE project_id=?1 AND id NOT IN ({}) ORDER BY step_rank, id",
            if ids.is_empty() { "0".to_string() } else { ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") }),
        &[&id],
    )?;
    for (i, r) in rest.iter().enumerate() {
        conn.execute("UPDATE tasks SET step_rank=?1 WHERE id=?2", params![(ids.len() + i + 1) as f64, r["id"].as_i64()])?;
    }
    get_project(conn, id, now.date())
}

/// Swap a step with its neighbour (`dir` -1 = earlier, 1 = later), skipping dropped steps.
pub fn move_step(conn: &Connection, step: i64, dir: i64, now: NaiveDateTime) -> R<Value> {
    let t = get_task_row(conn, step)?;
    let p = t["project_id"].as_i64().ok_or(Err::Bad(format!("task {step} is not a project step")))?;
    let mut ids: Vec<i64> = query_json(conn, "SELECT id FROM tasks WHERE project_id=?1 AND status!='dropped' ORDER BY step_rank, id", &[&p])?
        .iter()
        .filter_map(|r| r["id"].as_i64())
        .collect();
    if let Some(i) = ids.iter().position(|x| *x == step) {
        let j = i as i64 + dir.signum();
        if j >= 0 && (j as usize) < ids.len() {
            ids.swap(i, j as usize);
        }
    }
    reorder_steps(conn, p, &ids, now)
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
    deal_scheduled(conn, today)?;
    let score = score_today(conn, today)?;
    Ok(json!({
        "date": ds(today),
        "score": score,
        "hand_size": hand_size(conn),
        "hand": hand_tasks(conn, today)?,
        "deck_count": deck(conn, today)?.len(),
        "returned": returned_pile(conn)?,
        "projects": list_projects(conn, today, Some("active"))?,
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

// ================================================================ wrappers (enhancements and editions)

pub fn tool_name(enh: &str) -> &'static str {
    match enh {
        "steel" => "Anvil",
        "gold" => "Gilding",
        "glass" => "Kiln",
        "stone" => "Quarry",
        "lucky" => "Clover",
        "wild" => "Chameleon",
        "bonus" => "Chip Stack",
        _ => "Spark",
    }
}

pub fn enhancement_rule(enh: &str) -> &'static str {
    match enh {
        "steel" => "+N Mult on set N; stays in hand until every set is done; all sets in one day pays +$1",
        "gold" => "+$2 every time you play it",
        "glass" => "x2 Mult, but it shatters if played after its due date",
        "stone" => "Always a flat 50 Chips; no jokers trigger on it",
        "lucky" => "1 in 4: +10 Mult. 1 in 8: +$5",
        "wild" => "Counts as every area, so every area joker triggers",
        "bonus" => "+30 Chips",
        _ => "+4 Mult, +1 more per day of your blind streak (up to +8)",
    }
}

/// Why `enh` can't go on this task, if it can't.
fn enhancement_blocker(t: &Value, enh: &str) -> Option<String> {
    if enh == "steel" && t["sets_total"].as_i64().unwrap_or(1) < 2 {
        return Some(format!("Steel only fits a task done in sets; give \"{}\" 2 or more sets first", t["title"].as_str().unwrap_or("")));
    }
    if enh == "glass" && t["due_date"].is_null() {
        return Some(format!("Glass needs a due date; \"{}\" has none", t["title"].as_str().unwrap_or("")));
    }
    None
}

fn set_wrappers(conn: &Connection, id: i64, b: &Value) -> R<()> {
    let t = get_task_row(conn, id)?;
    if has(b, "enhancement") {
        let e = opt_str(b, "enhancement")?;
        if let Some(e) = &e {
            if !scoring::ENHANCEMENTS.contains(&e.as_str()) {
                return bad(format!("enhancement must be one of {}", scoring::ENHANCEMENTS.join(", ")));
            }
            if let Some(why) = enhancement_blocker(&t, e) {
                return bad(why);
            }
        }
        conn.execute("UPDATE tasks SET enhancement=?1 WHERE id=?2", params![e, id])?;
    }
    if has(b, "edition") {
        let e = opt_str(b, "edition")?;
        if let Some(e) = &e {
            if !scoring::EDITIONS.contains(&e.as_str()) {
                return bad(format!("edition must be one of {}", scoring::EDITIONS.join(", ")));
            }
        }
        conn.execute("UPDATE tasks SET edition=?1 WHERE id=?2", params![e, id])?;
    }
    Ok(())
}

fn edition_price(e: Option<&str>) -> i64 {
    match e {
        Some("foil") => 2,
        Some("holo") => 3,
        Some("prism") => 5,
        Some("ghost") => 4,
        _ => 0,
    }
}

fn roll_edition(rng: &mut impl Rng) -> Option<&'static str> {
    let r: f64 = rng.r#gen();
    if r < 0.04 {
        Some("foil")
    } else if r < 0.07 {
        Some("holo")
    } else if r < 0.09 {
        Some("prism")
    } else if r < 0.10 {
        Some("ghost")
    } else {
        None
    }
}

/// Five slots, plus one for every Ghost joker (a Ghost takes no slot).
pub fn joker_slots(conn: &Connection) -> i64 {
    5 + conn.query_row("SELECT COUNT(*) FROM owned_jokers WHERE edition='ghost'", [], |r| r.get::<_, i64>(0)).unwrap_or(0)
}

fn check_joker_room(conn: &Connection, edition: Option<&str>) -> R<()> {
    if edition == Some("ghost") {
        return Ok(());
    }
    let used: i64 = conn.query_row("SELECT COUNT(*) FROM owned_jokers WHERE COALESCE(edition,'')!='ghost'", [], |r| r.get(0))?;
    if used >= 5 {
        return Err(Err::Conflict("all 5 joker slots are full; sell one first".into()));
    }
    Ok(())
}

fn add_joker(conn: &Connection, id: &str, edition: Option<&str>) -> R<()> {
    let n: i64 = conn.query_row("SELECT COALESCE(MAX(slot)+1,0) FROM owned_jokers", [], |r| r.get(0))?;
    conn.execute("INSERT INTO owned_jokers(slot,joker_id,edition) VALUES(?1,?2,?3)", params![n, id, edition])?;
    Ok(())
}

/// Renumber owned slots 0..n, keeping order and editions.
fn compact_jokers(conn: &Connection) -> R<()> {
    let rows: Vec<(String, Option<String>)> = conn
        .prepare("SELECT joker_id, edition FROM owned_jokers ORDER BY slot")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    conn.execute("DELETE FROM owned_jokers", [])?;
    for (i, (id, e)) in rows.iter().enumerate() {
        conn.execute("INSERT INTO owned_jokers(slot,joker_id,edition) VALUES(?1,?2,?3)", params![i as i64, id, e])?;
    }
    Ok(())
}

// ================================================================ booster packs

fn pack_price(size: &str) -> i64 {
    match size {
        "jumbo" => 6,
        "mega" => 8,
        _ => 4,
    }
}

/// (cards shown, cards you keep). Jester packs show one fewer card.
fn pack_counts(kind: &str, size: &str) -> (usize, i64) {
    let shown = match size {
        "normal" => 3,
        _ => 5,
    } - if kind == "jester" { 1 } else { 0 };
    (shown, if size == "mega" { 2 } else { 1 })
}

fn generate_packs(conn: &Connection, rng: &mut impl Rng) -> R<()> {
    conn.execute("DELETE FROM shop_packs", [])?;
    // After Hours packs only stock after 21:00 (any time in the demo), about 1 restock in 6
    let late = chrono::Local::now().hour() >= 21 || is_demo(conn);
    let mut kinds: Vec<(&str, f64)> = vec![("jester", 30.0), ("tuneup", 25.0), ("almanac", 20.0), ("wrapped", 20.0)];
    if late {
        kinds.push(("afterhours", 10.0));
    }
    for slot in 0..2 {
        let kind = kinds.choose_weighted(rng, |k| k.1).map(|k| k.0).unwrap_or("jester");
        let size = [("normal", 60.0), ("jumbo", 30.0), ("mega", 10.0)].choose_weighted(rng, |k| k.1).map(|k| k.0).unwrap_or("normal");
        conn.execute(
            "INSERT INTO shop_packs(slot,kind,size,price) VALUES(?1,?2,?3,?4)",
            params![slot, kind, size, pack_price(size)],
        )?;
    }
    Ok(())
}

fn pack_options(conn: &Connection, kind: &str, n: usize, today: NaiveDate) -> R<Vec<Value>> {
    let mut rng = rand::thread_rng();
    let mut out = vec![];
    match kind {
        "jester" => {
            let pool = query_json(conn, "SELECT id,name,description,rarity,price FROM jokers WHERE id NOT IN (SELECT joker_id FROM owned_jokers)", &[])?;
            let w = |r: &Value| match r["rarity"].as_str() {
                Some("common") => 60.0,
                Some("uncommon") => 30.0,
                Some("rare") => 9.0,
                _ => 1.0,
            };
            if let Ok(it) = pool.choose_multiple_weighted(&mut rng, n.min(pool.len()), w) {
                for j in it {
                    let mut o = j.clone();
                    o["type"] = json!("joker");
                    o["edition"] = json!(roll_edition(&mut rng));
                    out.push(o);
                }
            }
        }
        "tuneup" => {
            let mut e: Vec<&str> = scoring::ENHANCEMENTS.to_vec();
            e.shuffle(&mut rng);
            for enh in e.into_iter().take(n) {
                out.push(json!({"type": "tool", "enhancement": enh, "name": tool_name(enh),
                                "description": format!("Make one task card {}. {}", cap(enh), enhancement_rule(enh)),
                                "needs_task": true}));
            }
        }
        "almanac" => {
            let mut areas = query_json(conn, "SELECT id,name,level FROM areas WHERE archived=0", &[])?;
            areas.shuffle(&mut rng);
            for a in areas.into_iter().take(n) {
                let lvl = a["level"].as_i64().unwrap_or(0) + 1;
                out.push(json!({"type": "area", "area": a["name"], "area_id": a["id"], "level": lvl, "name": a["name"],
                                "description": format!("{} to level {lvl}: every {} task gets +{} Chips and +{lvl} Mult", a["name"].as_str().unwrap_or(""), a["name"].as_str().unwrap_or(""), 10 * lvl)}));
            }
        }
        "wrapped" => {
            let q = queue(conn, today, false)?;
            let mut tasks: Vec<Value> = q.as_array().unwrap().iter().filter(|t| t["ready"] == true).take(30).cloned().collect();
            tasks.shuffle(&mut rng);
            for t in tasks.into_iter().take(n) {
                let mut o = json!({"type": "wrapped", "task_id": t["id"], "title": t["title"], "name": t["title"]});
                if rng.gen_ratio(3, 10) {
                    let e = ["foil", "holo", "prism", "ghost"][rng.gen_range(0..4)];
                    o["edition"] = json!(e);
                    o["description"] = json!(format!("{} edition", cap(e)));
                } else {
                    let ok: Vec<&str> = scoring::ENHANCEMENTS.iter().copied().filter(|e| enhancement_blocker(&t, e).is_none()).collect();
                    let e = ok[rng.gen_range(0..ok.len())];
                    o["enhancement"] = json!(e);
                    o["description"] = json!(format!("{}: {}", cap(e), enhancement_rule(e)));
                }
                out.push(o);
            }
        }
        _ => {
            let mut cards = vec![
                ("ghost", "Ghost", "Give a random joker the Ghost edition (it stops taking a slot)", false),
                ("echo", "Echo", "Copy one task's enhancement onto another task", true),
                ("letgo", "Let Go", "Drop a task that is 14+ days overdue or has waited 14+ days. Gain $3, no penalty", true),
                ("double", "Double Shift", "Your next 3 plays today get x2 Mult. Lose $5 if you miss today's blind", false),
            ];
            cards.shuffle(&mut rng);
            for (id, name, desc, needs) in cards.into_iter().take(n) {
                out.push(json!({"type": "spectral", "card": id, "name": name, "description": desc, "needs_task": needs}));
            }
        }
    }
    Ok(out)
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

pub fn pack_state(conn: &Connection) -> R<Value> {
    let mut p = query_one_json(conn, "SELECT kind,size,picks_left,options FROM pack_open WHERE id=1", &[])?;
    if let Some(p) = p.as_mut() {
        parse_json_cols(std::slice::from_mut(p), &["options"]);
    }
    Ok(p.unwrap_or(Value::Null))
}

pub fn pack_buy(conn: &Connection, today: NaiveDate, slot: i64) -> R<Value> {
    shop_state(conn, today)?;
    if !pack_state(conn)?.is_null() {
        return Err(Err::Conflict("finish opening your current pack first".into()));
    }
    let p = query_one_json(conn, "SELECT kind,size,price,sold FROM shop_packs WHERE slot=?1", &[&slot])?
        .ok_or(Err::NotFound("no such pack slot".into()))?;
    if p["sold"].as_i64() == Some(1) {
        return Err(Err::Conflict("already bought".into()));
    }
    let (kind, size) = (p["kind"].as_str().unwrap().to_string(), p["size"].as_str().unwrap().to_string());
    let price = p["price"].as_i64().unwrap_or(4);
    if coins(conn) < price {
        return Err(Err::Conflict(format!("costs {price} coins, you have {}", coins(conn))));
    }
    let (shown, keep) = pack_counts(&kind, &size);
    let options = pack_options(conn, &kind, shown, today)?;
    if options.is_empty() {
        return Err(Err::Conflict(match kind.as_str() {
            "wrapped" => "a Wrapped pack needs tasks in your queue".into(),
            "jester" => "you already own every joker".into(),
            _ => "this pack has nothing to offer right now".into(),
        }));
    }
    add_coins(conn, -price)?;
    conn.execute("UPDATE shop_packs SET sold=1 WHERE slot=?1", [slot])?;
    conn.execute(
        "INSERT INTO pack_open(id,kind,size,picks_left,options) VALUES(1,?1,?2,?3,?4)",
        params![kind, size, keep.min(options.len() as i64), json!(options).to_string()],
    )?;
    Ok(json!({"open_pack": pack_state(conn)?, "coins": coins(conn)}))
}

fn queued_task(conn: &Connection, id: Option<i64>, what: &str) -> R<Value> {
    let id = id.ok_or(Err::Bad(format!("{what}: pick a task (task_id)")))?;
    let t = get_task_row(conn, id)?;
    if t["status"] != "queued" {
        return bad(format!("\"{}\" is not an open task", t["title"].as_str().unwrap_or("")));
    }
    Ok(t)
}

/// Take option `index` from the open pack. Tools, Echo and Let Go also need `task_id`
/// (Echo copies from `source_id` onto `task_id`).
pub fn pack_choose(conn: &Connection, now: NaiveDateTime, index: usize, b: &Value) -> R<Value> {
    let p = pack_state(conn)?;
    if p.is_null() {
        return Err(Err::Conflict("no pack is open".into()));
    }
    let mut options = p["options"].as_array().cloned().unwrap_or_default();
    let o = options.get(index).cloned().ok_or(Err::NotFound("no such card in this pack".into()))?;
    if o["taken"] == true {
        return Err(Err::Conflict("you already took that card".into()));
    }
    let task_id = opt_i64(b, "task_id")?;
    let today = now.date();
    let msg: String = match o["type"].as_str().unwrap_or("") {
        "joker" => {
            let ed = o["edition"].as_str();
            check_joker_room(conn, ed)?;
            add_joker(conn, o["id"].as_str().unwrap_or(""), ed)?;
            format!("{} joined your jokers", o["name"].as_str().unwrap_or(""))
        }
        "tool" => {
            let enh = o["enhancement"].as_str().unwrap_or("");
            let t = queued_task(conn, task_id, o["name"].as_str().unwrap_or("tool"))?;
            if let Some(why) = enhancement_blocker(&t, enh) {
                return bad(why);
            }
            conn.execute("UPDATE tasks SET enhancement=?1 WHERE id=?2", params![enh, t["id"].as_i64()])?;
            log_event(conn, t["id"].as_i64().unwrap(), now, "enhanced", cap(enh))?;
            format!("\"{}\" is now {}", t["title"].as_str().unwrap_or(""), cap(enh))
        }
        "area" => {
            conn.execute("UPDATE areas SET level=level+1 WHERE id=?1", [o["area_id"].as_i64()])?;
            format!("{} is now level {}", o["area"].as_str().unwrap_or(""), o["level"])
        }
        "wrapped" => {
            let t = queued_task(conn, o["task_id"].as_i64(), "wrapped card")?;
            set_wrappers(conn, t["id"].as_i64().unwrap(), &o)?;
            format!("\"{}\" keeps its {}", t["title"].as_str().unwrap_or(""), o["description"].as_str().unwrap_or("wrapper"))
        }
        _ => match o["card"].as_str().unwrap_or("") {
            "ghost" => {
                let ids: Vec<i64> = conn
                    .prepare("SELECT slot FROM owned_jokers WHERE COALESCE(edition,'')!='ghost'")?
                    .query_map([], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                let slot = *ids.choose(&mut rand::thread_rng()).ok_or(Err::Conflict("you have no joker to turn Ghost".into()))?;
                conn.execute("UPDATE owned_jokers SET edition='ghost' WHERE slot=?1", [slot])?;
                let name: String = conn.query_row("SELECT j.name FROM owned_jokers o JOIN jokers j ON j.id=o.joker_id WHERE o.slot=?1", [slot], |r| r.get(0))?;
                format!("{name} is now a Ghost and frees a slot")
            }
            "echo" => {
                let src = queued_task(conn, opt_i64(b, "source_id")?, "Echo: the task to copy from (source_id)")?;
                let dst = queued_task(conn, task_id, "Echo")?;
                let enh = src["enhancement"].as_str().ok_or(Err::Bad(format!("\"{}\" has no enhancement to copy", src["title"].as_str().unwrap_or(""))))?;
                if let Some(why) = enhancement_blocker(&dst, enh) {
                    return bad(why);
                }
                conn.execute("UPDATE tasks SET enhancement=?1 WHERE id=?2", params![enh, dst["id"].as_i64()])?;
                format!("\"{}\" is now {}", dst["title"].as_str().unwrap_or(""), cap(enh))
            }
            "letgo" => {
                let t = queued_task(conn, task_id, "Let Go")?;
                let cutoff = ds(today - Duration::days(14));
                let stale = t["due_date"].as_str().map_or(false, |d| d <= cutoff.as_str())
                    || t["created_at"].as_str().map_or(false, |c| &c[..10.min(c.len())] <= cutoff.as_str());
                if !stale {
                    return bad("Let Go only takes a task that is 14+ days overdue or has waited 14+ days");
                }
                drop_task(conn, t["id"].as_i64().unwrap(), true, now)?;
                add_coins(conn, 3)?;
                format!("Let go of \"{}\". +$3", t["title"].as_str().unwrap_or(""))
            }
            _ => {
                kv_set(conn, "double_shift_date", &ds(today))?;
                kv_set(conn, "double_shift_left", "3")?;
                "Double Shift: your next 3 plays today get x2 Mult".into()
            }
        },
    };
    options[index]["taken"] = json!(true);
    let left = p["picks_left"].as_i64().unwrap_or(1) - 1;
    if left <= 0 || options.iter().all(|o| o["taken"] == true) {
        conn.execute("DELETE FROM pack_open", [])?;
    } else {
        conn.execute("UPDATE pack_open SET picks_left=?1, options=?2 WHERE id=1", params![left, json!(options).to_string()])?;
    }
    Ok(json!({"message": msg, "open_pack": pack_state(conn)?, "coins": coins(conn)}))
}

pub fn pack_skip(conn: &Connection) -> R<Value> {
    conn.execute("DELETE FROM pack_open", [])?;
    Ok(json!({"open_pack": Value::Null, "coins": coins(conn)}))
}

// ================================================================ habit goals

fn week_start(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

fn checkins_between(conn: &Connection, goal: i64, from: NaiveDate, to: NaiveDate) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM goal_checkins WHERE goal_id=?1 AND date>=?2 AND date<=?3",
        params![goal, ds(from), ds(to)],
        |r| r.get(0),
    )
    .unwrap_or(0)
}

/// Progress for a habit goal: this period's count, whether it is met, the streak of periods met
/// (the current one counts once it is met), and the last 7 days.
pub fn habit_info(conn: &Connection, goal: &Value, today: NaiveDate) -> Value {
    let id = goal["id"].as_i64().unwrap_or(0);
    let cadence = goal["cadence"].as_str().unwrap_or("daily");
    let target = goal["cadence_target"].as_i64().unwrap_or(1).max(1);
    let weekly = cadence == "weekly";
    let period = |d: NaiveDate| if weekly { (week_start(d), week_start(d) + Duration::days(6)) } else { (d, d) };
    let (from, to) = period(today);
    let count = checkins_between(conn, id, from, to);
    let today_count = checkins_between(conn, id, today, today);
    let mut streak = if count >= target { 1 } else { 0 };
    let mut cur = from - Duration::days(1);
    let started = goal["start_date"].as_str().and_then(|s| parse_date(s).ok()).unwrap_or(today - Duration::days(800));
    for _ in 0..800 {
        if cur < started {
            break;
        }
        let (f, t) = period(cur);
        if checkins_between(conn, id, f, t) >= target {
            streak += 1;
            cur = f - Duration::days(1);
        } else {
            break;
        }
    }
    let last7: Vec<i64> = (0..7).rev().map(|i| checkins_between(conn, id, today - Duration::days(i), today - Duration::days(i))).collect();
    let can = if weekly { today_count == 0 } else { today_count < target };
    json!({"cadence": cadence, "target": target, "count": count, "done": count >= target, "streak": streak,
           "today": today_count, "can_check_in": can, "last7": last7,
           "period": if weekly { "this week" } else { "today" }})
}

fn habit_fields(conn: &Connection, id: i64, b: &Value) -> R<()> {
    if has(b, "cadence") {
        let c = opt_str(b, "cadence")?;
        if let Some(c) = &c {
            if c != "daily" && c != "weekly" {
                return bad("cadence must be daily or weekly");
            }
        }
        conn.execute("UPDATE goals SET cadence=?1 WHERE id=?2", params![c, id])?;
    }
    if has(b, "cadence_target") {
        let n = opt_i64(b, "cadence_target")?.unwrap_or(1);
        if !(1..=14).contains(&n) {
            return bad("cadence_target must be 1-14");
        }
        conn.execute("UPDATE goals SET cadence_target=?1 WHERE id=?2", params![n, id])?;
    }
    if has(b, "habit_effort") {
        let n = opt_i64(b, "habit_effort")?.unwrap_or(1);
        if !(1..=5).contains(&n) {
            return bad("habit_effort must be 1-5");
        }
        conn.execute("UPDATE goals SET habit_effort=?1 WHERE id=?2", params![n, id])?;
    }
    let (c, n): (Option<String>, i64) = conn.query_row("SELECT cadence, cadence_target FROM goals WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if c.as_deref() == Some("weekly") && n > 7 {
        return bad("a weekly habit can be at most 7 times a week (one check-in a day)");
    }
    Ok(())
}

/// Tick off a habit goal for today. It scores like a card: effort `habit_effort`, the goal's area.
pub fn goal_checkin(conn: &Connection, id: i64, now: NaiveDateTime) -> R<Value> {
    let g = get_goal_row(conn, id)?;
    if g["cadence"].is_null() {
        return bad("this goal doesn't track a habit (set cadence to daily or weekly)");
    }
    if g["status"] != "active" {
        return Err(Err::Conflict("this goal is not active".into()));
    }
    let today = now.date();
    let info = habit_info(conn, &g, today);
    if info["can_check_in"] != true {
        return Err(Err::Conflict(if g["cadence"] == "weekly" { "already ticked off today".into() } else { "already done enough times today".into() }));
    }
    conn.execute("INSERT INTO goal_checkins(goal_id,date,at) VALUES(?1,?2,?3)", params![id, ds(today), ts(now)])?;
    let cid = conn.last_insert_rowid();
    let mut out = record_play(
        conn,
        now,
        PlayInput {
            kind: "habit",
            card: CardMods::default(),
            ref_id: cid,
            label: g["title"].as_str().unwrap_or(""),
            effort: g["habit_effort"].as_i64().unwrap_or(1) as u8,
            area: g["area_id"].as_i64(),
            is_subtask: false,
            has_goal: true,
            in_project: false,
            final_step: false,
        },
    )?;
    out["goal"] = get_goal(conn, id, today)?;
    Ok(out)
}

/// Undo today's latest check-in for a habit goal, taking back its score and coins.
pub fn goal_checkin_undo(conn: &Connection, id: i64, today: NaiveDate) -> R<Value> {
    let cid: i64 = conn
        .query_row("SELECT id FROM goal_checkins WHERE goal_id=?1 AND date=?2 ORDER BY id DESC LIMIT 1", params![id, ds(today)], |r| r.get(0))
        .map_err(|_| Err::NotFound("no check-in today to undo".into()))?;
    undo_plays(conn, "habit", cid)?;
    conn.execute("DELETE FROM goal_checkins WHERE id=?1", [cid])?;
    get_goal(conn, id, today)
}

// ================================================================ demo

const DEMO_TASKS: &[(&str, &str, i64, i64)] = &[
    ("Pull-ups", "Health", 2, 5),
    ("Push-ups", "Health", 1, 3),
    ("Squats", "Health", 2, 4),
    ("Run 5k", "Health", 3, 1),
    ("Book dentist", "Health", 1, 1),
    ("Stretch for 10 minutes", "Health", 1, 1),
    ("Deep work: write the proposal", "Focus", 4, 1),
    ("Clear the inbox", "Focus", 2, 1),
    ("Plan next week", "Focus", 2, 1),
    ("Weekly review", "Focus", 3, 1),
    ("Quarterly report", "Work", 4, 1),
    ("Reply to the client", "Work", 1, 1),
    ("Fix the login bug", "Work", 3, 1),
    ("Prep slides for Monday", "Work", 3, 1),
    ("File receipts", "Work", 1, 1),
    ("Fix bike brakes", "Home", 2, 1),
    ("Do the tax return", "Home", 5, 1),
    ("Hoover the flat", "Home", 2, 1),
    ("Water the plants", "Home", 1, 1),
    ("Clean the oven", "Home", 3, 1),
    ("Read 20 pages", "Learning", 2, 1),
    ("Spanish lesson", "Learning", 2, 1),
    ("Watch a Rust talk", "Learning", 2, 1),
    ("Practise guitar", "Learning", 2, 1),
    ("Call Gran", "Social", 1, 1),
    ("Book dinner with friends", "Social", 1, 1),
    ("Birthday card for Sam", "Social", 1, 1),
    ("Reply to the group chat", "Social", 1, 1),
];

/// Deal `count` random tasks into a demo table (some in sets, some wrapped, some due soon),
/// add a sample project and two habit goals the first time, and fill today's hand.
pub fn demo_generate(conn: &Connection, now: NaiveDateTime, count: i64) -> R<Value> {
    if !is_demo(conn) {
        return Err(Err::Conflict("random tasks are only dealt in demo mode".into()));
    }
    let mut rng = rand::thread_rng();
    let mut made = vec![];
    for _ in 0..count.clamp(1, 40) {
        let (title, area, effort, sets) = DEMO_TASKS[rng.gen_range(0..DEMO_TASKS.len())];
        let mut b = json!({"title": title, "area": area, "effort": effort, "sets": sets});
        if rng.gen_ratio(1, 3) {
            b["due_date"] = json!(ds(now.date() + Duration::days(rng.gen_range(-3..7))));
        }
        if rng.gen_ratio(1, 4) {
            // scheduled: today's are dealt straight into the hand, later ones wait on the Plan page
            let days = [0, 0, 1, 2, 4, 8, 12, 25][rng.gen_range(0..8)];
            b["scheduled_date"] = json!(ds(now.date() + Duration::days(days)));
        }
        let t = create_task(conn, &b, now)?;
        let id = t["id"].as_i64().unwrap();
        if rng.gen_ratio(2, 5) {
            let ok: Vec<&str> = scoring::ENHANCEMENTS.iter().copied().filter(|e| enhancement_blocker(&t, e).is_none()).collect();
            let e = ok[rng.gen_range(0..ok.len())];
            conn.execute("UPDATE tasks SET enhancement=?1 WHERE id=?2", params![e, id])?;
        }
        if rng.gen_ratio(1, 6) {
            let e = ["foil", "holo", "prism", "ghost"][rng.gen_range(0..4)];
            conn.execute("UPDATE tasks SET edition=?1 WHERE id=?2", params![e, id])?;
        }
        made.push(id);
    }
    if kv_get(conn, "demo_seeded").is_none() {
        create_project(conn, &json!({"title": "Repaint the spare room", "area": "Home", "effort": 2,
            "steps": ["Buy paint and rollers", "Move the furniture", "First coat", "Second coat", "Put everything back"]}), now)?;
        let end = ds(now.date() + Duration::weeks(8));
        for (title, area, cadence, n) in [("Run twice a week", "Health", "weekly", 2), ("Eat an apple every day", "Health", "daily", 1)] {
            create_goal(conn, &json!({"title": title, "area": area, "start_date": ds(now.date()), "end_date": end,
                                      "cadence": cadence, "cadence_target": n}), now)?;
        }
        kv_set(conn, "demo_seeded", "1")?;
    }
    deal_scheduled(conn, now.date())?;
    let drawn = hand_draw(conn, now.date(), None, None, false)?;
    Ok(json!({"created": made.len(), "task_ids": made, "drawn": drawn["drawn"]}))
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
            "area": "Health",
            "checkpoints": [{"title": "Mid test", "offset_days": 21, "measure": true}]
        }), now).unwrap();
        let g = r["goal"]["id"].as_i64().unwrap();
        assert_eq!(r["goal"]["end_date"], "2027-01-19");
        assert_eq!(r["baseline_task"]["scheduled_date"], "2026-12-08");
        assert_eq!(r["final_task"]["scheduled_date"], "2027-01-19");
        assert_eq!(r["checkpoints"][0]["scheduled_date"], "2026-12-29");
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
    fn deck_draws_one_past_the_hand_size() {
        let c = conn();
        let now = dt(2026, 12, 9, 10);
        kv_set(&c, "hand_size", "2").unwrap();
        for i in 0..25 {
            create_task(&c, &json!({"title": format!("t{i}")}), now).unwrap();
        }
        hand_draw(&c, now.date(), None, None, false).unwrap();
        for _ in 0..18 {
            assert_eq!(hand_draw(&c, now.date(), None, None, true).unwrap()["drawn"].as_array().unwrap().len(), 1);
        }
        assert_eq!(hand_tasks(&c, now.date()).unwrap().len(), 20);
        assert_eq!(deck(&c, now.date()).unwrap().len(), 5);
    }

    #[test]
    fn returned_cards_wait_in_a_pile_then_go_to_the_bottom() {
        let c = conn();
        let now = dt(2026, 12, 9, 10);
        for t in ["a", "b", "c"] {
            create_task(&c, &json!({"title": t}), now).unwrap();
        }
        hand_draw(&c, now.date(), None, Some(1), true).unwrap(); // a
        hand_return(&c, now, 1).unwrap();
        assert_eq!(returned_pile(&c).unwrap().len(), 1);
        // the next draw is b, not a
        assert_eq!(hand_draw(&c, now.date(), None, None, true).unwrap()["drawn"], json!([2]));
        assert_eq!(deck(&c, now.date()).unwrap().len(), 1);
        returned_to_deck(&c).unwrap();
        assert!(returned_pile(&c).unwrap().is_empty());
        let d: Vec<i64> = deck(&c, now.date()).unwrap().iter().map(|t| t["id"].as_i64().unwrap()).collect();
        assert_eq!(d, [3, 1]); // a went to the bottom
        // picking a card from the pile by hand takes it out of the pile
        hand_return(&c, now, 2).unwrap();
        hand_draw(&c, now.date(), Some(vec![2]), None, true).unwrap();
        assert!(returned_pile(&c).unwrap().is_empty());
    }

    #[test]
    fn scheduled_tasks_are_dealt_on_their_day_only() {
        let c = conn();
        let now = dt(2026, 12, 9, 10);
        create_task(&c, &json!({"title": "today", "scheduled_date": "2026-12-09"}), now).unwrap();
        create_task(&c, &json!({"title": "tomorrow", "scheduled_date": "2026-12-10"}), now).unwrap();
        create_task(&c, &json!({"title": "anytime"}), now).unwrap();
        let v = today_view(&c, now).unwrap();
        let hand: Vec<_> = v["hand"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_string()).collect();
        assert_eq!(hand, ["today"]);
        assert_eq!(v["deck_count"], 1); // tomorrow's is not in the deck
        // returned today, it is not dealt again today
        hand_return(&c, now, 1).unwrap();
        returned_to_deck(&c).unwrap();
        today_view(&c, now).unwrap();
        assert!(hand_tasks(&c, now.date()).unwrap().is_empty());
        // tomorrow both open scheduled tasks are dealt
        let next = dt(2026, 12, 10, 9);
        assert_eq!(today_view(&c, next).unwrap()["hand"].as_array().unwrap().len(), 2);
        // moving one to a later day takes it out of the hand
        patch_task(&c, 2, &json!({"scheduled_date": "2026-12-20"}), next).unwrap();
        assert_eq!(hand_tasks(&c, next.date()).unwrap().len(), 1);
    }

    #[test]
    fn goal_without_tests_is_driven_by_tasks() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        let r = goal_template(&c, &json!({"title": "Get promoted", "weeks": 2, "area": "Work", "tasks": ["Write up wins", {"title": "Talk to manager", "effort": 3}]}), now).unwrap();
        let g = r["goal"]["id"].as_i64().unwrap();
        assert!(r["baseline_task"].is_null() && r["final_task"].is_null());
        assert!(r["goal"]["metric_name"].is_null());
        assert_eq!(r["goal"]["progress"]["tasks_total"], 2);
        assert_eq!(r["tasks"][1]["area"], "Work");
        // finishing every task before the end date leaves it active...
        for t in r["tasks"].as_array().unwrap() {
            complete_task(&c, t["id"].as_i64().unwrap(), None, now).unwrap();
        }
        assert_eq!(get_goal(&c, g, now.date()).unwrap()["status"], "active");
        // ...a task played on or after the end date completes it
        let late = dt(2026, 12, 22, 10);
        let t = create_task(&c, &json!({"title": "Retro", "goal_id": g}), late).unwrap();
        complete_task(&c, t["id"].as_i64().unwrap(), None, late).unwrap();
        assert_eq!(get_goal(&c, g, late.date()).unwrap()["status"], "completed");
        // and a goal can always be completed by hand
        let g2 = goal_template(&c, &json!({"title": "Read more", "weeks": 4}), now).unwrap()["goal"]["id"].as_i64().unwrap();
        assert_eq!(patch_goal(&c, g2, &json!({"status": "completed"}), now).unwrap()["status"], "completed");
        // a measure alone still opts in to tests
        let r = goal_template(&c, &json!({"title": "5k", "weeks": 4, "metric_name": "time"}), now).unwrap();
        assert!(r["final_task"]["measure_prompt"] == 1);
    }

    #[test]
    fn project_steps_are_dealt_in_order_and_clearing_pays() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        give(&c, "ribbon_cutter");
        let p = create_project(&c, &json!({"title": "SR-1042", "area": "Work", "effort": 3,
            "steps": ["Triage", "Agree scope", {"title": "Do the work", "effort": 5}]}), now).unwrap();
        let pid = p["id"].as_i64().unwrap();
        let ids: Vec<i64> = p["steps"].as_array().unwrap().iter().map(|s| s["id"].as_i64().unwrap()).collect();
        assert_eq!(p["steps"][1]["area"], "Work"); // inherited
        assert_eq!(p["steps"][2]["effort"], 5);
        assert_eq!(p["next_step"]["title"], "Triage");
        // only the next step is in the queue
        let titles = |c: &Connection| -> Vec<String> {
            queue(c, now.date(), false).unwrap().as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(titles(&c), ["Triage"]);
        assert_eq!(queue(&c, now.date(), false).unwrap()[0]["path"], json!(["SR-1042"]));
        // reorder: put "Agree scope" first
        move_step(&c, ids[1], -1, now).unwrap();
        assert_eq!(titles(&c), ["Agree scope"]);
        let r = complete_task(&c, ids[1], None, now).unwrap();
        assert!(r["project_cleared"].is_null());
        assert!(r["play"]["steps"].as_array().unwrap().is_empty()); // ribbon cutter waits for the last step
        assert_eq!(titles(&c), ["Triage"]);
        // shelving hides the project from the queue
        patch_project(&c, pid, &json!({"status": "shelved"}), now).unwrap();
        assert!(titles(&c).is_empty());
        patch_project(&c, pid, &json!({"status": "active"}), now).unwrap();
        complete_task(&c, ids[0], None, now).unwrap();
        let coins_before = coins(&c);
        let r = complete_task(&c, ids[2], None, now).unwrap();
        assert_eq!(r["play"]["steps"][0]["joker_id"], "ribbon_cutter");
        assert_eq!(r["project_cleared"]["reward"], 3);
        assert_eq!(coins(&c), coins_before + r["play"]["coins"].as_i64().unwrap() + 3 + r["blind"]["reward"].as_i64().unwrap());
        assert_eq!(get_project(&c, pid, now.date()).unwrap()["status"], "completed");
        assert!(badges(&c).unwrap().as_array().unwrap().iter().any(|b| b["id"] == "project_1" && b["earned"] == true));
        // undoing the last step reopens the project and takes the bonus back
        let before = coins(&c);
        reopen_task(&c, ids[2], now).unwrap();
        let p = get_project(&c, pid, now.date()).unwrap();
        assert_eq!(p["status"], "active");
        assert_eq!(p["reward"], 0);
        assert!(coins(&c) <= before - 3);
        // any-order projects put every step in the queue
        create_project(&c, &json!({"title": "Loose", "in_order": false, "steps": ["x", "y"]}), now).unwrap();
        assert_eq!(titles(&c).len(), 3);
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
    #[test]
    fn steel_sets_stay_in_hand_and_pay_out() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        let t = create_task(&c, &json!({"title": "Pull-ups", "area": "Health", "sets": 3, "effort": 1}), now).unwrap();
        let id = t["id"].as_i64().unwrap();
        // Steel needs sets; Glass needs a due date
        let one = create_task(&c, &json!({"title": "x"}), now).unwrap();
        assert!(patch_task(&c, one["id"].as_i64().unwrap(), &json!({"enhancement": "steel"}), now).is_err());
        assert!(patch_task(&c, one["id"].as_i64().unwrap(), &json!({"enhancement": "glass"}), now).is_err());
        patch_task(&c, id, &json!({"enhancement": "steel"}), now).unwrap();
        hand_draw(&c, now.date(), Some(vec![id]), None, false).unwrap();
        let coins0 = coins(&c);
        let r1 = complete_task(&c, id, None, now).unwrap();
        assert_eq!(r1["play"]["mult"], 2.0); // set 1: +1 Mult (90 chips total stays under the blind)
        assert_eq!(get_task_row(&c, id).unwrap()["status"], "queued");
        assert_eq!(hand_tasks(&c, now.date()).unwrap().len(), 1); // still in hand
        complete_task(&c, id, None, now).unwrap();
        let r3 = complete_task(&c, id, None, now).unwrap();
        assert_eq!(r3["play"]["mult"], 4.0);
        assert_eq!(r3["steel_bonus"], 1);
        assert_eq!(get_task_row(&c, id).unwrap()["status"], "done");
        let earned = coins(&c) - coins0;
        assert_eq!(earned, 3 * scoring::base_coins(1) + 1);
        // reopening undoes every set
        reopen_task(&c, id, now).unwrap();
        assert_eq!(coins(&c), coins0);
        assert_eq!(get_task_row(&c, id).unwrap()["sets_done"], 0);
    }

    #[test]
    fn glass_shatters_when_late() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        let t = create_task(&c, &json!({"title": "Book dentist", "due_date": "2026-12-01", "enhancement": "glass"}), now).unwrap();
        let id = t["id"].as_i64().unwrap();
        let r = complete_task(&c, id, None, now).unwrap();
        assert_eq!(r["play"]["mult"], 1.0);
        assert!(get_task_row(&c, id).unwrap()["enhancement"].is_null());
    }

    #[test]
    fn packs_buff_task_cards_and_areas() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        kv_set(&c, "coins", "50").unwrap();
        let t = create_task(&c, &json!({"title": "Read", "area": "Learning"}), now).unwrap();
        let id = t["id"].as_i64().unwrap();
        shop_state(&c, now.date()).unwrap();
        c.execute("UPDATE shop_packs SET kind='tuneup', size='normal', price=4 WHERE slot=0", []).unwrap();
        c.execute("UPDATE shop_packs SET kind='almanac', size='mega', price=8 WHERE slot=1", []).unwrap();
        let p = pack_buy(&c, now.date(), 0).unwrap();
        assert_eq!(coins(&c), 46);
        let opts = p["open_pack"]["options"].as_array().unwrap().clone();
        assert_eq!(opts.len(), 3);
        // can't buy a second pack while one is open
        assert!(pack_buy(&c, now.date(), 1).is_err());
        let i = opts.iter().position(|o| o["enhancement"] != "steel" && o["enhancement"] != "glass").unwrap();
        assert!(pack_choose(&c, now, i, &json!({})).is_err()); // tools need a task
        pack_choose(&c, now, i, &json!({"task_id": id})).unwrap();
        assert_eq!(get_task_row(&c, id).unwrap()["enhancement"], opts[i]["enhancement"]);
        assert!(pack_state(&c).unwrap().is_null());
        // mega almanac: keep two area pages
        let p = pack_buy(&c, now.date(), 1).unwrap();
        assert_eq!(p["open_pack"]["picks_left"], 2);
        pack_choose(&c, now, 0, &json!({})).unwrap();
        assert!(pack_choose(&c, now, 0, &json!({})).is_err()); // taken
        pack_choose(&c, now, 1, &json!({})).unwrap();
        let levels: i64 = c.query_row("SELECT SUM(level) FROM areas", [], |r| r.get(0)).unwrap();
        assert_eq!(levels, 2);
    }

    #[test]
    fn ghost_jokers_take_no_slot_and_editions_survive_reorder() {
        let c = conn();
        for (i, id) in ["early_bird", "night_owl", "big_fish", "small_wins", "iron_body"].iter().enumerate() {
            c.execute("INSERT INTO owned_jokers(slot,joker_id,edition) VALUES(?1,?2,?3)", params![i as i64, id, if i == 0 { Some("foil") } else { None }]).unwrap();
        }
        assert!(check_joker_room(&c, None).is_err());
        assert!(check_joker_room(&c, Some("ghost")).is_ok());
        add_joker(&c, "midas", Some("ghost")).unwrap();
        assert_eq!(joker_slots(&c), 6);
        let order: Vec<String> = ["midas", "night_owl", "big_fish", "small_wins", "iron_body", "early_bird"].iter().map(|s| s.to_string()).collect();
        jokers_reorder(&c, &order).unwrap();
        let ed: Option<String> = c.query_row("SELECT edition FROM owned_jokers WHERE joker_id='early_bird'", [], |r| r.get(0)).unwrap();
        assert_eq!(ed.as_deref(), Some("foil"));
        shop_sell(&c, 0).unwrap();
        let ed: Option<String> = c.query_row("SELECT edition FROM owned_jokers WHERE joker_id='early_bird'", [], |r| r.get(0)).unwrap();
        assert_eq!(ed.as_deref(), Some("foil"));
    }

    #[test]
    fn habit_goals_count_check_ins_and_streaks() {
        let c = conn();
        let mon = dt(2026, 11, 30, 9); // a Monday
        let g = create_goal(&c, &json!({"title": "Run twice a week", "area": "Health", "start_date": "2026-11-23", "end_date": "2027-01-31",
                                        "cadence": "weekly", "cadence_target": 2}), mon).unwrap();
        let id = g["id"].as_i64().unwrap();
        // last week: two runs
        goal_checkin(&c, id, dt(2026, 11, 24, 9)).unwrap();
        goal_checkin(&c, id, dt(2026, 11, 27, 9)).unwrap();
        // this week: one so far, and only once a day
        let r = goal_checkin(&c, id, mon).unwrap();
        assert!(r["play"]["score"].as_i64().unwrap() > 0);
        assert!(goal_checkin(&c, id, mon).is_err());
        let h = &get_goal(&c, id, mon.date()).unwrap()["habit"];
        assert_eq!((h["count"].as_i64(), h["done"].as_bool(), h["streak"].as_i64()), (Some(1), Some(false), Some(1)));
        goal_checkin(&c, id, dt(2026, 12, 2, 9)).unwrap();
        let h = &get_goal(&c, id, dt(2026, 12, 2, 9).date()).unwrap()["habit"];
        assert_eq!((h["done"].as_bool(), h["streak"].as_i64()), (Some(true), Some(2)));
        // undo takes the score back
        let coins0 = coins(&c);
        goal_checkin_undo(&c, id, dt(2026, 12, 2, 9).date()).unwrap();
        assert!(coins(&c) < coins0);
        // a weekly habit can't ask for more than 7
        assert!(patch_goal(&c, id, &json!({"cadence_target": 8}), mon).is_err());
        // daily habit
        let a = create_goal(&c, &json!({"title": "Apple", "start_date": "2026-11-30", "end_date": "2027-01-31", "cadence": "daily"}), mon).unwrap();
        let aid = a["id"].as_i64().unwrap();
        goal_checkin(&c, aid, mon).unwrap();
        assert!(goal_checkin(&c, aid, mon).is_err());
        assert_eq!(get_goal(&c, aid, mon.date()).unwrap()["habit"]["done"], true);
    }

    #[test]
    fn demo_money_is_limitless_and_deals_tasks() {
        let c = conn();
        let now = dt(2026, 12, 8, 10);
        assert!(demo_generate(&c, now, 5).is_err()); // not a demo table
        kv_set(&c, "demo", "1").unwrap();
        let r = demo_generate(&c, now, 8).unwrap();
        assert_eq!(r["created"], 8);
        assert_eq!(coins(&c), DEMO_COINS);
        assert!(!hand_tasks(&c, now.date()).unwrap().is_empty());
        shop_state(&c, now.date()).unwrap();
        shop_buy(&c, now.date(), 0).unwrap();
        assert_eq!(coins(&c), DEMO_COINS);
        let goals = list_goals(&c, now.date()).unwrap();
        assert_eq!(goals.as_array().unwrap().iter().filter(|g| !g["habit"].is_null()).count(), 2);
    }
}
