use crate::core::*;
use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

fn row_item(r: &rusqlite::Row) -> rusqlite::Result<Item> {
    let d: String = r.get(2)?;
    Ok(Item { id: r.get(0)?, kind: r.get(1)?, data: serde_json::from_str(&d).unwrap_or(Value::Null), updated_at: r.get(3)?, deleted_at: r.get(4)? })
}
pub const COLS: &str = "id,kind,data,updated_at,deleted_at";

pub fn get(c: &Connection, id: &str) -> R<Option<Item>> {
    Ok(c.query_row(&format!("SELECT {COLS} FROM items WHERE id=?"), [id], row_item).optional()?)
}
pub fn list(core: &Core, kind: &str) -> R<Vec<Item>> {
    core.db(|c| {
        let mut s = c.prepare(&format!("SELECT {COLS} FROM items WHERE kind=? AND deleted_at IS NULL ORDER BY updated_at DESC"))?;
        let v = s.query_map([kind], row_item)?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })
}
fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}
pub fn title_body(kind: &str, d: &Value) -> Option<(String, String)> {
    Some(match kind {
        "task" => (s(d, "title"), s(d, "notes")),
        "note" => {
            let cl: Vec<String> = d.get("checklist").and_then(|x| x.as_array()).map(|a| a.iter().map(|i| s(i, "text")).collect()).unwrap_or_default();
            let tags: Vec<String> = d.get("tags").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
            (s(d, "title"), format!("{} {} {}", s(d, "body"), cl.join(" "), tags.join(" ")))
        }
        "date" => (s(d, "title"), s(d, "date")),
        "shortcut" => (s(d, "name"), format!("{} {}", s(d, "target"), s(d, "group"))),
        "bookmark" => (s(d, "title"), s(d, "url")),
        _ => return None,
    })
}
pub fn reindex(c: &Connection, it: &Item) -> R<()> {
    c.execute("DELETE FROM fts WHERE id=?", [&it.id])?;
    if it.deleted_at.is_none() {
        if let Some((t, b)) = title_body(&it.kind, &it.data) {
            c.execute("INSERT INTO fts(id,kind,title,body) VALUES(?,?,?,?)", params![it.id, it.kind, t, b])?;
        }
    }
    Ok(())
}
/// Raw upsert used by local edits (dirty=1) and sync pulls (dirty=0).
pub fn put(c: &Connection, it: &Item, dirty: bool) -> R<()> {
    c.execute(
        "INSERT INTO items(id,kind,data,updated_at,deleted_at,dirty) VALUES(?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET kind=excluded.kind,data=excluded.data,updated_at=excluded.updated_at,deleted_at=excluded.deleted_at,dirty=excluded.dirty",
        params![it.id, it.kind, it.data.to_string(), it.updated_at, it.deleted_at, dirty as i64 & (it.kind != "shortcut") as i64],
    )?;
    reindex(c, it)
}
fn changed(core: &Core, kind: &str) {
    core.emit("items-changed", json!({"kind": kind}));
    core.kick.notify_one();
}
pub fn save(core: &Core, kind: &str, id: Option<String>, mut data: Value) -> R<Item> {
    if !KINDS.contains(&kind) {
        return fail(format!("Unknown kind: {kind}"));
    }
    if !data.is_object() {
        return fail("data must be an object");
    }
    let id = id.filter(|i| !i.is_empty()).unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let it = core.db(|c| {
        let old = get(c, &id)?;
        if let Some(o) = &old {
            if o.kind != kind {
                return fail("Item kind cannot change");
            }
            if kind == "task" {
                for k in ["gtask", "gevent"] {
                    if data.get(k).is_none() {
                        if let Some(v) = o.data.get(k) {
                            data[k] = v.clone();
                        }
                    }
                }
            }
        }
        let it = Item { id: id.clone(), kind: kind.into(), data, updated_at: now_iso(), deleted_at: None };
        put(c, &it, true)?;
        Ok(it)
    })?;
    changed(core, kind);
    Ok(it)
}
pub fn delete(core: &Core, id: &str) -> R<()> {
    let kind = core.db(|c| {
        let Some(mut it) = get(c, id)? else { return fail("Item not found") };
        it.updated_at = now_iso();
        it.deleted_at = Some(it.updated_at.clone());
        put(c, &it, true)?;
        Ok(it.kind)
    })?;
    changed(core, &kind);
    Ok(())
}

// ---- recurrence ----
fn add_months(d: NaiveDate, n: u32) -> NaiveDate {
    let m0 = d.month0() + n;
    let (y, m) = (d.year() + (m0 / 12) as i32, m0 % 12 + 1);
    (1..=d.day()).rev().find_map(|day| NaiveDate::from_ymd_opt(y, m, day)).unwrap()
}
fn step(d: NaiveDate, recur: &str) -> NaiveDate {
    match recur {
        "weekly" => d + Duration::days(7),
        "monthly" => add_months(d, 1),
        _ => d + Duration::days(1),
    }
}
/// Next occurrence strictly after the current due and not before today. Returns (due, hasTime).
pub fn next_due(due: &str, has_time: bool, recur: &str, today: NaiveDate) -> Option<String> {
    if has_time {
        let dt = parse_ts(due)?.with_timezone(&Local);
        let (mut d, t) = (dt.date_naive(), dt.time());
        for _ in 0..4000 {
            d = step(d, recur);
            if d >= today {
                break;
            }
        }
        let l = Local.from_local_datetime(&d.and_time(t)).earliest().or_else(|| Local.from_local_datetime(&d.and_hms_opt(12, 0, 0)?).earliest())?;
        Some(l.with_timezone(&Utc).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
    } else {
        let mut d = NaiveDate::parse_from_str(due, "%Y-%m-%d").ok()?;
        for _ in 0..4000 {
            d = step(d, recur);
            if d >= today {
                break;
            }
        }
        Some(d.format("%Y-%m-%d").to_string())
    }
}
pub fn complete(core: &Core, id: &str, done: bool) -> R<Item> {
    let (it, next) = core.db(|c| {
        let Some(mut it) = get(c, id)? else { return fail("Task not found") };
        if it.kind != "task" {
            return fail("Not a task");
        }
        let was_done = it.data.get("done").and_then(|d| d.as_bool()).unwrap_or(false);
        it.data["done"] = json!(done);
        it.data["doneAt"] = if done { json!(now_iso()) } else { Value::Null };
        if done {
            it.data["snoozeUntil"] = Value::Null;
        }
        it.updated_at = now_iso();
        put(c, &it, true)?;
        let mut next = None;
        let recur = it.data.get("recur").and_then(|r| r.as_str()).unwrap_or("");
        let due = it.data.get("due").and_then(|d| d.as_str()).unwrap_or("");
        if done && !was_done && !recur.is_empty() && !due.is_empty() {
            let ht = it.data.get("hasTime").and_then(|h| h.as_bool()).unwrap_or(false);
            if let Some(nd) = next_due(due, ht, recur, Local::now().date_naive()) {
                let mut d = it.data.clone();
                d["due"] = json!(nd);
                d["done"] = json!(false);
                d["doneAt"] = Value::Null;
                d["snoozeUntil"] = Value::Null;
                d["gtask"] = Value::Null;
                d["gevent"] = Value::Null;
                let n = Item { id: uuid::Uuid::new_v4().to_string(), kind: "task".into(), data: d, updated_at: now_iso(), deleted_at: None };
                put(c, &n, true)?;
                next = Some(n);
            }
        }
        Ok((it, next))
    })?;
    let _ = next;
    changed(core, "task");
    Ok(it)
}

#[derive(Serialize, Debug)]
pub struct Hit {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub snippet: String,
}
pub fn fts_query(q: &str) -> Option<String> {
    let t: Vec<String> = q
        .split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>())
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{w}\"*"))
        .collect();
    (!t.is_empty()).then(|| t.join(" "))
}
pub fn search(core: &Core, q: &str) -> R<Vec<Hit>> {
    let Some(m) = fts_query(q) else { return Ok(vec![]) };
    core.db(|c| {
        let mut s = c.prepare("SELECT id,kind,title,snippet(fts,3,'','','…',12) FROM fts WHERE fts MATCH ? ORDER BY rank LIMIT 30")?;
        let v = s.query_map([m], |r| Ok(Hit { id: r.get(0)?, kind: r.get(1)?, title: r.get(2)?, snippet: r.get(3)? }))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })
}

// ---- backup / restore ----
pub fn backup_to(core: &Core, path: &str) -> R<()> {
    let p = std::path::Path::new(path);
    if p.exists() {
        std::fs::remove_file(p)?;
    }
    core.db(|c| Ok(c.execute("VACUUM INTO ?", [path]).map(|_| ())?))?;
    // Strip everything account-bound: caches and internal state. Tokens never live in the db.
    let b = Connection::open(p)?;
    b.execute_batch("DELETE FROM accounts; DELETE FROM calendars; DELETE FROM mail; DELETE FROM events; DELETE FROM reminded; DELETE FROM gsync; DELETE FROM meta WHERE key!='app'; DELETE FROM kv WHERE key IN ('supabaseUrl','supabaseAnonKey'); VACUUM;")?;
    Ok(())
}
/// On the first start of a new app version, saves a backup (tasks, notes, settings, layouts, routines)
/// to <data>/backups, keeping the newest 5. Fresh installs (never welcomed) are skipped. Returns the file made.
pub fn update_backup(core: &Core, version: &str) -> R<Option<std::path::PathBuf>> {
    let last = core.setting_str("lastRunVersion");
    if last.as_deref() == Some(version) {
        return Ok(None);
    }
    let existing_user = core.setting("welcomed").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut made = None;
    if existing_user {
        let dir = core.dir.join("backups");
        std::fs::create_dir_all(&dir)?;
        let from = last.clone().unwrap_or_else(|| "older".into()).replace(|c: char| !c.is_ascii_alphanumeric() && c != '.', "_");
        let f = dir.join(format!("auto-{}-before-{version}-from-{from}.sqlite", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        backup_to(core, &f.to_string_lossy())?;
        let mut all = auto_backups(core);
        while all.len() > 5 {
            let old = all.remove(all.len() - 1);
            let _ = std::fs::remove_file(old.0);
        }
        made = Some(f);
    }
    core.set_setting("lastRunVersion", &serde_json::json!(version))?;
    Ok(made)
}
/// Automatic backups, newest first: (path, file name).
pub fn auto_backups(core: &Core) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(core.dir.join("backups"))
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "sqlite") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("auto-"))).map(|p| (p.to_string_lossy().to_string(), p.file_name().unwrap().to_string_lossy().to_string())).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}
pub fn restore_from(core: &Core, path: &str) -> R<()> {
    let p = std::path::Path::new(path);
    if !p.is_file() {
        return fail("Backup file not found");
    }
    {
        let b = Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| AppErr::from("Not a WorkDesk backup"))?;
        let ok = b.query_row("SELECT value FROM meta WHERE key='app'", [], |r| r.get::<_, String>(0)).map(|v| v == "workdesk").unwrap_or(false)
            && b.prepare("SELECT id,kind,data,updated_at,deleted_at FROM items LIMIT 1").is_ok()
            && b.prepare("SELECT key,value FROM kv LIMIT 1").is_ok();
        if !ok {
            return fail("This file is not a My Desktop Hub backup");
        }
    }
    let bak = core.dir.join("workdesk.sqlite.bak");
    let _ = std::fs::remove_file(&bak);
    let bak_s = bak.to_string_lossy().to_string();
    core.db(|c| {
        c.execute("VACUUM INTO ?", [&bak_s])?;
        c.execute("ATTACH DATABASE ? AS bk", [path])?;
        let r = (|| -> R<()> {
            c.execute_batch("BEGIN")?;
            c.execute_batch(
                "DELETE FROM items; DELETE FROM fts; DELETE FROM kv WHERE key NOT IN ('supabaseUrl','supabaseAnonKey');
                 INSERT INTO items(id,kind,data,updated_at,deleted_at,dirty) SELECT id,kind,data,updated_at,deleted_at,CASE WHEN kind='shortcut' THEN 0 ELSE 1 END FROM bk.items;
                 INSERT OR REPLACE INTO kv(key,value) SELECT key,value FROM bk.kv;",
            )?;
            let all: Vec<Item> = {
                let mut s = c.prepare(&format!("SELECT {COLS} FROM items"))?;
                let v = s.query_map([], row_item)?.collect::<Result<Vec<_>, _>>()?;
                v
            };
            for it in &all {
                reindex(c, it)?;
            }
            c.execute_batch("COMMIT")?;
            Ok(())
        })();
        if r.is_err() {
            let _ = c.execute_batch("ROLLBACK");
        }
        let _ = c.execute_batch("DETACH DATABASE bk");
        r
    })?;
    for k in KINDS {
        core.emit("items-changed", json!({"kind": k}));
    }
    core.kick.notify_one();
    Ok(())
}

pub fn list_all_tasks(c: &Connection) -> R<Vec<Item>> {
    let mut s = c.prepare(&format!("SELECT {COLS} FROM items WHERE kind='task'"))?;
    let v = s.query_map([], row_item)?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    #[test]
    fn backup_before_update_only_for_existing_users_and_keeps_five() {
        let (c, _d) = crate::testutil::test_core();
        assert!(update_backup(&c, "2.3.2").unwrap().is_none(), "fresh install: no backup");
        c.set_setting("welcomed", &serde_json::json!(true)).unwrap();
        assert!(update_backup(&c, "2.3.2").unwrap().is_none(), "same version: no backup");
        for i in 3..10 {
            let f = update_backup(&c, &format!("2.3.{i}")).unwrap().unwrap();
            assert!(f.is_file());
        }
        assert_eq!(auto_backups(&c).len(), 5);
        assert!(auto_backups(&c)[0].1.contains("before-2.3.9-from-2.3.8"));
    }

    use super::*;
    use crate::testutil::*;

    #[test]
    fn crud_search_and_delete() {
        let (c, _d) = test_core();
        let t = save(&c, "task", None, json!({"title":"Buy oat milk","notes":"supermarket","priority":"M","done":false})).unwrap();
        save(&c, "note", None, json!({"title":"Trip","body":"Pack sunscreen","checklist":[],"tags":["travel"],"pinned":false})).unwrap();
        assert_eq!(list(&c, "task").unwrap().len(), 1);
        assert_eq!(search(&c, "oat mi").unwrap()[0].id, t.id);
        assert_eq!(search(&c, "sunscr").unwrap()[0].kind, "note");
        assert!(search(&c, "\"; DROP").unwrap().is_empty());
        delete(&c, &t.id).unwrap();
        assert!(list(&c, "task").unwrap().is_empty());
        assert!(search(&c, "oat").unwrap().is_empty());
        let row = c.db(|d| Ok(get(d, &t.id)?.unwrap())).unwrap();
        assert!(row.deleted_at.is_some());
        assert_eq!(c.pending(), 2);
    }
    #[test]
    fn shortcuts_are_local_only() {
        let (c, _d) = test_core();
        save(&c, "shortcut", None, json!({"name":"Docs","target":"/tmp","group":"Work"})).unwrap();
        assert_eq!(c.pending(), 0);
        assert!(save(&c, "bogus", None, json!({})).is_err());
    }
    #[test]
    fn save_keeps_google_links() {
        let (c, _d) = test_core();
        let t = save(&c, "task", None, json!({"title":"a","done":false,"gtask":{"account":"x","id":"g1"}})).unwrap();
        let t2 = save(&c, "task", Some(t.id.clone()), json!({"title":"b","done":false})).unwrap();
        assert_eq!(t2.data["gtask"]["id"], "g1");
    }
    #[test]
    fn recurring_completion_creates_next() {
        let (c, _d) = test_core();
        let t = save(&c, "task", None, json!({"title":"water","due":"2020-01-31","hasTime":false,"recur":"monthly","done":false,"priority":"L"})).unwrap();
        let done = complete(&c, &t.id, true).unwrap();
        assert_eq!(done.data["done"], true);
        let all = list(&c, "task").unwrap();
        assert_eq!(all.len(), 2);
        let n = all.iter().find(|i| i.id != t.id).unwrap();
        assert_eq!(n.data["done"], false);
        assert!(n.data["due"].as_str().unwrap() >= Local::now().date_naive().format("%Y-%m-%d").to_string().as_str());
        complete(&c, &t.id, false).unwrap();
        complete(&c, &t.id, true).unwrap();
        assert_eq!(list(&c, "task").unwrap().len(), 3);
    }
    #[test]
    fn next_due_rules() {
        let d = |s| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        assert_eq!(next_due("2024-01-31", false, "monthly", d("2024-01-01")).unwrap(), "2024-02-29");
        assert_eq!(next_due("2024-03-01", false, "weekly", d("2024-03-01")).unwrap(), "2024-03-08");
        assert_eq!(next_due("2024-03-01", false, "daily", d("2024-03-10")).unwrap(), "2024-03-10");
        let t = next_due("2024-03-01T10:00:00.000Z", true, "daily", d("2024-03-01")).unwrap();
        assert!(t.starts_with("2024-03-02") || t.starts_with("2024-03-01") || t.starts_with("2024-03-03"));
    }
    #[test]
    fn backup_restore_roundtrip_without_secrets() {
        let (c, d) = test_core();
        save(&c, "note", None, json!({"title":"keep","body":"me","checklist":[],"tags":[],"pinned":false})).unwrap();
        c.set_setting("userName", &json!("Zed")).unwrap();
        c.set_setting("supabaseAnonKey", &json!("anon")).unwrap();
        c.secrets.set("google_client_secret", "SEKRET").unwrap();
        c.db(|x| Ok(x.execute("INSERT INTO accounts(id,email,label,color) VALUES('a','a@x.com','A','#fff')", [])?)).unwrap();
        let f = d.path().join("b.sqlite");
        backup_to(&c, f.to_str().unwrap()).unwrap();
        let raw = std::fs::read(&f).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("SEKRET") && !String::from_utf8_lossy(&raw).contains("a@x.com"));
        let (c2, _d2) = test_core();
        save(&c2, "note", None, json!({"title":"other","body":"","checklist":[],"tags":[],"pinned":false})).unwrap();
        restore_from(&c2, f.to_str().unwrap()).unwrap();
        let n = list(&c2, "note").unwrap();
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].data["title"], "keep");
        assert_eq!(c2.settings_all().unwrap()["userName"], "Zed");
        assert!(c2.dir.join("workdesk.sqlite.bak").exists());
        assert_eq!(search(&c2, "keep").unwrap().len(), 1);
        let junk = d.path().join("junk.sqlite");
        std::fs::write(&junk, b"not a db at all").unwrap();
        assert!(restore_from(&c2, junk.to_str().unwrap()).is_err());
        let other = Connection::open(d.path().join("o.sqlite")).unwrap();
        other.execute_batch("CREATE TABLE items(id)").unwrap();
        drop(other);
        assert!(restore_from(&c2, d.path().join("o.sqlite").to_str().unwrap()).is_err());
        assert_eq!(list(&c2, "note").unwrap().len(), 1);
    }
    #[test]
    fn restores_a_1x_backup_and_strips_calendar_state_from_new_ones() {
        let (c, d) = test_core();
        let old = d.path().join("old-backup.sqlite");
        {
            let b = Connection::open(&old).unwrap();
            b.execute_batch(include_str!("../migrations/001_init.sql")).unwrap();
            b.execute_batch("PRAGMA user_version=1; INSERT INTO meta VALUES('app','workdesk'); INSERT INTO kv VALUES('userName','\"Old\"'); INSERT INTO items(id,kind,data,updated_at) VALUES('n1','note','{\"title\":\"from 1.2\",\"body\":\"\",\"checklist\":[],\"tags\":[],\"pinned\":false}','2030-01-01T00:00:00.000Z');").unwrap();
        }
        restore_from(&c, old.to_str().unwrap()).unwrap();
        assert_eq!(list(&c, "note").unwrap()[0].data["title"], "from 1.2");
        assert_eq!(c.settings_all().unwrap()["userName"], "Old");
        c.db(|x| {
            x.execute("INSERT INTO accounts(id,provider,email,label,color) VALUES('m','microsoft','secret@corp.com','M','#fff')", [])?;
            x.execute("INSERT INTO calendars(account_id,id,name,sync) VALUES('m','c','Work','https://graph/delta?token=SECRETDELTA')", [])?;
            x.execute("INSERT INTO events(account_id,calendar_id,id,data,s,e) VALUES('m','c','e','{\"title\":\"private meeting\"}','1','2')", [])?;
            Ok(())
        })
        .unwrap();
        let f = d.path().join("new-backup.sqlite");
        backup_to(&c, f.to_str().unwrap()).unwrap();
        let raw = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).to_string();
        assert!(!raw.contains("SECRETDELTA") && !raw.contains("secret@corp.com") && !raw.contains("private meeting"));
        let b = Connection::open(&f).unwrap();
        assert_eq!(b.query_row("SELECT (SELECT count(*) FROM calendars)+(SELECT count(*) FROM accounts)+(SELECT count(*) FROM events)", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        restore_from(&c, f.to_str().unwrap()).unwrap();
        assert_eq!(list(&c, "note").unwrap().len(), 1);
    }
}
