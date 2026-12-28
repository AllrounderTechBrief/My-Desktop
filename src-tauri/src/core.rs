use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

#[derive(Debug, Clone)]
pub struct AppErr {
    pub msg: String,
    pub status: u16,
}
impl<E: std::fmt::Display> From<E> for AppErr {
    fn from(e: E) -> Self {
        AppErr { msg: e.to_string(), status: 0 }
    }
}
impl Serialize for AppErr {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.msg)
    }
}
pub type R<T> = Result<T, AppErr>;
pub fn fail<T>(m: impl Into<String>) -> R<T> {
    Err(AppErr { msg: m.into(), status: 0 })
}
pub fn http_err(status: u16, msg: impl Into<String>) -> AppErr {
    AppErr { msg: msg.into(), status }
}
impl AppErr {
    pub fn offline(&self) -> bool {
        self.msg.starts_with("offline:")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub data: Value,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub state: String,
    pub email: Option<String>,
    pub error: Option<String>,
    pub last_sync: Option<String>,
    pub pending: i64,
}
#[derive(Serialize, Clone)]
pub struct Clip {
    pub id: String,
    pub text: String,
    pub at: String,
}

#[derive(Clone)]
pub struct Endpoints {
    pub auth: String,
    pub token: String,
    pub userinfo: String,
    pub revoke: String,
    pub gmail: String,
    pub cal: String,
    pub tasks: String,
    pub drive: String,
    pub ms_login: String,
    pub graph: String,
    pub groq: String,
    pub openrouter: String,
}
impl Default for Endpoints {
    fn default() -> Self {
        Endpoints {
            auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            userinfo: "https://openidconnect.googleapis.com/v1/userinfo".into(),
            revoke: "https://oauth2.googleapis.com/revoke".into(),
            gmail: "https://gmail.googleapis.com/gmail/v1/users/me".into(),
            cal: "https://www.googleapis.com/calendar/v3".into(),
            tasks: "https://tasks.googleapis.com/tasks/v1".into(),
            drive: "https://www.googleapis.com/drive/v3".into(),
            ms_login: "https://login.microsoftonline.com".into(),
            graph: "https://graph.microsoft.com/v1.0".into(),
            groq: "https://api.groq.com/openai/v1".into(),
            openrouter: "https://openrouter.ai/api/v1".into(),
        }
    }
}

/// OS keyring on Windows; in-memory dev fallback elsewhere.
/// Windows Credential Manager blobs hold at most 2560 bytes and keyring stores UTF-16, so long
/// secrets are split over several entries: head `key` -> "\u{1}CH:<gen>:<n>", chunks `key#gen#i`.
pub struct Secrets {
    #[cfg(any(not(windows), test))]
    mem: Mutex<HashMap<String, String>>,
    #[cfg(test)]
    pub fail_after: Mutex<Option<usize>>,
}
const CHUNK: usize = 500;
const HEAD: &str = "\u{1}CH:";
#[cfg(all(windows, not(test)))]
impl Secrets {
    pub fn new() -> Self {
        Secrets {}
    }
    fn raw_get(&self, k: &str) -> Option<String> {
        keyring::Entry::new("MyWorkDesk", k).ok()?.get_password().ok()
    }
    fn raw_set(&self, k: &str, v: &str) -> R<()> {
        Ok(keyring::Entry::new("MyWorkDesk", k)?.set_password(v)?)
    }
    fn raw_del(&self, k: &str) {
        if let Ok(e) = keyring::Entry::new("MyWorkDesk", k) {
            let _ = e.delete_credential();
        }
    }
}
#[cfg(any(not(windows), test))]
impl Secrets {
    pub fn new() -> Self {
        Secrets {
            mem: Mutex::new(HashMap::new()),
            #[cfg(test)]
            fail_after: Mutex::new(None),
        }
    }
    fn raw_get(&self, k: &str) -> Option<String> {
        self.mem.lock().unwrap().get(k).cloned()
    }
    fn raw_set(&self, k: &str, v: &str) -> R<()> {
        #[cfg(test)]
        {
            if v.encode_utf16().count() * 2 > 2560 {
                return fail("blob too large");
            }
            let mut f = self.fail_after.lock().unwrap();
            if let Some(n) = f.as_mut() {
                if *n == 0 {
                    return fail("injected failure");
                }
                *n -= 1;
            }
        }
        self.mem.lock().unwrap().insert(k.into(), v.into());
        Ok(())
    }
    fn raw_del(&self, k: &str) {
        self.mem.lock().unwrap().remove(k);
    }
}
impl Secrets {
    fn head(&self, k: &str) -> Option<(String, usize)> {
        let h = self.raw_get(k)?;
        let r = h.strip_prefix(HEAD)?;
        let (g, n) = r.split_once(':')?;
        Some((g.to_string(), n.parse().ok()?))
    }
    fn drop_chunks(&self, k: &str, gen: &str, n: usize) {
        for i in 0..n {
            self.raw_del(&format!("{k}#{gen}#{i}"));
        }
    }
    pub fn get(&self, k: &str) -> Option<String> {
        let h = self.raw_get(k)?;
        let Some((g, n)) = self.head(k) else { return Some(h) };
        let mut out = String::new();
        for i in 0..n {
            out.push_str(&self.raw_get(&format!("{k}#{g}#{i}"))?);
        }
        Some(out)
    }
    /// New chunks are written first and the head last, so a failed write keeps the old value.
    pub fn set(&self, k: &str, v: &str) -> R<()> {
        let old = self.head(k);
        if v.chars().count() <= CHUNK && !v.starts_with(HEAD) {
            self.raw_set(k, v)?;
        } else {
            let chars: Vec<char> = v.chars().collect();
            let gen: String = format!("{:08x}", rand::random::<u32>());
            let parts: Vec<String> = chars.chunks(CHUNK).map(|c| c.iter().collect()).collect();
            let mut done = 0;
            let r = (|| -> R<()> {
                for (i, p) in parts.iter().enumerate() {
                    self.raw_set(&format!("{k}#{gen}#{i}"), p)?;
                    done = i + 1;
                }
                self.raw_set(k, &format!("{HEAD}{gen}:{}", parts.len()))
            })();
            if let Err(e) = r {
                self.drop_chunks(k, &gen, done);
                return Err(e);
            }
        }
        if let Some((g, n)) = old {
            if self.head(k).map(|(ng, _)| ng != g).unwrap_or(true) {
                self.drop_chunks(k, &g, n);
            }
        }
        Ok(())
    }
    pub fn del(&self, k: &str) {
        let h = self.head(k);
        self.raw_del(k);
        if let Some((g, n)) = h {
            self.drop_chunks(k, &g, n);
        }
    }
}

type EmitFn = Box<dyn Fn(&str, Value) + Send + Sync>;
type ToastFn = Box<dyn Fn(&str, &str) + Send + Sync>;

pub struct Core {
    pub dir: PathBuf,
    db: Mutex<Connection>,
    pub http: reqwest::Client,
    pub ep: Endpoints,
    pub secrets: Secrets,
    emit_fn: EmitFn,
    toast_fn: ToastFn,
    pub kick: Notify,
    pub sync_lock: tokio::sync::Mutex<()>,
    pub gtasks_lock: tokio::sync::Mutex<()>,
    pub flow_lock: tokio::sync::Mutex<()>,
    pub http_nr: reqwest::Client,
    pub cal_busy: Mutex<HashSet<String>>,
    pub allow_private: bool,
    pub tokens: tokio::sync::Mutex<HashMap<String, (String, Instant)>>,
    pub supa_access: tokio::sync::Mutex<Option<(String, Instant)>>,
    pub status: Mutex<SyncStatus>,
    pub clip: Mutex<VecDeque<Clip>>,
    pub last_toast: Mutex<Option<(String, Instant)>>,
    pub backoff: Duration,
    pub focused: std::sync::atomic::AtomicBool,
}

pub const SYNCED: [&str; 6] = ["task", "note", "category", "date", "bookmark", "wallfav"];
pub const KINDS: [&str; 7] = ["task", "note", "category", "date", "shortcut", "bookmark", "wallfav"];
const MIGRATIONS: [&str; 2] = [include_str!("../migrations/001_init.sql"), include_str!("../migrations/002_calendars.sql")];
pub const UA: &str = "MyWorkDesk/1.0 (personal desktop dashboard; wallpaper and weather client; reqwest)";

pub fn now_iso() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}
pub fn parse_ts(s: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&chrono::Utc))
}
pub fn norm_ts(s: &str) -> String {
    parse_ts(s).map(|d| d.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()).unwrap_or_else(|| s.to_string())
}
pub fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char)
        } else {
            o.push_str(&format!("%{:02X}", b))
        }
    }
    o
}

pub fn open_db(path: &Path) -> R<Connection> {
    let c = Connection::open(path)?;
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
    migrate(&c)?;
    Ok(c)
}
fn migrate(c: &Connection) -> R<()> {
    let v: usize = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, m) in MIGRATIONS.iter().enumerate().skip(v) {
        c.execute_batch(&format!("BEGIN; {m}; PRAGMA user_version={}; COMMIT;", i + 1))?;
    }
    c.execute("INSERT OR IGNORE INTO meta(key,value) VALUES('app','workdesk')", [])?;
    Ok(())
}

impl Core {
    pub fn new(dir: PathBuf, emit: EmitFn, toast: ToastFn) -> R<Arc<Core>> {
        std::fs::create_dir_all(&dir)?;
        let db = open_db(&dir.join("workdesk.sqlite"))?;
        let http = reqwest::Client::builder().user_agent(UA).timeout(Duration::from_secs(30)).build()?;
        Ok(Arc::new(Core {
            dir,
            db: Mutex::new(db),
            http,
            ep: Endpoints::default(),
            secrets: Secrets::new(),
            emit_fn: emit,
            toast_fn: toast,
            kick: Notify::new(),
            sync_lock: Default::default(),
            gtasks_lock: Default::default(),
            flow_lock: Default::default(),
            http_nr: reqwest::Client::builder().user_agent(UA).timeout(Duration::from_secs(40)).redirect(reqwest::redirect::Policy::none()).build()?,
            cal_busy: Default::default(),
            allow_private: false,
            tokens: Default::default(),
            supa_access: Default::default(),
            status: Mutex::new(SyncStatus { state: "off".into(), ..Default::default() }),
            clip: Default::default(),
            last_toast: Default::default(),
            backoff: Duration::from_millis(600),
            focused: Default::default(),
        }))
    }
    /// Synchronous closure access: the mutex can never be held across an await.
    pub fn db<T>(&self, f: impl FnOnce(&Connection) -> R<T>) -> R<T> {
        let g = self.db.lock().unwrap_or_else(|e| e.into_inner());
        f(&g)
    }
    pub fn emit(&self, ev: &str, payload: Value) {
        (self.emit_fn)(ev, payload)
    }
    pub fn toast(&self, title: &str, body: &str) {
        if self.setting("notifications").and_then(|v| v.as_bool()).unwrap_or(true) {
            (self.toast_fn)(title, body)
        }
    }
    pub fn setting(&self, key: &str) -> Option<Value> {
        self.db(|c| Ok(c.query_row("SELECT value FROM kv WHERE key=?", [key], |r| r.get::<_, String>(0)).optional()?))
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
    }
    pub fn setting_str(&self, key: &str) -> Option<String> {
        self.setting(key).and_then(|v| v.as_str().map(String::from)).filter(|s| !s.is_empty())
    }
    pub fn set_setting(&self, key: &str, v: &Value) -> R<()> {
        self.db(|c| {
            c.execute("INSERT INTO kv(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, v.to_string()])?;
            Ok(())
        })
    }
    pub fn settings_all(&self) -> R<Value> {
        let mut m = json!({"userName":"","theme":"dark","widgets":[],"refreshMins":5,"notifications":true,"minimizeToTray":true,"clipboardOn":false,"tasksAccount":null,"background":null,"wpLocalFolder":null,"voiceModel":"tiny_en","voiceLanguage":"en","voiceSpeak":true,"voiceShortcut":"Ctrl+Shift+Space","voiceAlwaysListen":false,"voiceWakePhrase":"Hey Hub","voiceAiEnabled":false,"voiceAiProvider":"auto","voiceOllamaModel":""});
        let rows: Vec<(String, String)> = self.db(|c| {
            let mut s = c.prepare("SELECT key,value FROM kv")?;
            let v = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
            Ok(v)
        })?;
        for (k, v) in rows {
            m[k] = serde_json::from_str(&v).unwrap_or(Value::Null);
        }
        Ok(m)
    }
    pub fn meta(&self, key: &str) -> Option<String> {
        self.db(|c| Ok(c.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0)).optional()?)).ok().flatten()
    }
    pub fn set_meta(&self, key: &str, v: &str) -> R<()> {
        self.db(|c| {
            c.execute("INSERT INTO meta(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, v])?;
            Ok(())
        })
    }
    pub fn del_meta(&self, key: &str) {
        let _ = self.db(|c| Ok(c.execute("DELETE FROM meta WHERE key=?", [key])?));
    }
    pub fn pending(&self) -> i64 {
        self.db(|c| Ok(c.query_row("SELECT count(*) FROM items WHERE dirty=1 AND kind!='shortcut'", [], |r| r.get(0))?)).unwrap_or(0)
    }
    pub fn cache_dir(&self) -> PathBuf {
        self.dir.join("wallpapers")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(s: &Secrets) -> usize {
        s.mem.lock().unwrap().len()
    }
    #[test]
    fn long_secrets_are_split_shrink_cleanly_and_survive_failed_writes() {
        let s = Secrets::new();
        let long: String = (0..4000).map(|i| char::from(b'a' + (i % 26) as u8)).collect();
        s.set("k", &long).unwrap(); // a single 4000-char blob would be refused (2560-byte limit)
        assert_eq!(s.get("k").unwrap(), long);
        assert_eq!(keys(&s), 9, "head + 8 chunks");
        let mid = &long[..1200];
        s.set("k", mid).unwrap();
        assert_eq!((s.get("k").unwrap(), keys(&s)), (mid.to_string(), 4));
        s.set("k", "short").unwrap();
        assert_eq!((s.get("k").unwrap(), keys(&s)), ("short".to_string(), 1));
        s.set("k", &long).unwrap();
        let wide: String = "é€😀".repeat(400);
        s.set("w", &wide).unwrap();
        assert_eq!(s.get("w").unwrap(), wide);
        // a write that fails half way keeps the previous value and leaves no stray chunks
        let n = keys(&s);
        *s.fail_after.lock().unwrap() = Some(3);
        assert!(s.set("k", &"Z".repeat(4000)).is_err());
        *s.fail_after.lock().unwrap() = None;
        assert_eq!((s.get("k").unwrap(), keys(&s)), (long.clone(), n));
        *s.fail_after.lock().unwrap() = Some(8);
        assert!(s.set("k", &"Z".repeat(4000)).is_err());
        *s.fail_after.lock().unwrap() = None;
        assert_eq!((s.get("k").unwrap(), keys(&s)), (long, n));
        s.del("k");
        s.del("w");
        assert_eq!(keys(&s), 0);
        assert!(s.get("k").is_none());
    }
    #[test]
    fn migration_002_keeps_001_data_and_isolates_providers() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("old.sqlite");
        {
            let c = Connection::open(&p).unwrap();
            c.execute_batch(include_str!("../migrations/001_init.sql")).unwrap();
            c.execute_batch(
                "PRAGMA user_version=1;
                 INSERT INTO items(id,kind,data,updated_at,dirty) VALUES('i1','task','{\"title\":\"keep\"}','2030-01-01T00:00:00.000Z',1);
                 INSERT INTO kv(key,value) VALUES('userName','\"Zed\"');
                 INSERT INTO accounts(id,email,label,color,status,unread) VALUES('a','a@x.com','Lbl','#fff','reconnect',4);
                 INSERT INTO events(account_id,id,data,s,e) VALUES('a','e','{}','2030','2030');
                 INSERT INTO gsync(item_id,ev_sig) VALUES('i1','sig');",
            )
            .unwrap();
        }
        let c = open_db(&p).unwrap();
        let n = |q: &str| c.query_row(q, [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((n("SELECT count(*) FROM items WHERE id='i1' AND dirty=1"), n("SELECT count(*) FROM kv"), n("SELECT count(*) FROM gsync"), n("PRAGMA user_version")), (1, 1, 1, 2));
        let (prov, st, unread, cs): (String, String, i64, String) = c.query_row("SELECT provider,status,unread,cal_status FROM accounts WHERE id='a'", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap();
        assert_eq!((prov.as_str(), st.as_str(), unread, cs.as_str()), ("google", "reconnect", 4, "ok"));
        assert_eq!(n("SELECT count(*) FROM events"), 0, "old cache dropped, refilled by the first sync");
        c.execute("INSERT INTO accounts(id,provider,email,label,color) VALUES('m','microsoft','a@x.com','M','#000')", []).unwrap();
        assert!(c.execute("INSERT INTO accounts(id,provider,email,label,color) VALUES('g2','google','a@x.com','M','#000')", []).is_err());
        c.execute("INSERT INTO events(account_id,calendar_id,id,data,s,e) VALUES('a','c','x','{}','1','2')", []).unwrap();
        c.execute("INSERT INTO events(account_id,calendar_id,id,data,s,e) VALUES('m','c','x','{}','1','2')", []).unwrap();
        // re-opening an already migrated file is a no-op
        drop(c);
        assert_eq!(open_db(&p).unwrap().query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
    }
}
