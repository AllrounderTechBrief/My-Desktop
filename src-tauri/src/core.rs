use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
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
        }
    }
}

/// OS keyring on Windows; in-memory dev fallback elsewhere.
pub struct Secrets {
    #[cfg(any(not(windows), test))]
    mem: Mutex<HashMap<String, String>>,
}
#[cfg(all(windows, not(test)))]
impl Secrets {
    pub fn new() -> Self {
        Secrets {}
    }
    fn entry(k: &str) -> R<keyring::Entry> {
        Ok(keyring::Entry::new("MyWorkDesk", k)?)
    }
    pub fn get(&self, k: &str) -> Option<String> {
        Self::entry(k).ok()?.get_password().ok()
    }
    pub fn set(&self, k: &str, v: &str) -> R<()> {
        Ok(Self::entry(k)?.set_password(v)?)
    }
    pub fn del(&self, k: &str) {
        if let Ok(e) = Self::entry(k) {
            let _ = e.delete_credential();
        }
    }
}
#[cfg(any(not(windows), test))]
impl Secrets {
    pub fn new() -> Self {
        Secrets { mem: Mutex::new(HashMap::new()) }
    }
    pub fn get(&self, k: &str) -> Option<String> {
        self.mem.lock().unwrap().get(k).cloned()
    }
    pub fn set(&self, k: &str, v: &str) -> R<()> {
        self.mem.lock().unwrap().insert(k.into(), v.into());
        Ok(())
    }
    pub fn del(&self, k: &str) {
        self.mem.lock().unwrap().remove(k);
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
const MIGRATIONS: [&str; 1] = [include_str!("../migrations/001_init.sql")];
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
        let mut m = json!({"userName":"","theme":"dark","widgets":[],"refreshMins":5,"notifications":true,"minimizeToTray":true,"clipboardOn":false,"tasksAccount":null,"background":null,"wpLocalFolder":null});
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
