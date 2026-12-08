use rusqlite::{params, types::ValueRef, Connection, ToSql};
use serde_json::{json, Value};

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.execute_batch(include_str!("../migrations/0001_init.sql"))?;
    seed_jokers(&conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_memory() -> rusqlite::Result<Connection> {
    open(":memory:")
}

fn seed_jokers(conn: &Connection) -> rusqlite::Result<()> {
    let seed: Vec<Value> = serde_json::from_str(include_str!("../seed/jokers.json")).expect("seed/jokers.json");
    for j in seed {
        let def = json!({"cond": j["cond"], "effect": j["effect"]}).to_string();
        conn.execute(
            "INSERT INTO jokers(id,name,description,rarity,price,def) VALUES(?1,?2,?3,?4,?5,?6)
             ON CONFLICT(id) DO UPDATE SET name=?2,description=?3,rarity=?4,price=?5,def=?6",
            params![
                j["id"].as_str().unwrap(),
                j["name"].as_str().unwrap(),
                j["description"].as_str().unwrap(),
                j["rarity"].as_str().unwrap(),
                j["price"].as_i64().unwrap(),
                def
            ],
        )?;
    }
    Ok(())
}

/// Run a query and return each row as a JSON object keyed by column name.
pub fn query_json(conn: &Connection, sql: &str, p: &[&dyn ToSql]) -> rusqlite::Result<Vec<Value>> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<String> = stmt.column_names().into_iter().map(|s| s.to_string()).collect();
    let rows = stmt.query_map(p, |row| {
        let mut m = serde_json::Map::new();
        for (i, n) in names.iter().enumerate() {
            let v = match row.get_ref(i)? {
                ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                ValueRef::Integer(x) => json!(x),
                ValueRef::Real(x) => json!(x),
                ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
            };
            m.insert(n.clone(), v);
        }
        Ok(Value::Object(m))
    })?;
    rows.collect()
}

pub fn query_one_json(conn: &Connection, sql: &str, p: &[&dyn ToSql]) -> rusqlite::Result<Option<Value>> {
    Ok(query_json(conn, sql, p)?.into_iter().next())
}

/// Parse columns holding JSON text into real JSON values.
pub fn parse_json_cols(rows: &mut [Value], cols: &[&str]) {
    for r in rows {
        for c in cols {
            if let Some(s) = r.get(*c).and_then(|v| v.as_str()).map(String::from) {
                if let Ok(v) = serde_json::from_str::<Value>(&s) {
                    r[*c] = v;
                }
            }
        }
    }
}

pub fn kv_get(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0)).ok()
}

pub fn kv_set(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2",
        params![key, value],
    )?;
    Ok(())
}

pub fn kv_i64(conn: &Connection, key: &str, default: i64) -> i64 {
    kv_get(conn, key).and_then(|v| v.parse().ok()).unwrap_or(default)
}
