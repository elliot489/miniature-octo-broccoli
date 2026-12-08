//! Deliberately basic server-rendered UI. htmx (hx-boost) makes form posts feel instant.

use crate::{api::now, auth, db::*, svc, Shared};
use axum::{
    extract::{Form, Path, Query, Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use chrono::NaiveDate;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fmt::Write;

type F = Form<HashMap<String, String>>;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.2}", v).trim_end_matches('0').to_string()
    }
}
fn fdate(d: &str) -> String {
    NaiveDate::parse_from_str(d, "%Y-%m-%d").map(|d| d.format("%a %-d %b %Y").to_string()).unwrap_or_else(|_| d.to_string())
}
fn safe_next(n: Option<&String>) -> String {
    match n {
        Some(n) if n.starts_with('/') && !n.starts_with("//") => n.clone(),
        _ => "/".into(),
    }
}

/// A one-button POST form.
fn btn(action: &str, fields: &[(&str, &str)], label: &str, class: &str, next: &str) -> String {
    let mut h = format!(r#"<form class="inline" method="post" action="/ui/{action}">"#);
    for (k, v) in fields {
        let _ = write!(h, r#"<input type="hidden" name="{k}" value="{}">"#, esc(v));
    }
    let _ = write!(h, r#"<input type="hidden" name="next" value="{}"><button class="{class}">{label}</button></form>"#, esc(next));
    h
}

fn layout(conn: &Connection, active: &str, body: String) -> Html<String> {
    let t = now().date();
    let score = svc::score_today(conn, t).unwrap_or(json!({}));
    let blind = &score["blind"];
    let target = blind["target"].as_i64().unwrap_or(100).max(1);
    let total = score["total"].as_i64().unwrap_or(0);
    let pct = (100 * total / target).min(100);
    let mut flash = String::new();
    if let Some(e) = kv_get(conn, "flash_err") {
        let _ = conn.execute("DELETE FROM kv WHERE key='flash_err'", []);
        let _ = write!(flash, r#"<div class="err">{}</div>"#, esc(&e));
    }
    if let Some(p) = svc::take_last_play(conn) {
        flash.push_str(&render_play(&p));
    }
    let nav: String = [("/", "Today"), ("/queue", "Queue"), ("/projects", "Projects"), ("/goals", "Goals"), ("/stats", "Stats"), ("/shop", "Shop"), ("/badges", "Badges")]
        .iter()
        .map(|(h, l)| format!(r#"<a href="{h}" class="{}">{l}</a>"#, if *h == active { "on" } else { "" }))
        .collect();
    Html(format!(
        r##"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Balatro Todo</title><link rel="stylesheet" href="/static/app.css"><script src="/static/htmx.min.js"></script></head>
<body hx-boost="true"><header class="top"><nav>{nav}</nav><span class="spacer"></span>
<span class="pill">Ante {ante}</span>
<span class="pill" title="Daily blind">{total} / {target}</span><div class="blind"><i style="width:{pct}%"></i></div>
<span class="pill coin">$ {coins}</span></header><main>{flash}{body}</main></body></html>"##,
        ante = blind["ante"].as_i64().unwrap_or(1),
        coins = svc::coins(conn),
    ))
}

fn render_play(p: &Value) -> String {
    let play = &p["play"];
    let mut h = String::from(r#"<div class="scorebox">"#);
    let _ = write!(h, r#"<div class="dim">{}</div>"#, esc(s(&play["label"])));
    let _ = write!(
        h,
        r#"<div class="eq"><span class="chips">{}</span><span class="op">&times;</span><span class="mult">{}</span><span class="op">=</span><span class="total" style="animation-delay:{}ms">{}</span></div>"#,
        num(play["chips"].as_f64().unwrap_or(0.0)),
        num(play["mult"].as_f64().unwrap_or(1.0)),
        400 + 350 * play["steps"].as_array().map_or(0, |a| a.len()),
        num(play["score"].as_f64().unwrap_or(0.0))
    );
    if let Some(steps) = play["steps"].as_array() {
        for (i, st) in steps.iter().enumerate() {
            let _ = write!(
                h,
                r#"<div class="step" style="animation-delay:{}ms"><b>{}</b> {} &rarr; <span class="chips">{}</span> &times; <span class="mult">{}</span></div>"#,
                300 + 350 * i,
                esc(s(&st["name"])),
                esc(s(&st["label"])),
                num(st["chips"].as_f64().unwrap_or(0.0)),
                num(st["mult"].as_f64().unwrap_or(0.0))
            );
        }
    }
    let _ = write!(h, r#"<div class="dim">+{} coins &middot; day total {}</div>"#, play["coins"], p["day_total"]);
    if p["blind"]["just_beaten"] == true {
        let _ = write!(h, r#"<div class="coin"><b>Blind beaten!</b> +{} coins</div>"#, p["blind"]["reward"]);
    }
    if let Some(pc) = p.get("project_cleared").filter(|v| !v.is_null()) {
        let _ = write!(h, r#"<div class="coin"><b>Project cleared: {}!</b> +{} coins</div>"#, esc(s(&pc["title"])), pc["reward"]);
    }
    for b in p["new_badges"].as_array().into_iter().flatten() {
        let _ = write!(h, r#"<div>&#127942; New badge: <b class="rtxt-{}">{}</b> &ndash; {}</div>"#, s(&b["rarity"]), esc(s(&b["name"])), esc(s(&b["description"])));
    }
    h.push_str("</div>");
    h
}

fn joker_card(j: &Value, extra: &str) -> String {
    format!(
        r#"<div class="joker r-{r}"><b>{n}</b><span class="rtxt-{r}" style="font-size:11px;text-transform:uppercase">{r}</span><span class="dim">{d}</span>{extra}</div>"#,
        r = s(&j["rarity"]),
        n = esc(s(&j["name"])),
        d = esc(s(&j["description"]))
    )
}

fn meter(name: &str, a: &Value, color: &str) -> String {
    if a.is_null() {
        return String::new();
    }
    format!(
        r#"<div class="gta" style="color:{color}"><div class="head"><span>{name}</span><span class="lvl">LVL {}</span></div>
<div class="bar"><i style="width:{}%;background:{color}"></i></div><div class="xp" title="{} points to next level"><i style="width:{}%"></i></div></div>"#,
        a["level"],
        a["meter"].as_f64().unwrap_or(0.0),
        num(a["points_to_next"].as_f64().unwrap_or(0.0)),
        (a["level_progress"].as_f64().unwrap_or(0.0) * 100.0).round()
    )
}

fn radar_svg(r: &Value) -> String {
    let axes = r["axes"].as_array().cloned().unwrap_or_default();
    let n = axes.len().max(3);
    let (cx, cy, rad) = (170.0_f64, 160.0_f64, 110.0_f64);
    let pt = |i: usize, f: f64| {
        let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::TAU / n as f64;
        (cx + rad * f * a.cos(), cy + rad * f * a.sin())
    };
    let poly = |f: &dyn Fn(usize) -> f64| (0..n).map(|i| { let (x, y) = pt(i, f(i)); format!("{x:.1},{y:.1}") }).collect::<Vec<_>>().join(" ");
    let mut h = String::from(r##"<svg viewBox="0 0 340 320" width="100%" style="max-width:420px">"##);
    for ring in [0.25, 0.5, 0.75, 1.0] {
        let _ = write!(h, r##"<polygon points="{}" fill="none" stroke="#2c4a3e" stroke-width="1.5"/>"##, poly(&|_| ring));
    }
    for i in 0..n {
        let (x, y) = pt(i, 1.0);
        let _ = write!(h, r##"<line x1="{cx}" y1="{cy}" x2="{x:.1}" y2="{y:.1}" stroke="#2c4a3e"/>"##);
        if let Some(a) = axes.get(i) {
            let (lx, ly) = pt(i, 1.2);
            let _ = write!(h, r##"<text x="{lx:.1}" y="{ly:.1}" fill="{}" font-size="12" font-weight="800" text-anchor="middle" dominant-baseline="middle">{}</text>"##, esc(s(&a["color"])), esc(s(&a["name"])));
        }
    }
    let _ = write!(
        h,
        r##"<polygon points="{}" fill="#f5b73d55" stroke="#f5b73d" stroke-width="3" stroke-linejoin="round"/>"##,
        poly(&|i| axes.get(i).and_then(|a| a["value"].as_f64()).unwrap_or(0.0).max(2.0) / 100.0)
    );
    for (i, a) in axes.iter().enumerate() {
        let (x, y) = pt(i, a["value"].as_f64().unwrap_or(0.0).max(2.0) / 100.0);
        let _ = write!(h, r##"<circle cx="{x:.1}" cy="{y:.1}" r="4" fill="{}"/>"##, esc(s(&a["color"])));
    }
    h.push_str("</svg>");
    h
}

// ------------------------------------------------------------------ pages

fn task_card(t: &Value, next: &str, in_hand: bool) -> String {
    let id = t["id"].to_string();
    let done = t["status"] == "done";
    let path = t["path"].as_array().map(|a| a.iter().map(|p| esc(s(p))).collect::<Vec<_>>().join(" &rsaquo; ")).unwrap_or_default();
    let mut h = format!(r#"<div class="card {}"><div class="row"><span class="eff">{}</span><span class="tag">{}</span></div><h4>{}</h4>"#,
        if done { "done" } else { "" }, t["effort"], esc(s(&t["area"])), esc(s(&t["title"])));
    if !path.is_empty() {
        let _ = write!(h, "<small>{path}</small>");
    }
    if let Some(d) = t["due_date"].as_str() {
        let _ = write!(h, "<small>due {}</small>", fdate(d));
    }
    h.push_str(r#"<div class="row" style="margin-top:auto">"#);
    if done {
        h.push_str(&btn("reopen", &[("id", &id)], "Undo", "sec sm", next));
    } else {
        let measure = t["measure_prompt"] == 1;
        let _ = write!(h, r#"<form class="inline" method="post" action="/ui/complete"><input type="hidden" name="id" value="{id}"><input type="hidden" name="next" value="{}">"#, esc(next));
        if measure {
            let _ = write!(h, r#"<input type="number" step="any" name="value" placeholder="result" required>"#);
        }
        h.push_str(r#"<button class="green">Play</button></form>"#);
        if in_hand {
            h.push_str(&btn("return", &[("id", &id)], "Return", "sec sm", next));
        }
    }
    h.push_str("</div></div>");
    h
}

async fn page_today(State(st): State<Shared>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let v = svc::today_view(&conn, now()).unwrap_or(json!({}));
    let mut b = String::new();
    // jokers
    b.push_str(r#"<h2>Jokers</h2><div class="jokers">"#);
    let owned = v["jokers"].as_array().cloned().unwrap_or_default();
    for i in 0..5 {
        match owned.get(i) {
            Some(j) => b.push_str(&joker_card(j, "")),
            None => b.push_str(r#"<div class="joker empty">empty slot</div>"#),
        }
    }
    b.push_str("</div>");
    // hand
    let hand = v["hand"].as_array().cloned().unwrap_or_default();
    let open = hand.iter().filter(|t| t["status"] == "queued").count() as i64;
    let size = v["hand_size"].as_i64().unwrap_or(5);
    let _ = write!(b, r#"<h2>Hand ({open}/{size}) {}</h2><div class="grid">"#, btn("draw", &[], "Draw to fill", "blue sm", "/"));
    for t in &hand {
        b.push_str(&task_card(t, "/", true));
    }
    if hand.is_empty() {
        b.push_str(r#"<div class="dim">Your hand is empty. Nothing is scheduled for today unless you draw it from the queue.</div>"#);
    }
    b.push_str("</div>");
    // projects in play
    let projects = v["projects"].as_array().cloned().unwrap_or_default();
    if !projects.is_empty() {
        b.push_str(r#"<h2>Projects <a href="/projects" style="font-size:12px">[all]</a></h2><div class="panel">"#);
        for p in &projects {
            b.push_str(&project_summary(p, "/"));
        }
        b.push_str("</div>");
    }
    // meters + queue preview
    let stats = &v["stats"];
    let _ = write!(b, r#"<div class="two"><div class="panel"><h2 style="margin-top:0">Vitals</h2>{}{}</div>"#, meter("HEALTH", &stats["health"], "#e8554e"), meter("FOCUS", &stats["focus"], "#4da3ff"));
    b.push_str(r#"<div class="panel"><h2 style="margin-top:0">Next in queue</h2>"#);
    for t in v["queue_preview"].as_array().into_iter().flatten() {
        let _ = write!(b, r#"<div class="line"><span class="eff">{}</span> {} {}</div>"#, t["effort"], esc(s(&t["title"])), btn("draw_one", &[("id", &t["id"].to_string())], "Draw", "sec sm", "/"));
    }
    b.push_str("</div></div>");
    layout(&conn, "/", b)
}

fn progress_bar(done: i64, total: i64) -> String {
    let pct = if total > 0 { 100 * done / total } else { 0 };
    format!(r#"<div class="blind proj" title="{done} of {total} steps"><i style="width:{pct}%"></i></div><span class="pill">{done} / {total}</span>"#)
}

/// One line per project: progress plus the step that is up next.
fn project_summary(p: &Value, next: &str) -> String {
    let mut h = format!(r#"<div class="line projline"><b><a href="/projects#p{}">{}</a></b>"#, p["id"], esc(s(&p["title"])));
    h.push_str(&progress_bar(p["steps_done"].as_i64().unwrap_or(0), p["steps_total"].as_i64().unwrap_or(0)));
    let ns = &p["next_step"];
    if ns.is_null() {
        h.push_str(r#"<span class="dim">no open steps</span>"#);
    } else {
        let _ = write!(h, r#"<span class="dim">next:</span> <span class="eff">{}</span> {}"#, ns["effort"], esc(s(&ns["title"])));
        h.push_str(&btn("draw_one", &[("id", &ns["id"].to_string())], "Draw", "blue sm", next));
    }
    h.push_str("</div>");
    h
}

fn queue_row(t: &Value, next: &str) -> String {
    let id = t["id"].to_string();
    let path = t["path"].as_array().map(|a| a.iter().map(|p| esc(s(p))).collect::<Vec<_>>().join(" &rsaquo; ")).unwrap_or_default();
    let mut h = format!(r#"<div class="line"><span class="eff">{}</span><b>{}</b>"#, t["effort"], esc(s(&t["title"])));
    if !path.is_empty() {
        let _ = write!(h, r#"<span class="dim">in {path}</span>"#);
    }
    if !s(&t["area"]).is_empty() {
        let _ = write!(h, r#"<span class="tag">{}</span>"#, esc(s(&t["area"])));
    }
    if let Some(d) = t["scheduled_date"].as_str() {
        let _ = write!(h, r#"<span class="tag">&#128197; {}{}</span>"#, fdate(d), if t["anchor_goal_id"].is_null() { "" } else { " (follows goal)" });
    }
    if let Some(d) = t["due_date"].as_str() {
        let _ = write!(h, r#"<span class="tag" style="color:{}">due {}</span>"#, if t["overdue"] == true { "var(--red)" } else { "inherit" }, fdate(d));
    }
    h.push_str(&btn("draw_one", &[("id", &id)], "Draw", "blue sm", next));
    h.push_str(&btn("top", &[("id", &id)], "Top", "sec sm", next));
    h.push_str(&btn("drop", &[("id", &id)], "Drop", "red sm", next));
    h.push_str("</div>");
    h
}

fn tree_html(nodes: &[Value], next: &str, root: bool) -> String {
    let mut h = format!(r#"<ul class="tree{}">"#, if root { " root" } else { "" });
    for n in nodes {
        let id = n["id"].to_string();
        let status = s(&n["status"]);
        let kids = n["subtasks"].as_array().cloned().unwrap_or_default();
        let _ = write!(h, r#"<li class="t {status}"><div class="line"><span class="eff">{}</span><b>{}</b>"#, n["effort"], esc(s(&n["title"])));
        if !kids.is_empty() {
            let _ = write!(h, r#"<span class="tag">{}/{}</span>"#, n["progress"]["done"], n["progress"]["total"]);
        }
        if let Some(d) = n["scheduled_date"].as_str() {
            let _ = write!(h, r#"<span class="tag">&#128197; {}</span>"#, fdate(d));
        }
        match status {
            "queued" => {
                let _ = write!(h, r#"<form class="inline" method="post" action="/ui/add_task"><input type="hidden" name="parent_id" value="{id}"><input type="hidden" name="next" value="{}"><input name="title" placeholder="+ subtask" size="12"></form>"#, esc(next));
                h.push_str(&btn("drop", &[("id", &id)], "Drop", "red sm", next));
            }
            "dropped" => h.push_str(&btn("restore", &[("id", &id)], "Restore", "sec sm", next)),
            _ => {}
        }
        h.push_str("</div>");
        if !kids.is_empty() {
            h.push_str(&tree_html(&kids, next, false));
        }
        h.push_str("</li>");
    }
    h.push_str("</ul>");
    h
}

fn area_options(conn: &Connection, with_blank: bool) -> String {
    let mut o = String::new();
    if with_blank {
        o.push_str(r#"<option value="">(none)</option>"#);
    }
    for a in svc::list_areas(conn).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default() {
        let _ = write!(o, "<option>{}</option>", esc(s(&a["name"])));
    }
    o
}

async fn page_queue(State(st): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let today = now().date();
    let all = svc::queue(&conn, today, false).unwrap_or(json!([]));
    let all = all.as_array().cloned().unwrap_or_default();
    let (ready, later): (Vec<_>, Vec<_>) = all.into_iter().partition(|t| t["ready"] == true);
    let mut b = format!(
        r#"<h2>Add a task</h2><form class="panel formgrid" method="post" action="/ui/add_task"><input type="hidden" name="next" value="/queue">
<label>Title<input name="title" required></label><label>Effort (1-5)<select name="effort"><option>1</option><option selected>2</option><option>3</option><option>4</option><option>5</option></select></label>
<label>Area<select name="area">{}</select></label><label>Start on (optional)<input type="date" name="scheduled_date"></label><label>Due (optional)<input type="date" name="due_date"></label>
<button>Add to queue</button></form>"#,
        area_options(&conn, true)
    );
    let _ = write!(b, "<h2>Queue ({} ready)</h2><div class=\"panel\">", ready.len());
    for t in &ready {
        b.push_str(&queue_row(t, "/queue"));
    }
    if ready.is_empty() {
        b.push_str(r#"<span class="dim">Nothing queued.</span>"#);
    }
    b.push_str("</div>");
    if !later.is_empty() {
        b.push_str("<h2>Scheduled for later</h2><div class=\"panel\">");
        for t in &later {
            b.push_str(&queue_row(t, "/queue"));
        }
        b.push_str("</div>");
    }
    let show_dropped = q.get("dropped").map_or(false, |v| v == "1");
    let tree = svc::task_tree(&conn, show_dropped).unwrap_or(json!([]));
    let _ = write!(b, r#"<h2>Tasks &amp; subtasks <a href="/queue?dropped={}" style="font-size:12px">[{} dropped]</a></h2><div class="panel">{}</div>"#,
        if show_dropped { 0 } else { 1 }, if show_dropped { "hide" } else { "show" }, tree_html(tree.as_array().unwrap(), "/queue", true));
    layout(&conn, "/queue", b)
}

async fn page_goals(State(st): State<Shared>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let today = now().date();
    let mut b = format!(
        r#"<h2>New goal</h2><form class="panel formgrid" method="post" action="/ui/goal_add"><input type="hidden" name="next" value="/goals">
<label>Goal<input name="title" placeholder="Get promoted" required></label><label>Start<input type="date" name="start_date" value="{today}"></label>
<label>Weeks<input type="number" name="weeks" value="6" min="1"></label><label>Area<select name="area">{}</select></label>
<label>Kind<select name="tests"><option value="0">Tasks only</option><option value="1">Number-based: test at start and end</option></select></label>
<label>Measure (number-based)<input name="metric_name" placeholder="max pull-ups"></label>
<label>Unit<input name="metric_unit" placeholder="reps"></label><label>Target<input type="number" step="any" name="target_value"></label>
<button>Create goal</button></form>
<p class="dim">A goal runs between its dates and gathers the tasks you link to it. A number-based goal also gets a baseline test on day one and a final test on the last day (both ask for your result); move the goal's dates and the tests move with them. A goal completes when its last task is played on or after its end date, or when you mark it complete.</p>"#,
        area_options(&conn, true)
    );
    for g in svc::list_goals(&conn, today).unwrap_or(json!([])).as_array().unwrap() {
        let gid = g["id"].to_string();
        let active = g["status"] == "active";
        let _ = write!(b, r#"<div class="panel"><div class="line"><h3 style="margin:0">{}</h3><span class="tag">{}</span>"#, esc(s(&g["title"])), esc(s(&g["status"])));
        if !s(&g["area"]).is_empty() {
            let _ = write!(b, r#"<span class="tag">{}</span>"#, esc(s(&g["area"])));
        }
        if let (Some(d), true) = (g["days_left"].as_i64(), active) {
            let _ = write!(b, r#"<span class="dim">{} days left &middot; {}% of time used</span>"#, d, g["time_elapsed_pct"]);
        }
        let _ = write!(b, r#"<span class="tag">{}/{} tasks</span><span class="spacer"></span>"#, g["progress"]["tasks_done"], g["progress"]["tasks_total"]);
        if active {
            b.push_str(&btn("goal_status", &[("id", &gid), ("status", "completed")], "Complete", "green sm", "/goals"));
            b.push_str(&btn("goal_status", &[("id", &gid), ("status", "abandoned")], "Abandon", "sec sm", "/goals"));
        } else {
            b.push_str(&btn("goal_status", &[("id", &gid), ("status", "active")], "Reopen", "sec sm", "/goals"));
        }
        b.push_str("</div>");
        let _ = write!(
            b,
            r#"<form class="inline" method="post" action="/ui/goal_dates" style="margin:6px 0"><input type="hidden" name="id" value="{gid}"><input type="hidden" name="next" value="/goals">
<label style="flex-direction:row;align-items:center;gap:6px">Dates <input type="date" name="start_date" value="{}"> to <input type="date" name="end_date" value="{}"></label><button class="sec sm">Update{}</button></form>"#,
            s(&g["start_date"]),
            s(&g["end_date"]),
            if g["metric_name"].is_null() { "" } else { " (tests follow)" }
        );
        if !g["metric_name"].is_null() {
            let ms = g["measurements"].as_array().cloned().unwrap_or_default();
            let vals: Vec<String> = ms.iter().map(|m| num(m["value"].as_f64().unwrap_or(0.0))).collect();
            let _ = write!(b, r#"<div>{}: <b>{}</b> {} {}</div>"#, esc(s(&g["metric_name"])), if vals.is_empty() { "no results yet".into() } else { vals.join(" &rarr; ") }, esc(s(&g["metric_unit"])),
                g["target_value"].as_f64().map(|t| format!("(target {})", num(t))).unwrap_or_default());
            let _ = write!(b, r#"<form class="inline" method="post" action="/ui/goal_measure"><input type="hidden" name="id" value="{gid}"><input type="hidden" name="next" value="/goals"><input type="number" step="any" name="value" placeholder="log result" required><button class="sec sm">Log</button></form>"#);
        }
        b.push_str(r#"<div class="tl">"#);
        for t in g["tasks"].as_array().into_iter().flatten().filter(|t| t["status"] != "dropped") {
            let _ = write!(b, r#"<div class="ev"><span class="d">{}</span><span class="eff">{}</span> {} {}</div>"#,
                t["scheduled_date"].as_str().map(fdate).unwrap_or_else(|| "any time".into()), t["effort"],
                if t["status"] == "done" { format!("<s>{}</s>", esc(s(&t["title"]))) } else { esc(s(&t["title"])) },
                if t["status"] == "queued" && t["measure_prompt"] == 1 { r#"<span class="tag">records result</span>"# } else { "" });
        }
        b.push_str("</div>");
        if active {
            let _ = write!(b, r#"<form class="inline" method="post" action="/ui/add_task"><input type="hidden" name="goal_id" value="{gid}"><input type="hidden" name="area" value="{}"><input type="hidden" name="next" value="/goals"><input name="title" placeholder="+ task for this goal" required><select name="effort"><option>1</option><option selected>2</option><option>3</option><option>4</option><option>5</option></select><button class="sec sm">Add to queue</button></form>"#, esc(s(&g["area"])));
        }
        b.push_str("</div>");
    }
    layout(&conn, "/goals", b)
}

fn effort_select(sel: i64) -> String {
    (1..=5).map(|e| format!("<option{}>{e}</option>", if e == sel { " selected" } else { "" })).collect()
}

async fn page_projects(State(st): State<Shared>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let today = now().date();
    let mut b = format!(
        r#"<h2>New project</h2><form class="panel formgrid" method="post" action="/ui/project_add"><input type="hidden" name="next" value="/projects">
<label>Project<input name="title" placeholder="SR-1042 printer fleet" required></label><label>Area<select name="area">{}</select></label>
<label>Effort per step<select name="effort">{}</select></label><label>Due (optional)<input type="date" name="due_date"></label>
<label>Steps<select name="in_order"><option value="1">In order: one at a time</option><option value="0">Any order</option></select></label>
<label style="grid-column:1/-1">Steps, one per line<textarea name="steps" rows="4" placeholder="Triage the request&#10;Agree scope with the customer&#10;Do the work&#10;Test and close"></textarea></label>
<button>Create project</button></form>
<p class="dim">A project is a deck of steps. Each step is a card that scores like any task. In order, only the next step joins your queue; play it and the one after it is dealt. Clear the last step for a bonus.</p>"#,
        area_options(&conn, true),
        effort_select(2)
    );
    let all = svc::list_projects(&conn, today, None).unwrap_or(json!([]));
    let all = all.as_array().cloned().unwrap_or_default();
    if all.is_empty() {
        b.push_str(r#"<div class="dim">No projects yet.</div>"#);
    }
    for p in &all {
        b.push_str(&project_panel(p));
    }
    layout(&conn, "/projects", b)
}

fn project_panel(p: &Value) -> String {
    let pid = p["id"].to_string();
    let status = s(&p["status"]);
    let next = "/projects";
    let mut h = format!(r#"<div class="panel project {status}" id="p{pid}"><div class="line"><h3 style="margin:0">{}</h3>"#, esc(s(&p["title"])));
    if !s(&p["area"]).is_empty() {
        let _ = write!(h, r#"<span class="tag">{}</span>"#, esc(s(&p["area"])));
    }
    if status != "active" {
        let _ = write!(h, r#"<span class="tag">{status}</span>"#);
    }
    if p["in_order"] == 0 {
        h.push_str(r#"<span class="tag">any order</span>"#);
    }
    if let (Some(d), Some(left)) = (p["due_date"].as_str(), p["days_left"].as_i64()) {
        let _ = write!(h, r#"<span class="tag" style="color:{}">due {}</span>"#, if left < 0 && status == "active" { "var(--red)" } else { "inherit" }, fdate(d));
    }
    h.push_str(r#"<span class="spacer"></span>"#);
    match status {
        "active" => {
            h.push_str(&btn("project_status", &[("id", &pid), ("status", "shelved")], "Shelve", "sec sm", next));
            h.push_str(&btn("project_status", &[("id", &pid), ("status", "completed")], "Close", "sec sm", next));
        }
        "shelved" => h.push_str(&btn("project_status", &[("id", &pid), ("status", "active")], "Resume", "green sm", next)),
        _ => {}
    }
    h.push_str("</div>");
    let _ = write!(h, r#"<div class="line" style="margin:8px 0">{}</div>"#, progress_bar(p["steps_done"].as_i64().unwrap_or(0), p["steps_total"].as_i64().unwrap_or(0)));
    if status == "completed" && p["reward"].as_i64().unwrap_or(0) > 0 {
        let _ = write!(h, r#"<div class="coin"><b>Cleared</b> for +{} coins</div>"#, p["reward"]);
    }
    h.push_str(r#"<ol class="steps">"#);
    for st in p["steps"].as_array().into_iter().flatten() {
        let sid = st["id"].to_string();
        let sst = s(&st["status"]);
        let is_next = st["id"] == p["next_step"]["id"];
        let locked = sst == "queued" && st["unlocked"] != true;
        let cls = if is_next { "next" } else if locked { "locked" } else { sst };
        let _ = write!(h, r#"<li class="pstep {sst} {cls}"><span class="num">{}</span><span class="eff">{}</span><b>{}</b>"#,
            if sst == "dropped" { "&ndash;".to_string() } else { st["step"].to_string() }, st["effort"], esc(s(&st["title"])));
        if locked {
            h.push_str(r#"<span class="dim" title="waits for the step before it">&#128274;</span>"#);
        }
        h.push_str(r#"<span class="spacer"></span>"#);
        match sst {
            "queued" if status == "active" => {
                if !locked {
                    h.push_str(&btn("draw_one", &[("id", &sid)], "Draw", "blue sm", next));
                    let _ = write!(h, r#"<form class="inline" method="post" action="/ui/complete"><input type="hidden" name="id" value="{sid}"><input type="hidden" name="next" value="{next}"><button class="green sm">Play</button></form>"#);
                }
                h.push_str(&btn("step_move", &[("id", &sid), ("dir", "-1")], "&uarr;", "sec sm", next));
                h.push_str(&btn("step_move", &[("id", &sid), ("dir", "1")], "&darr;", "sec sm", next));
                h.push_str(&btn("drop", &[("id", &sid)], "Drop", "red sm", next));
            }
            "done" => h.push_str(&btn("reopen", &[("id", &sid)], "Undo", "sec sm", next)),
            "dropped" if status != "completed" => h.push_str(&btn("restore", &[("id", &sid)], "Restore", "sec sm", next)),
            _ => {}
        }
        h.push_str("</li>");
    }
    h.push_str("</ol>");
    if status != "shelved" {
        let _ = write!(h, r#"<form class="inline" method="post" action="/ui/project_steps"><input type="hidden" name="id" value="{pid}"><input type="hidden" name="next" value="{next}#p{pid}"><input name="steps" placeholder="+ step" required size="28"><select name="effort">{}</select><button class="sec sm">Add step</button></form>"#, effort_select(2));
    }
    h.push_str("</div>");
    h
}

async fn page_stats(State(st): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let today = now().date();
    let days: i64 = q.get("days").and_then(|d| d.parse().ok()).unwrap_or(30);
    let stats = svc::stats(&conn, today).unwrap_or(json!({}));
    let mut b = format!(r#"<div class="two"><div class="panel"><h2 style="margin-top:0">Vitals</h2>{}{}<h2>Areas</h2>"#, meter("HEALTH", &stats["health"], "#e8554e"), meter("FOCUS", &stats["focus"], "#4da3ff"));
    for a in stats["areas"].as_array().into_iter().flatten() {
        b.push_str(&meter(&esc(s(&a["name"])).to_uppercase(), a, s(&a["color"])));
    }
    let _ = write!(b, r#"</div><div class="panel"><h2 style="margin-top:0">Balance &middot; {}</h2><p>{}</p>{}</div></div>"#,
        format!("last {days} days"),
        [7, 30, 90].iter().map(|d| format!(r#"<a href="/stats?days={d}" class="btn sec sm">{d}d</a> "#)).collect::<String>(),
        radar_svg(&svc::radar(&conn, today, days).unwrap_or(json!({}))));
    b.push_str(r#"<h2>Daily score</h2><div class="panel"><table><tr><th>Date</th><th>Score</th><th>Blind</th><th>Plays</th></tr>"#);
    for r in svc::score_history(&conn, 14, today).unwrap_or(json!([])).as_array().unwrap().iter().rev() {
        let _ = write!(b, "<tr><td>{}</td><td><b>{}</b></td><td>{}</td><td>{}</td></tr>", fdate(s(&r["date"])), r["score"], if r["beaten"] == 1 { "&#10003; beaten" } else if s(&r["date"]) == today.to_string() { "in progress" } else { "missed" }, r["plays"]);
    }
    b.push_str("</table></div>");
    layout(&conn, "/stats", b)
}

async fn page_shop(State(st): State<Shared>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let today = now().date();
    let _ = conn.execute_batch("BEGIN");
    let shop = svc::shop_state(&conn, today).unwrap_or(json!({}));
    let _ = conn.execute_batch("COMMIT");
    let coins = shop["coins"].as_i64().unwrap_or(0);
    let mut b = format!(r#"<h2>Shop &middot; <span class="coin">$ {coins}</span> {}</h2><div class="grid">"#, btn("shop_reroll", &[], &format!("Reroll ${}", shop["reroll_cost"]), "sec sm", "/shop"));
    for it in shop["items"].as_array().into_iter().flatten() {
        let extra = if it["sold"] == 1 {
            r#"<span class="dim">sold</span>"#.to_string()
        } else {
            btn("shop_buy", &[("slot", &it["slot"].to_string())], &format!("Buy ${}", it["price"]), if coins >= it["price"].as_i64().unwrap_or(99) { "green sm" } else { "sec sm" }, "/shop")
        };
        b.push_str(&joker_card(it, &extra));
    }
    b.push_str(r#"</div><h2>Your jokers (order matters: they fire left to right)</h2><div class="jokers">"#);
    let owned = shop["jokers"].as_array().cloned().unwrap_or_default();
    for i in 0..5 {
        match owned.get(i) {
            Some(j) => {
                let slot = j["slot"].to_string();
                let extra = format!(
                    r#"<div class="row">{}{}{}</div>"#,
                    btn("joker_move", &[("slot", &slot), ("dir", "-1")], "&larr;", "sec sm", "/shop"),
                    btn("joker_move", &[("slot", &slot), ("dir", "1")], "&rarr;", "sec sm", "/shop"),
                    btn("shop_sell", &[("slot", &slot)], &format!("Sell ${}", j["sell_value"]), "red sm", "/shop")
                );
                b.push_str(&joker_card(j, &extra));
            }
            None => b.push_str(r#"<div class="joker empty">empty slot</div>"#),
        }
    }
    b.push_str("</div>");
    layout(&conn, "/shop", b)
}

async fn page_badges(State(st): State<Shared>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let mut b = String::from(r#"<h2>Badges</h2><div class="row" style="gap:12px">"#);
    for bd in svc::badges(&conn).unwrap().as_array().unwrap() {
        let r = s(&bd["rarity"]);
        let _ = write!(
            b,
            r#"<div class="badge r-{r} {}" title="{}"><i class="rtxt-{r}">&#9824;</i>{}<span class="dim" style="font-weight:400">{}</span></div>"#,
            if bd["earned"] == true { "" } else { "locked" },
            esc(s(&bd["description"])),
            esc(s(&bd["name"])),
            esc(s(&bd["description"]))
        );
    }
    b.push_str("</div>");
    layout(&conn, "/badges", b)
}

// ------------------------------------------------------------------ actions

fn id_of(f: &HashMap<String, String>, k: &str) -> svc::R<i64> {
    f.get(k).and_then(|v| v.parse().ok()).ok_or(svc::Err::Bad(format!("missing {k}")))
}

fn put(v: &mut Value, f: &HashMap<String, String>, keys: &[&str]) {
    for k in keys {
        if let Some(x) = f.get(*k) {
            if !x.is_empty() {
                v[*k] = json!(x);
            }
        }
    }
}

fn run_action(conn: &Connection, action: &str, f: &HashMap<String, String>) -> svc::R<()> {
    let n = now();
    let t = n.date();
    match action {
        "add_task" => {
            let mut b = json!({});
            put(&mut b, f, &["title", "parent_id", "goal_id", "effort", "area", "scheduled_date", "due_date"]);
            svc::create_task(conn, &b, n)?;
        }
        "complete" => {
            let v = f.get("value").and_then(|v| v.parse::<f64>().ok());
            svc::complete_task(conn, id_of(f, "id")?, v, n)?;
        }
        "reopen" => {
            svc::reopen_task(conn, id_of(f, "id")?, n)?;
        }
        "draw" => {
            svc::hand_draw(conn, t, None, None, false)?;
        }
        "draw_one" => {
            svc::hand_draw(conn, t, Some(vec![id_of(f, "id")?]), None, false)?;
        }
        "return" => {
            svc::hand_return(conn, t, id_of(f, "id")?)?;
        }
        "top" => {
            svc::queue_move(conn, id_of(f, "id")?, None, true)?;
        }
        "drop" => {
            svc::drop_task(conn, id_of(f, "id")?, true, n)?;
        }
        "restore" => {
            svc::restore_task(conn, id_of(f, "id")?, n)?;
        }
        "project_add" => {
            let mut b = json!({});
            put(&mut b, f, &["title", "area", "due_date", "effort"]);
            b["in_order"] = json!(f.get("in_order").map_or(true, |v| v != "0"));
            b["steps"] = json!(f.get("steps").map(|x| x.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>()).unwrap_or_default());
            svc::create_project(conn, &b, n)?;
        }
        "project_steps" => {
            let steps: Vec<&str> = f.get("steps").map(|x| x.lines().map(str::trim).filter(|l| !l.is_empty()).collect()).unwrap_or_default();
            let effort = f.get("effort").and_then(|e| e.parse().ok());
            svc::add_steps(conn, id_of(f, "id")?, &json!(steps), effort, n)?;
        }
        "project_status" => {
            svc::patch_project(conn, id_of(f, "id")?, &json!({"status": f.get("status")}), n)?;
        }
        "step_move" => {
            let dir: i64 = f.get("dir").and_then(|d| d.parse().ok()).unwrap_or(0);
            svc::move_step(conn, id_of(f, "id")?, dir, n)?;
        }
        "goal_status" => {
            svc::patch_goal(conn, id_of(f, "id")?, &json!({"status": f.get("status")}), n)?;
        }
        "goal_add" => {
            let mut b = json!({});
            put(&mut b, f, &["title", "start_date", "metric_name", "metric_unit", "target_value", "area"]);
            b["weeks"] = json!(f.get("weeks").and_then(|w| w.parse::<i64>().ok()).unwrap_or(6));
            b["tests"] = json!(f.get("tests").map_or(false, |v| v == "1"));
            svc::goal_template(conn, &b, n)?;
        }
        "goal_dates" => {
            let mut b = json!({});
            put(&mut b, f, &["start_date", "end_date"]);
            svc::patch_goal(conn, id_of(f, "id")?, &b, n)?;
        }
        "goal_measure" => {
            let v = f.get("value").and_then(|v| v.parse::<f64>().ok());
            svc::add_measurement(conn, id_of(f, "id")?, &json!({"value": v, "label": "manual"}), n)?;
        }
        "shop_buy" => {
            svc::shop_buy(conn, t, id_of(f, "slot")?)?;
        }
        "shop_sell" => {
            svc::shop_sell(conn, id_of(f, "slot")?)?;
        }
        "shop_reroll" => {
            svc::shop_reroll(conn, t)?;
        }
        "joker_move" => {
            let slot = id_of(f, "slot")? as usize;
            let dir: i64 = f.get("dir").and_then(|d| d.parse().ok()).unwrap_or(0);
            let mut ids: Vec<String> = svc::owned_jokers(conn)?.into_iter().map(|j| j.id).collect();
            let to = slot as i64 + dir;
            if slot < ids.len() && to >= 0 && (to as usize) < ids.len() {
                ids.swap(slot, to as usize);
                svc::jokers_reorder(conn, &ids)?;
            }
        }
        _ => return Err(svc::Err::NotFound(format!("unknown action {action}"))),
    }
    Ok(())
}

async fn do_action(State(st): State<Shared>, Path(action): Path<String>, Form(f): F) -> Redirect {
    let conn = st.db.lock().unwrap();
    let _ = conn.execute_batch("BEGIN IMMEDIATE");
    match run_action(&conn, &action, &f) {
        Ok(()) => {
            let _ = conn.execute_batch("COMMIT");
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            let _ = kv_set(&conn, "flash_err", &e.to_string());
        }
    }
    Redirect::to(&safe_next(f.get("next")))
}

// ------------------------------------------------------------------ auth

fn cookie_token(h: &HeaderMap) -> Option<String> {
    h.get(header::COOKIE)?.to_str().ok()?.split(';').find_map(|c| c.trim().strip_prefix("bt_session=").map(String::from))
}

async fn web_auth(State(st): State<Shared>, req: Request, next: Next) -> Response {
    let ok = cookie_token(req.headers()).map_or(false, |t| auth::session_ok(&st.db.lock().unwrap(), &t));
    if ok {
        next.run(req).await
    } else {
        Redirect::to("/login").into_response()
    }
}

fn login_page(msg: &str) -> Html<String> {
    Html(format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Balatro Todo</title><link rel="stylesheet" href="/static/app.css"></head>
<body><main style="max-width:360px;margin-top:12vh"><h1>Balatro Todo</h1>{}<form class="panel" method="post" action="/login" style="display:flex;gap:8px;flex-direction:column"><input type="password" name="password" placeholder="Password" autofocus><button>Enter</button></form></main></body></html>"#,
        if msg.is_empty() { String::new() } else { format!(r#"<div class="err">{}</div>"#, esc(msg)) }
    ))
}

async fn login_get(State(st): State<Shared>) -> Html<String> {
    login_page(if st.web_password.is_none() { "Web login is disabled: start the server with BT_PASSWORD set." } else { "" })
}

async fn login_post(State(st): State<Shared>, Form(f): F) -> Response {
    let Some(pw) = &st.web_password else {
        return login_page("Web login is disabled: start the server with BT_PASSWORD set.").into_response();
    };
    if !auth::pw_eq(pw, f.get("password").map(|s| s.as_str()).unwrap_or("")) {
        return (StatusCode::UNAUTHORIZED, login_page("Wrong password")).into_response();
    }
    let tok = auth::new_session(&st.db.lock().unwrap()).unwrap();
    (
        [(header::SET_COOKIE, format!("bt_session={tok}; HttpOnly; SameSite=Strict; Path=/; Max-Age=2592000"))],
        Redirect::to("/"),
    )
        .into_response()
}

async fn logout(State(st): State<Shared>, headers: HeaderMap) -> Response {
    if let Some(t) = cookie_token(&headers) {
        auth::end_session(&st.db.lock().unwrap(), &t);
    }
    ([(header::SET_COOKIE, "bt_session=; Max-Age=0; Path=/")], Redirect::to("/login")).into_response()
}

async fn css() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css")], include_str!("../static/app.css"))
}
async fn htmx() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/javascript")], include_bytes!("../static/htmx.min.js").as_slice())
}

pub fn router(st: Shared) -> Router {
    let protected = Router::new()
        .route("/", get(page_today))
        .route("/queue", get(page_queue))
        .route("/goals", get(page_goals))
        .route("/projects", get(page_projects))
        .route("/stats", get(page_stats))
        .route("/shop", get(page_shop))
        .route("/badges", get(page_badges))
        .route("/ui/:action", post(do_action))
        .layer(middleware::from_fn_with_state(st.clone(), web_auth));
    Router::new()
        .route("/login", get(login_get).post(login_post))
        .route("/logout", post(logout))
        .route("/static/app.css", get(css))
        .route("/static/htmx.min.js", get(htmx))
        .merge(protected)
        .with_state(st)
}
