use rusqlite::{params, types::ValueRef, Connection, ToSql};
use serde_json::{json, Value};

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&conn)?;
    seed_jokers(&conn)?;
    retire_jokers(&conn)?;
    Ok(conn)
}

/// Versioned migrations, tracked in `PRAGMA user_version`. Databases created before versioning
/// report 0; 0001 is written with IF NOT EXISTS so it is a no-op on them.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_projects_remove_habits.sql"),
    include_str!("../migrations/0003_wrappers_packs_habit_goals.sql"),
    include_str!("../migrations/0004_returned_pile_and_dealing.sql"),
];

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let ver: usize = conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(ver) {
        conn.execute_batch("BEGIN IMMEDIATE")?;
        let res = conn.execute_batch(sql).and_then(|_| conn.pragma_update(None, "user_version", (i + 1) as i64));
        match res {
            Ok(()) => conn.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
    }
    Ok(())
}

/// Jokers that are no longer in seed/jokers.json leave the game: owned copies are refunded at
/// full price, and they are removed from the shop and the catalogue.
fn retire_jokers(conn: &Connection) -> rusqlite::Result<()> {
    let seed: Vec<Value> = serde_json::from_str(include_str!("../seed/jokers.json")).expect("seed/jokers.json");
    let keep: Vec<String> = seed.iter().filter_map(|j| j["id"].as_str().map(String::from)).collect();
    let all: Vec<(String, i64)> = conn
        .prepare("SELECT id, price FROM jokers")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let gone: Vec<(String, i64)> = all.into_iter().filter(|(id, _)| !keep.contains(id)).collect();
    if gone.is_empty() {
        return Ok(());
    }
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let res = (|| -> rusqlite::Result<()> {
        let mut refund = 0;
        for (id, price) in &gone {
            let owned: i64 = conn.query_row("SELECT COUNT(*) FROM owned_jokers WHERE joker_id=?1", [id], |r| r.get(0))?;
            refund += owned * price;
            conn.execute("DELETE FROM owned_jokers WHERE joker_id=?1", [id])?;
            conn.execute("DELETE FROM shop WHERE joker_id=?1", [id])?;
            conn.execute("DELETE FROM jokers WHERE id=?1", [id])?;
        }
        // keep owned slots contiguous (0..n) after removals
        let left: Vec<(String, Option<String>)> = conn
            .prepare("SELECT joker_id, edition FROM owned_jokers ORDER BY slot")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        conn.execute("DELETE FROM owned_jokers", [])?;
        for (i, (id, e)) in left.iter().enumerate() {
            conn.execute("INSERT INTO owned_jokers(slot,joker_id,edition) VALUES(?1,?2,?3)", params![i as i64, id, e])?;
        }
        if refund > 0 {
            let coins = kv_i64(conn, "coins", 0);
            kv_set(conn, "coins", &(coins + refund).to_string())?;
        }
        Ok(())
    })();
    match res {
        Ok(()) => conn.execute_batch("COMMIT"),
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// The demo table: a separate database where money is limitless.
pub fn open_demo(path: &str) -> rusqlite::Result<Connection> {
    let conn = open(path)?;
    kv_set(&conn, "demo", "1")?;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A database from before versioned migrations: habits, a habit-only joker owned, coins.
    #[test]
    fn upgrades_a_pre_migration_database() {
        let dir = std::env::temp_dir().join(format!("bt-mig-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.db");
        let _ = std::fs::remove_file(&path);
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(include_str!("../migrations/0001_init.sql")).unwrap();
            c.execute_batch(
                "INSERT INTO jokers VALUES('streaker','Streaker','x','uncommon',7,'{}');
                 INSERT INTO jokers VALUES('midas','Midas','x','legendary',18,'{}');
                 INSERT INTO owned_jokers VALUES(0,'streaker');
                 INSERT INTO owned_jokers VALUES(1,'midas');
                 INSERT INTO shop(slot,joker_id) VALUES(0,'streaker');
                 INSERT INTO habits(title,created_at) VALUES('Stretch','2026-12-01T09:00:00');
                 INSERT INTO habit_logs(habit_id,date,kind) VALUES(1,'2026-12-01','done');
                 INSERT INTO tasks(title,queue_rank,created_at) VALUES('old task',1,'2026-12-01T09:00:00');
                 UPDATE kv SET value='5' WHERE key='coins';",
            )
            .unwrap();
        }
        let c = open(path.to_str().unwrap()).unwrap();
        let ver: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(ver as usize, MIGRATIONS.len());
        // habits kept, renamed out of the way
        let n: i64 = c.query_row("SELECT COUNT(*) FROM legacy_habit_logs", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        assert!(c.query_row("SELECT 1 FROM sqlite_master WHERE name='habits'", [], |_| Ok(())).is_err());
        // retired joker refunded at full price, slots compacted, shop cleaned
        assert_eq!(kv_i64(&c, "coins", 0), 12);
        let owned: Vec<(i64, String)> = c.prepare("SELECT slot,joker_id FROM owned_jokers").unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(owned, vec![(0, "midas".to_string())]);
        let shop: i64 = c.query_row("SELECT COUNT(*) FROM shop", [], |r| r.get(0)).unwrap();
        assert_eq!(shop, 0);
        // existing tasks survive and gain the new columns
        let pid: Option<i64> = c.query_row("SELECT project_id FROM tasks WHERE title='old task'", [], |r| r.get(0)).unwrap();
        assert!(pid.is_none());
        drop(c);
        // re-opening is a no-op
        let c = open(path.to_str().unwrap()).unwrap();
        assert_eq!(kv_i64(&c, "coins", 0), 12);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
