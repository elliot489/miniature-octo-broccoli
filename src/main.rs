mod api;
mod auth;
mod db;
mod scoring;
mod svc;
mod web;

use std::sync::{Arc, Mutex};

pub struct AppState {
    pub db: Mutex<rusqlite::Connection>,
    pub web_password: Option<String>,
}
pub type Shared = Arc<AppState>;

fn usage() -> ! {
    eprintln!(
        "balatro-todo\n\n  serve                          run the server\n  key create --name N [--scope read|write]\n  key list\n  key revoke ID\n\nEnv: BT_DB (default balatro.db), BT_BIND (default 127.0.0.1:8787; use your tailscale IP), BT_PASSWORD (web UI login)"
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
            let pw = std::env::var("BT_PASSWORD").ok().filter(|s| !s.is_empty());
            if pw.is_none() {
                eprintln!("warning: BT_PASSWORD not set, so the web UI login is disabled (the API still works with keys)");
            }
            let state = Arc::new(AppState { db: Mutex::new(conn), web_password: pw });
            let app = api::router(state.clone()).merge(web::router(state));
            let listener = tokio::net::TcpListener::bind(&bind).await.unwrap_or_else(|e| panic!("bind {bind}: {e}"));
            println!("listening on http://{bind}  (db: {dbp})");
            axum::serve(listener, app).await.unwrap();
        }
        _ => usage(),
    }
}
