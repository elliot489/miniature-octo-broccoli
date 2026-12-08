use chrono::Local;
use rand::RngCore;
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};

pub fn sha(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

pub fn random_token(prefix: &str) -> String {
    let mut b = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut b);
    format!("{prefix}{}", hex::encode(b))
}

pub fn create_key(conn: &Connection, name: &str, scope: &str) -> rusqlite::Result<String> {
    let key = random_token("btk_");
    conn.execute(
        "INSERT INTO api_keys(name,hash,scope,created_at) VALUES(?1,?2,?3,?4)",
        params![name, sha(&key), scope, Local::now().naive_local().format("%Y-%m-%dT%H:%M:%S").to_string()],
    )?;
    Ok(key)
}

/// Returns the key's scope if the token is a live key.
pub fn verify_key(conn: &Connection, token: &str) -> Option<String> {
    let h = sha(token);
    let scope: String = conn
        .query_row("SELECT scope FROM api_keys WHERE hash=?1 AND revoked_at IS NULL", [&h], |r| r.get(0))
        .ok()?;
    let _ = conn.execute(
        "UPDATE api_keys SET last_used_at=?1 WHERE hash=?2",
        params![Local::now().naive_local().format("%Y-%m-%dT%H:%M:%S").to_string(), h],
    );
    Some(scope)
}

pub fn list_keys(conn: &Connection) -> rusqlite::Result<Vec<(i64, String, String, String, Option<String>, bool)>> {
    let mut s = conn.prepare("SELECT id,name,scope,created_at,last_used_at,revoked_at IS NOT NULL FROM api_keys ORDER BY id")?;
    let rows = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
    rows.collect()
}

pub fn revoke_key(conn: &Connection, id: i64) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE api_keys SET revoked_at=?1 WHERE id=?2 AND revoked_at IS NULL",
        params![Local::now().naive_local().format("%Y-%m-%dT%H:%M:%S").to_string(), id],
    )
}

pub fn new_session(conn: &Connection) -> rusqlite::Result<String> {
    let t = random_token("s_");
    conn.execute(
        "INSERT INTO sessions(token_hash,created_at) VALUES(?1,?2)",
        params![sha(&t), Local::now().naive_local().format("%Y-%m-%dT%H:%M:%S").to_string()],
    )?;
    Ok(t)
}

pub fn session_ok(conn: &Connection, token: &str) -> bool {
    conn.query_row("SELECT 1 FROM sessions WHERE token_hash=?1", [sha(token)], |_| Ok(())).is_ok()
}

pub fn end_session(conn: &Connection, token: &str) {
    let _ = conn.execute("DELETE FROM sessions WHERE token_hash=?1", [sha(token)]);
}

/// Constant-time-ish comparison for the web password.
pub fn pw_eq(a: &str, b: &str) -> bool {
    let (x, y) = (sha(a), sha(b));
    x.bytes().zip(y.bytes()).fold(0u8, |acc, (p, q)| acc | (p ^ q)) == 0
}
