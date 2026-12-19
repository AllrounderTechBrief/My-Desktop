//! Optional Supabase sync: push dirty rows, pull by server_at cursor, last-write-wins on updated_at.
use crate::core::*;
use crate::google::{api_msg, send};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use chrono::Duration as CD;
use reqwest::Method;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub kind: String,
    pub data: Value,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    #[serde(default, skip_serializing)]
    pub server_at: Option<String>,
}
#[derive(Debug)]
pub enum SErr {
    Offline(String),
    Auth(String),
    Failed(String),
}
impl From<AppErr> for SErr {
    fn from(e: AppErr) -> Self {
        if e.offline() {
            SErr::Offline(e.msg)
        } else {
            SErr::Failed(e.msg)
        }
    }
}
impl From<SErr> for AppErr {
    fn from(e: SErr) -> Self {
        let (SErr::Offline(m) | SErr::Auth(m) | SErr::Failed(m)) = e;
        AppErr::from(m)
    }
}
type SR<T> = Result<T, SErr>;

pub trait Remote {
    async fn push(&self, rows: &[Row]) -> SR<()>;
    async fn pull(&self, after: &str, limit: usize) -> SR<Vec<Row>>;
}

const MICRO: &str = "%Y-%m-%dT%H:%M:%S%.6fZ";
fn ts_fmt(s: &str) -> Option<String> {
    parse_ts(s).map(|d| d.format(MICRO).to_string())
}

fn dirty_rows(c: &Core) -> R<Vec<Row>> {
    c.db(|d| {
        let mut s = d.prepare("SELECT id,kind,data,updated_at,deleted_at FROM items WHERE dirty=1 AND kind!='shortcut' ORDER BY updated_at")?;
        let v = s
            .query_map([], |r| {
                let data: String = r.get(2)?;
                Ok(Row { id: r.get(0)?, kind: r.get(1)?, data: serde_json::from_str(&data).unwrap_or(Value::Null), updated_at: r.get(3)?, deleted_at: r.get(4)?, server_at: None })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })
}
/// Returns the kinds that changed.
fn apply_rows(c: &Core, rows: &[Row]) -> R<std::collections::BTreeSet<String>> {
    c.db(|d| {
        let mut kinds = std::collections::BTreeSet::new();
        d.execute_batch("BEGIN")?;
        let r = (|| -> R<()> {
            for r in rows {
                let Some(ru) = parse_ts(&r.updated_at) else { continue };
                if !SYNCED.contains(&r.kind.as_str()) || r.id.is_empty() || !r.data.is_object() {
                    continue;
                }
                let local = crate::items::get(d, &r.id)?;
                if let Some(l) = &local {
                    if parse_ts(&l.updated_at).map(|lu| lu >= ru).unwrap_or(false) {
                        continue;
                    }
                }
                let it = Item { id: r.id.clone(), kind: r.kind.clone(), data: r.data.clone(), updated_at: norm_ts(&r.updated_at), deleted_at: r.deleted_at.as_deref().map(norm_ts) };
                crate::items::put(d, &it, false)?;
                kinds.insert(r.kind.clone());
            }
            Ok(())
        })();
        d.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        r.map(|_| kinds)
    })
}
pub async fn sync_once<T: Remote>(c: &Core, rem: &T) -> SR<()> {
    for rows in dirty_rows(c)?.chunks(200) {
        rem.push(rows).await?;
        c.db(|d| {
            for r in rows {
                d.execute("UPDATE items SET dirty=0 WHERE id=? AND updated_at=?", params![r.id, r.updated_at])?;
            }
            Ok(())
        })?;
    }
    let cursor = c.meta("sync_cursor").and_then(|s| parse_ts(&s));
    let mut after = cursor.map(|d| (d - CD::seconds(10)).format(MICRO).to_string()).unwrap_or_else(|| "1970-01-01T00:00:00.000000Z".into());
    let mut max = cursor;
    loop {
        let rows = rem.pull(&after, 500).await?;
        let kinds = apply_rows(c, &rows)?;
        for k in kinds {
            c.emit("items-changed", json!({"kind": k}));
        }
        for r in &rows {
            if let Some(t) = r.server_at.as_deref().and_then(parse_ts) {
                if max.map(|m| t > m).unwrap_or(true) {
                    max = Some(t);
                }
            }
        }
        if rows.len() < 500 {
            break;
        }
        match rows.last().and_then(|r| r.server_at.as_deref()).and_then(ts_fmt) {
            Some(a) => after = a,
            None => break,
        }
    }
    if let Some(m) = max {
        c.set_meta("sync_cursor", &m.format(MICRO).to_string())?;
    }
    Ok(())
}

// ---------- Supabase REST ----------
#[derive(Serialize, Deserialize, Clone)]
struct Session {
    refresh_token: String,
    email: String,
    user_id: String,
}
pub fn config(c: &Core) -> Option<(String, String)> {
    Some((c.setting_str("supabaseUrl")?, c.setting_str("supabaseAnonKey")?))
}
fn session(c: &Core) -> Option<Session> {
    serde_json::from_str(&c.secrets.get("supa_session")?).ok()
}
pub fn config_set(c: &Core, url: &str, key: &str) -> R<()> {
    let u = url.trim().trim_end_matches('/');
    if !(u.starts_with("https://") && reqwest::Url::parse(u).is_ok()) || key.trim().is_empty() {
        return fail("Enter the https:// project URL and the anon key from Supabase > Project Settings > API");
    }
    c.set_setting("supabaseUrl", &json!(u))?;
    c.set_setting("supabaseAnonKey", &json!(key.trim()))?;
    idle_status(c);
    Ok(())
}
pub fn idle_status(c: &Core) {
    let mut s = c.status.lock().unwrap();
    let sess = session(c);
    s.email = sess.as_ref().map(|x| x.email.clone());
    if config(c).is_none() {
        s.state = "off".into();
    } else if sess.is_none() {
        s.state = "signedout".into();
    } else if s.state == "off" || s.state == "signedout" {
        s.state = "syncing".into();
    }
}
pub fn status(c: &Core) -> SyncStatus {
    idle_status(c);
    let mut s = c.status.lock().unwrap().clone();
    s.pending = c.pending();
    s
}
fn set_status(c: &Core, state: &str, err: Option<String>, synced: bool) {
    {
        let mut s = c.status.lock().unwrap();
        s.state = state.into();
        s.error = err;
        if synced {
            s.last_sync = Some(now_iso());
        }
    }
    c.emit("sync-status", serde_json::to_value(status(c)).unwrap_or(Value::Null));
}
pub fn pairing_code(c: &Core) -> R<String> {
    let Some((u, k)) = config(c) else { return fail("Set up Supabase first") };
    Ok(B64.encode(json!({"u": u, "k": k}).to_string()))
}

struct Supa<'a> {
    c: &'a Core,
    url: String,
    key: String,
}
impl Supa<'_> {
    async fn auth_call(&self, path: &str, q: &[(&str, &str)], body: Value) -> SR<Value> {
        let r = send(self.c, || self.c.http.post(format!("{}/auth/v1/{path}", self.url)).query(q).header("apikey", &self.key).json(&body)).await?;
        let st = r.status();
        let t = r.text().await.map_err(AppErr::from)?;
        if !st.is_success() {
            let m = api_msg(&t);
            return Err(if st.as_u16() == 400 || st.as_u16() == 401 || st.as_u16() == 403 || st.as_u16() == 422 { SErr::Auth(m) } else { SErr::Failed(format!("{m} ({st})")) });
        }
        Ok(serde_json::from_str(&t).unwrap_or(Value::Null))
    }
    async fn store(&self, v: &Value, email_fallback: &str) -> SR<String> {
        let (Some(at), Some(rt)) = (v["access_token"].as_str(), v["refresh_token"].as_str()) else { return Err(SErr::Auth("No session returned".into())) };
        let s = Session { refresh_token: rt.into(), email: v["user"]["email"].as_str().unwrap_or(email_fallback).into(), user_id: v["user"]["id"].as_str().unwrap_or("").into() };
        self.c.secrets.set("supa_session", &serde_json::to_string(&s).unwrap_or_default())?;
        *self.c.supa_access.lock().await = Some((at.into(), Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600))));
        Ok(s.user_id)
    }
    async fn token(&self) -> SR<String> {
        let mut g = self.c.supa_access.lock().await;
        if let Some((t, e)) = &*g {
            if *e > Instant::now() + Duration::from_secs(60) {
                return Ok(t.clone());
            }
        }
        let Some(s) = session(self.c) else { return Err(SErr::Auth("Not signed in".into())) };
        drop(g);
        let v = match self.auth_call("token", &[("grant_type", "refresh_token")], json!({"refresh_token": s.refresh_token})).await {
            Err(SErr::Auth(m)) => {
                self.c.secrets.del("supa_session");
                return Err(SErr::Auth(format!("Session expired, please sign in again ({m})")));
            }
            r => r?,
        };
        self.store(&v, &s.email).await?;
        g = self.c.supa_access.lock().await;
        g.as_ref().map(|x| x.0.clone()).ok_or_else(|| SErr::Auth("No session".into()))
    }
    async fn rest(&self, m: Method, q: &[(&str, String)], body: Option<&Value>, prefer: &str) -> SR<Value> {
        for attempt in 0..2 {
            let tok = self.token().await?;
            let r = send(self.c, || {
                let mut b = self.c.http.request(m.clone(), format!("{}/rest/v1/items", self.url)).query(q).header("apikey", &self.key).bearer_auth(&tok).header("Prefer", prefer);
                if let Some(j) = body {
                    b = b.json(j);
                }
                b
            })
            .await?;
            let st = r.status();
            if st.as_u16() == 401 && attempt == 0 {
                *self.c.supa_access.lock().await = None;
                continue;
            }
            let t = r.text().await.map_err(AppErr::from)?;
            if !st.is_success() {
                let m = api_msg(&t);
                return Err(if st.as_u16() == 401 { SErr::Auth(m) } else if m.contains("items") && m.contains("does not exist") || st.as_u16() == 404 { SErr::Failed("The items table is missing. Run supabase/schema.sql in the Supabase SQL editor.".into()) } else { SErr::Failed(format!("{m} ({st})")) });
            }
            return Ok(serde_json::from_str(&t).unwrap_or(Value::Null));
        }
        Err(SErr::Auth("Unauthorized".into()))
    }
}
impl Remote for Supa<'_> {
    async fn push(&self, rows: &[Row]) -> SR<()> {
        let body = serde_json::to_value(rows).map_err(AppErr::from)?;
        self.rest(Method::POST, &[("on_conflict", "user_id,id".into())], Some(&body), "resolution=merge-duplicates,return=minimal").await.map(|_| ())
    }
    async fn pull(&self, after: &str, limit: usize) -> SR<Vec<Row>> {
        let q = [("select", "id,kind,data,updated_at,deleted_at,server_at".to_string()), ("server_at", format!("gt.{after}")), ("order", "server_at.asc".into()), ("limit", limit.to_string())];
        let v = self.rest(Method::GET, &q, None, "").await?;
        Ok(serde_json::from_value(v).map_err(AppErr::from)?)
    }
}

pub async fn sync_now(c: &Arc<Core>) -> R<()> {
    let _g = c.sync_lock.lock().await;
    let Some((url, key)) = config(c) else {
        idle_status(c);
        return fail("Cloud sync is not set up");
    };
    if session(c).is_none() {
        idle_status(c);
        return fail("Sign in to cloud sync first");
    }
    set_status(c, "syncing", None, false);
    let supa = Supa { c, url, key };
    match sync_once(c, &supa).await {
        Ok(()) => {
            set_status(c, "synced", None, true);
            Ok(())
        }
        Err(SErr::Offline(m)) => {
            set_status(c, "offline", Some(m.clone()), false);
            fail(m)
        }
        Err(SErr::Auth(m)) => {
            let st = if session(c).is_none() { "signedout" } else { "failed" };
            set_status(c, st, Some(m.clone()), false);
            fail(m)
        }
        Err(SErr::Failed(m)) => {
            set_status(c, "failed", Some(m.clone()), false);
            fail(m)
        }
    }
}
pub async fn login(c: &Arc<Core>, email: &str, password: &str, signup: bool) -> R<()> {
    let Some((url, key)) = config(c) else { return fail("Set the Supabase URL and anon key first") };
    if email.trim().is_empty() || password.len() < 6 {
        return fail("Enter your email and a password of at least 6 characters");
    }
    let supa = Supa { c, url, key };
    let body = json!({"email": email.trim(), "password": password});
    let v = if signup { supa.auth_call("signup", &[], body).await? } else { supa.auth_call("token", &[("grant_type", "password")], body).await? };
    if v["access_token"].is_null() {
        return fail("Account created. Open the confirmation email from Supabase, then log in here.");
    }
    let uid = supa.store(&v, email.trim()).await?;
    let prev = c.meta("sync_user");
    if prev.as_deref() != Some(uid.as_str()) {
        c.del_meta("sync_cursor");
        if prev.is_some() {
            c.db(|d| Ok(d.execute("UPDATE items SET dirty=1 WHERE kind!='shortcut'", [])?))?;
        }
        c.set_meta("sync_user", &uid)?;
    }
    set_status(c, "syncing", None, false);
    c.kick.notify_one();
    Ok(())
}
pub fn logout(c: &Core) {
    c.secrets.del("supa_session");
    if let Ok(mut g) = c.supa_access.try_lock() {
        *g = None;
    }
    idle_status(c);
    c.emit("sync-status", serde_json::to_value(status(c)).unwrap_or(Value::Null));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{delete, get, list, save};
    use crate::testutil::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct Fake {
        rows: Mutex<HashMap<String, Row>>,
        clock: Mutex<i64>,
        pub on_push: Mutex<Option<Box<dyn Fn() + Send>>>,
        pub fail: Mutex<Option<String>>,
    }
    impl Fake {
        fn stamp(&self) -> String {
            let mut c = self.clock.lock().unwrap();
            *c += 1000;
            chrono::DateTime::from_timestamp_millis(1_700_000_000_000 + *c).unwrap().format(MICRO).to_string()
        }
        pub fn raw(&self, id: &str) -> Option<Row> {
            self.rows.lock().unwrap().get(id).cloned()
        }
        /// A row another device pushed: committed slightly before the cursor moved on.
        pub fn inject(&self, mut r: Row, server_at: &str) {
            r.server_at = Some(server_at.into());
            self.rows.lock().unwrap().insert(r.id.clone(), r);
        }
        pub fn last_stamp(&self) -> String {
            self.stamp()
        }
    }
    impl Remote for Fake {
        async fn push(&self, rows: &[Row]) -> SR<()> {
            if let Some(e) = self.fail.lock().unwrap().clone() {
                return Err(SErr::Failed(e));
            }
            if let Some(f) = &*self.on_push.lock().unwrap() {
                f();
            }
            for r in rows {
                let mut m = self.rows.lock().unwrap();
                if let Some(o) = m.get(&r.id) {
                    if parse_ts(&r.updated_at) < parse_ts(&o.updated_at) {
                        continue; // server-side LWW trigger drops older writes
                    }
                }
                let mut n = r.clone();
                n.server_at = Some(self.stamp());
                m.insert(r.id.clone(), n);
            }
            Ok(())
        }
        async fn pull(&self, after: &str, limit: usize) -> SR<Vec<Row>> {
            let a = parse_ts(after).unwrap();
            let mut v: Vec<Row> = self.rows.lock().unwrap().values().filter(|r| parse_ts(r.server_at.as_deref().unwrap()).unwrap() > a).cloned().collect();
            v.sort_by_key(|r| r.server_at.clone());
            v.truncate(limit);
            Ok(v)
        }
    }
    fn note(t: &str) -> Value {
        json!({"title":t,"body":"","checklist":[],"tags":[],"pinned":false})
    }
    fn title(c: &Core, id: &str) -> String {
        c.db(|d| Ok(get(d, id)?.unwrap().data["title"].as_str().unwrap().to_string())).unwrap()
    }

    #[tokio::test]
    async fn offline_edits_on_both_sides_converge() {
        let (a, _da) = test_core();
        let (b, _db) = test_core();
        let f = Fake::default();
        let n1 = save(&a, "note", None, note("one")).unwrap();
        let n2 = save(&a, "note", None, note("two")).unwrap();
        sync_once(&a, &f).await.unwrap();
        sync_once(&b, &f).await.unwrap();
        assert_eq!(list(&b, "note").unwrap().len(), 2);
        // both edit while "offline"; b edits n1 later, a edits n2 later, and each creates one
        save(&a, "note", Some(n1.id.clone()), note("one-A")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        save(&b, "note", Some(n1.id.clone()), note("one-B")).unwrap();
        save(&b, "note", Some(n2.id.clone()), note("two-B")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        save(&a, "note", Some(n2.id.clone()), note("two-A")).unwrap();
        let only_a = save(&a, "note", None, note("only-a")).unwrap();
        let only_b = save(&b, "note", None, note("only-b")).unwrap();
        for _ in 0..2 {
            sync_once(&a, &f).await.unwrap();
            sync_once(&b, &f).await.unwrap();
        }
        sync_once(&a, &f).await.unwrap();
        for c in [&a, &b] {
            assert_eq!(title(c, &n1.id), "one-B");
            assert_eq!(title(c, &n2.id), "two-A");
            assert_eq!(title(c, &only_a.id), "only-a");
            assert_eq!(title(c, &only_b.id), "only-b");
            assert_eq!(c.pending(), 0);
        }
    }
    #[tokio::test]
    async fn delete_vs_edit_is_last_write_wins() {
        let (a, _da) = test_core();
        let (b, _db) = test_core();
        let f = Fake::default();
        let x = save(&a, "note", None, note("x")).unwrap();
        let y = save(&a, "note", None, note("y")).unwrap();
        sync_once(&a, &f).await.unwrap();
        sync_once(&b, &f).await.unwrap();
        // x: delete first, edit later -> edit wins. y: edit first, delete later -> delete wins.
        delete(&a, &x.id).unwrap();
        save(&a, "note", Some(y.id.clone()), note("y2")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        save(&b, "note", Some(x.id.clone()), note("x2")).unwrap();
        delete(&b, &y.id).unwrap();
        for _ in 0..2 {
            sync_once(&a, &f).await.unwrap();
            sync_once(&b, &f).await.unwrap();
        }
        for c in [&a, &b] {
            let ids: Vec<String> = list(c, "note").unwrap().into_iter().map(|i| i.id).collect();
            assert_eq!(ids, vec![x.id.clone()]);
            assert_eq!(title(c, &x.id), "x2");
        }
    }
    #[tokio::test]
    async fn edit_during_push_keeps_dirty() {
        let (a, _d) = test_core();
        let f = Fake::default();
        let n = save(&a, "note", None, note("v1")).unwrap();
        let a2 = a.clone();
        let id = n.id.clone();
        *f.on_push.lock().unwrap() = Some(Box::new(move || {
            std::thread::sleep(std::time::Duration::from_millis(5));
            save(&a2, "note", Some(id.clone()), note("v2")).unwrap();
        }));
        sync_once(&a, &f).await.unwrap();
        assert_eq!(f.raw(&n.id).unwrap().data["title"], "v1");
        assert_eq!(a.pending(), 1, "row edited during push must stay dirty");
        *f.on_push.lock().unwrap() = None;
        sync_once(&a, &f).await.unwrap();
        assert_eq!(f.raw(&n.id).unwrap().data["title"], "v2");
        assert_eq!(a.pending(), 0);
    }
    #[tokio::test]
    async fn late_pushed_older_rows_are_still_pulled() {
        let (a, _d) = test_core();
        let f = Fake::default();
        save(&a, "note", None, note("seed")).unwrap();
        sync_once(&a, &f).await.unwrap();
        let cur = a.meta("sync_cursor").unwrap();
        let cur_t = parse_ts(&cur).unwrap();
        // another device wrote with an OLD updated_at; the server committed it 4s before our cursor
        let late_id = uuid::Uuid::new_v4().to_string();
        let row = Row { id: late_id.clone(), kind: "note".into(), data: note("late"), updated_at: "2020-01-01T00:00:00.000Z".into(), deleted_at: None, server_at: None };
        f.inject(row, &(cur_t - CD::seconds(4)).format(MICRO).to_string());
        sync_once(&a, &f).await.unwrap();
        assert_eq!(title(&a, &late_id), "late");
        assert_eq!(a.pending(), 0);
        let _ = f.last_stamp();
    }
    #[tokio::test]
    async fn failures_surface_and_pull_ignores_junk() {
        let (a, _d) = test_core();
        let f = Fake::default();
        save(&a, "note", None, note("n")).unwrap();
        *f.fail.lock().unwrap() = Some("boom".into());
        assert!(matches!(sync_once(&a, &f).await, Err(SErr::Failed(m)) if m == "boom"));
        assert_eq!(a.pending(), 1);
        f.inject(Row { id: "bad".into(), kind: "shortcut".into(), data: json!({}), updated_at: now_iso(), deleted_at: None, server_at: None }, &now_iso());
        *f.fail.lock().unwrap() = None;
        sync_once(&a, &f).await.unwrap();
        assert!(list(&a, "shortcut").unwrap().is_empty());
    }
    #[tokio::test]
    async fn rest_roundtrip_against_local_server() {
        let pushed = Arc::new(Mutex::new(String::new()));
        let p2 = pushed.clone();
        let srv = crate::testutil::Srv::start(move |req| {
            let line = req.lines().next().unwrap_or("");
            if line.starts_with("POST /auth/v1/token?grant_type=password") {
                assert!(req.contains("apikey: anon") || req.contains("Apikey: anon"));
                (200, json!({"access_token":"AT","refresh_token":"RT","expires_in":3600,"user":{"id":"u1","email":"me@example.com"}}).to_string())
            } else if line.starts_with("POST /rest/v1/items?on_conflict=user_id%2Cid") || line.starts_with("POST /rest/v1/items?on_conflict=user_id,id") {
                assert!(req.contains("resolution=merge-duplicates"));
                *p2.lock().unwrap() = req.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
                (201, String::new())
            } else if line.starts_with("GET /rest/v1/items?") {
                assert!(line.contains("server_at=gt.") && line.contains("order=server_at.asc"));
                (200, json!([{"id":"11111111-1111-1111-1111-111111111111","kind":"note","data":{"title":"from phone"},"updated_at":"2030-01-01T00:00:00.123456+00:00","deleted_at":null,"server_at":"2030-01-01T00:00:01.5+00:00"}]).to_string())
            } else {
                (404, json!({"message":"nope"}).to_string())
            }
        })
        .await;
        let (c, _d) = test_core();
        config_set(&c, "https://x.supabase.co", "anon").unwrap();
        c.set_setting("supabaseUrl", &json!(srv.base)).unwrap();
        save(&c, "note", None, note("hello")).unwrap();
        login(&c, "me@example.com", "secret1", false).await.unwrap();
        sync_now(&c).await.unwrap();
        let body: Value = serde_json::from_str(&pushed.lock().unwrap()).unwrap();
        assert_eq!((body[0]["kind"].as_str(), body[0]["data"]["title"].as_str(), body[0].get("server_at")), (Some("note"), Some("hello"), None));
        assert_eq!(list(&c, "note").unwrap().len(), 2);
        let s = status(&c);
        assert_eq!((s.state.as_str(), s.email.as_deref(), s.pending), ("synced", Some("me@example.com"), 0));
        logout(&c);
        assert_eq!(status(&c).state, "signedout");
        assert!(c.secrets.get("supa_session").is_none());
    }
    #[tokio::test]
    async fn unreachable_server_reports_offline_not_hang() {
        let (c, _d) = test_core();
        config_set(&c, "https://x.supabase.co", "anon").unwrap();
        c.set_setting("supabaseUrl", &json!("http://127.0.0.1:1")).unwrap();
        c.secrets.set("supa_session", &json!({"refresh_token":"r","email":"e@x.com","user_id":"u"}).to_string()).unwrap();
        assert!(sync_now(&c).await.is_err());
        let s = status(&c);
        assert_eq!(s.state, "offline");
        assert!(s.error.unwrap().contains("offline"));
    }
    #[test]
    fn config_and_pairing() {
        let (a, _d) = test_core();
        assert!(config_set(&a, "http://x", "k").is_err());
        assert!(pairing_code(&a).is_err());
        config_set(&a, "https://abc.supabase.co/", "anon").unwrap();
        let code = pairing_code(&a).unwrap();
        let v: Value = serde_json::from_slice(&B64.decode(code).unwrap()).unwrap();
        assert_eq!(v["u"], "https://abc.supabase.co");
        assert_eq!(v["k"], "anon");
        assert_eq!(status(&a).state, "signedout");
    }
}
