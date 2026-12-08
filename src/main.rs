mod api;
mod auth;
mod db;
mod scoring;
mod svc;
mod web;

use std::sync::{Arc, Mutex};

pub struct AppState {
    pub db: Mutex<rusqlite::Connection>,
    /// Set on the demo table: its database file (so it can be reset) and the real state,
    /// whose database holds the API keys.
    pub demo_path: Option<String>,
    pub keys: Option<Arc<AppState>>,
}
pub type Shared = Arc<AppState>;

fn usage() -> ! {
    eprintln!(
        "balatro-todo\n\n  serve                          run the server\n  key create --name N [--scope read|write]\n  key list\n  key revoke ID\n\nEnv: BT_DB (default balatro.db), BT_DEMO_DB (default: BT_DB with -demo before .db), BT_BIND (default 127.0.0.1:8787; the web UI has no login, so keep it on localhost)"
    );
    std::process::exit(2)
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dbp = std::env::var("BT_DB").unwrap_or_else(|_| "balatro.db".into());
    let conn = db::open(&dbp).expect("open database");
    match args.first().map(|s| s.as_str()) {
        Some("key") => {
            match args.get(1).map(|s| s.as_str()) {
                Some("create") => {
                    let flag = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
                    let name = flag("--name").unwrap_or_else(|| usage());
                    let scope = flag("--scope").unwrap_or_else(|| "write".into());
                    if scope != "read" && scope != "write" {
                        usage()
                    }
                    let k = auth::create_key(&conn, &name, &scope).expect("create key");
                    println!("{k}\n\n(shown once; only its hash is stored. Use: Authorization: Bearer <key>)");
                }
                Some("list") => {
                    for (id, name, scope, created, used, revoked) in auth::list_keys(&conn).unwrap() {
                        println!("{id}\t{name}\t{scope}\tcreated {created}\tlast used {}\t{}", used.unwrap_or("never".into()), if revoked { "REVOKED" } else { "active" });
                    }
                }
                Some("revoke") => {
                    let id: i64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or_else(|| usage());
                    println!("revoked {} key(s)", auth::revoke_key(&conn, id).unwrap());
                }
                _ => usage(),
            }
        }
        Some("serve") | None => {
            let bind = std::env::var("BT_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
            let demo_path = std::env::var("BT_DEMO_DB").unwrap_or_else(|_| match dbp.strip_suffix(".db") {
                Some(stem) => format!("{stem}-demo.db"),
                None => format!("{dbp}-demo"),
            });
            let demo_conn = db::open_demo(&demo_path).expect("open demo database");
            let state = Arc::new(AppState { db: Mutex::new(conn), demo_path: None, keys: None });
            let demo = Arc::new(AppState { db: Mutex::new(demo_conn), demo_path: Some(demo_path.clone()), keys: Some(state.clone()) });
            let app = api::router(state.clone(), demo).merge(web::router(state));
            let listener = tokio::net::TcpListener::bind(&bind).await.unwrap_or_else(|e| panic!("bind {bind}: {e}"));
            println!("listening on http://{bind}  (db: {dbp}, demo: {demo_path})");
            axum::serve(listener, app).await.unwrap();
        }
        _ => usage(),
    }
}
