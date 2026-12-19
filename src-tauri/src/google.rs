use crate::core::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use rand::Rng;
use reqwest::Method;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const SCOPES: [&str; 7] = [
    "https://www.googleapis.com/auth/gmail.readonly",
    "https://www.googleapis.com/auth/calendar.events",
    "https://www.googleapis.com/auth/tasks",
    "openid",
    "email",
    "profile",
    "https://www.googleapis.com/auth/drive.metadata.readonly",
];
const COLORS: [&str; 6] = ["#8b5cf6", "#3b82f6", "#10b981", "#f59e0b", "#ef4444", "#ec4899"];

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub email: String,
    pub label: String,
    pub color: String,
    pub unread: i64,
    pub status: String,
    pub error: Option<String>,
    pub last_sync: Option<String>,
}
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Mail {
    pub id: String,
    pub thread_id: String,
    pub account_id: String,
    pub from: String,
    pub subject: String,
    pub snippet: String,
    pub date: String,
    pub unread: bool,
    pub starred: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CalEvent {
    pub id: Option<String>,
    pub account_id: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reminder_mins: Option<i64>,
}

// ---------- HTTP with backoff ----------
pub async fn send(c: &Core, mk: impl Fn() -> reqwest::RequestBuilder) -> R<reqwest::Response> {
    let mut delay = c.backoff;
    for attempt in 0..5 {
        match mk().send().await {
            Ok(r) => {
                let s = r.status().as_u16();
                if (s == 429 || s >= 500) && attempt < 4 {
                    let ra = r.headers().get("retry-after").and_then(|h| h.to_str().ok()).and_then(|h| h.parse::<u64>().ok());
                    tokio::time::sleep(ra.map(|s| Duration::from_secs(s.min(30))).unwrap_or(delay)).await;
                    delay *= 2;
                    continue;
                }
                return Ok(r);
            }
            Err(e) if e.is_connect() || e.is_timeout() => return fail(format!("offline: cannot reach the server ({})", e.without_url())),
            Err(e) => return fail(e.without_url().to_string()),
        }
    }
    fail("Too many retries")
}
pub fn api_msg(text: &str) -> String {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let m = v["error"]["message"].as_str().or(v["error_description"].as_str()).or(v["msg"].as_str()).or(v["message"].as_str()).or(v["error"].as_str());
    m.map(String::from).unwrap_or_else(|| text.chars().take(200).collect())
}
pub async fn parse(r: reqwest::Response) -> R<Value> {
    let st = r.status();
    let t = r.text().await?;
    if !st.is_success() {
        return Err(http_err(st.as_u16(), format!("{} ({})", api_msg(&t), st.as_u16())));
    }
    Ok(if t.trim().is_empty() { Value::Null } else { serde_json::from_str(&t)? })
}

pub fn parse_ts_opt(s: Option<&str>) -> Option<chrono::DateTime<chrono::Utc>> {
    s.and_then(parse_ts)
}

// ---------- credentials / accounts ----------
pub fn creds(c: &Core) -> R<(String, String)> {
    match (c.secrets.get("google_client_id"), c.secrets.get("google_client_secret")) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => fail("Add your Google client ID and secret in Settings first"),
    }
}
pub fn configured(c: &Core) -> bool {
    creds(c).is_ok()
}
pub fn creds_set(c: &Core, id: &str, secret: &str) -> R<()> {
    if id.trim().is_empty() || secret.trim().is_empty() {
        return fail("Client ID and secret are both required");
    }
    c.secrets.set("google_client_id", id.trim())?;
    c.secrets.set("google_client_secret", secret.trim())
}
fn row_acct(r: &rusqlite::Row) -> rusqlite::Result<Account> {
    Ok(Account { id: r.get(0)?, email: r.get(1)?, label: r.get(2)?, color: r.get(3)?, status: r.get(4)?, error: r.get(5)?, last_sync: r.get(6)?, unread: r.get(7)? })
}
const ACOLS: &str = "id,email,label,color,status,error,last_sync,unread";
pub fn accounts(c: &Core) -> R<Vec<Account>> {
    c.db(|d| {
        let mut s = d.prepare(&format!("SELECT {ACOLS} FROM accounts ORDER BY rowid"))?;
        let v = s.query_map([], row_acct)?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })
}
pub fn account(c: &Core, id: &str) -> R<Account> {
    c.db(|d| Ok(d.query_row(&format!("SELECT {ACOLS} FROM accounts WHERE id=?"), [id], row_acct)?)).map_err(|_| AppErr::from("Account not found"))
}
fn usable(c: &Core) -> R<Vec<Account>> {
    Ok(accounts(c)?.into_iter().filter(|a| a.status != "reconnect").collect())
}
pub fn account_update(c: &Core, id: &str, label: &str, color: &str) -> R<()> {
    c.db(|d| Ok(d.execute("UPDATE accounts SET label=?,color=? WHERE id=?", params![label.trim(), color, id])?))?;
    c.emit("accounts-changed", json!({}));
    Ok(())
}
fn mark_ok(c: &Core, id: &str) {
    let _ = c.db(|d| Ok(d.execute("UPDATE accounts SET status='ok',error=NULL,last_sync=? WHERE id=?", params![now_iso(), id])?));
}
pub fn mark_err(c: &Core, id: &str, e: &AppErr) {
    let _ = c.db(|d| Ok(d.execute("UPDATE accounts SET status='error',error=? WHERE id=? AND status!='reconnect'", params![e.msg, id])?));
}
pub fn mark_reconnect(c: &Core, id: &str) {
    let Ok(a) = account(c, id) else { return };
    if a.status == "reconnect" {
        return;
    }
    let _ = c.db(|d| Ok(d.execute("UPDATE accounts SET status='reconnect',error='Google sign-in expired. Please reconnect.' WHERE id=?", [id])?));
    c.toast("Reconnect needed", &format!("{} must be reconnected in Settings > Accounts.", a.email));
    c.emit("accounts-changed", json!({}));
}

// ---------- tokens ----------
pub async fn access_token(c: &Core, id: &str) -> R<String> {
    let mut cache = c.tokens.lock().await;
    if let Some((t, exp)) = cache.get(id) {
        if *exp > Instant::now() + Duration::from_secs(60) {
            return Ok(t.clone());
        }
    }
    if account(c, id)?.status == "reconnect" {
        return fail("Reconnect needed");
    }
    let Some(rt) = c.secrets.get(&format!("gtoken:{id}")) else {
        mark_reconnect(c, id);
        return fail("Reconnect needed");
    };
    let (cid, sec) = creds(c)?;
    let r = send(c, || c.http.post(&c.ep.token).form(&[("grant_type", "refresh_token"), ("refresh_token", rt.as_str()), ("client_id", cid.as_str()), ("client_secret", sec.as_str())])).await?;
    let st = r.status().as_u16();
    let body = r.text().await?;
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    if v["error"] == "invalid_grant" {
        cache.remove(id);
        mark_reconnect(c, id);
        return fail("Reconnect needed");
    }
    let Some(t) = v["access_token"].as_str().filter(|_| st < 300) else { return Err(http_err(st, format!("Token refresh failed: {}", api_msg(&body)))) };
    cache.insert(id.into(), (t.to_string(), Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600))));
    Ok(t.to_string())
}
pub async fn gcall(c: &Core, acct: &str, m: Method, url: &str, q: &[(&str, String)], body: Option<&Value>) -> R<Value> {
    for attempt in 0..2 {
        let tok = access_token(c, acct).await?;
        let r = send(c, || {
            let mut b = c.http.request(m.clone(), url).bearer_auth(&tok).query(q);
            if let Some(j) = body {
                b = b.json(j);
            }
            b
        })
        .await?;
        if r.status().as_u16() == 401 && attempt == 0 {
            c.tokens.lock().await.remove(acct);
            continue;
        }
        return parse(r).await;
    }
    fail("Unauthorized")
}

// ---------- OAuth (PKCE, loopback) ----------
pub struct Tokens {
    pub email: String,
    pub refresh: String,
    pub access: String,
    pub expires_in: u64,
}
pub fn pkce_challenge(verifier: &str) -> String {
    B64.encode(Sha256::digest(verifier.as_bytes()))
}
fn rand_str(n: usize) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut r = rand::thread_rng();
    (0..n).map(|_| A[r.gen_range(0..A.len())] as char).collect()
}
const PAGE: &str = "<!doctype html><meta charset=utf-8><title>My WorkDesk</title><body style=\"font-family:system-ui;background:#111827;color:#fff;display:grid;place-items:center;height:100vh;margin:0\"><div style=\"text-align:center\"><div style=\"font-size:56px\">MSG_ICON</div><h2>MSG_TITLE</h2><p style=\"color:#9ca3af\">You can close this tab and go back to My WorkDesk.</p></div>";
async fn respond(s: &mut tokio::net::TcpStream, code: &str, body: &str) {
    let _ = s.write_all(format!("HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
    let _ = s.shutdown().await;
}
pub async fn wait_callback(l: TcpListener, state: &str, secs: u64) -> R<String> {
    let fut = async {
        loop {
            let (mut s, _) = l.accept().await?;
            let mut buf = vec![0u8; 8192];
            let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut buf)).await.ok().and_then(|r| r.ok()).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let target = req.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string();
            let Ok(u) = reqwest::Url::parse(&format!("http://127.0.0.1{target}")) else {
                respond(&mut s, "400 Bad Request", "Bad request").await;
                continue;
            };
            if u.path() != "/oauth" {
                respond(&mut s, "404 Not Found", "Not found").await;
                continue;
            }
            let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
            if q.get("state").map(|s| s.as_str()) != Some(state) {
                respond(&mut s, "400 Bad Request", &PAGE.replace("MSG_ICON", "!").replace("MSG_TITLE", "Sign-in rejected")).await;
                return fail("Sign-in rejected: the response did not match this request");
            }
            if let Some(e) = q.get("error") {
                respond(&mut s, "200 OK", &PAGE.replace("MSG_ICON", "!").replace("MSG_TITLE", "Sign-in cancelled")).await;
                return fail(format!("Google sign-in failed: {e}"));
            }
            let Some(code) = q.get("code") else {
                respond(&mut s, "400 Bad Request", "Missing code").await;
                continue;
            };
            respond(&mut s, "200 OK", &PAGE.replace("MSG_ICON", "&#10003;").replace("MSG_TITLE", "Connected")).await;
            return Ok::<String, AppErr>(code.clone());
        }
    };
    match tokio::time::timeout(Duration::from_secs(secs), fut).await {
        Ok(r) => r,
        Err(_) => fail("Sign-in timed out after 5 minutes. Please try again."),
    }
}
pub async fn run_flow(c: &Core, open: impl Fn(&str) -> R<()>, hint: Option<&str>, timeout_secs: u64) -> R<Tokens> {
    let Ok(_g) = c.flow_lock.try_lock() else { return fail("A sign-in is already in progress") };
    let (cid, sec) = creds(c)?;
    let (verifier, state) = (rand_str(64), rand_str(32));
    let l = TcpListener::bind("127.0.0.1:0").await?;
    let redirect = format!("http://127.0.0.1:{}/oauth", l.local_addr()?.port());
    let mut p = vec![
        ("client_id", cid.clone()),
        ("redirect_uri", redirect.clone()),
        ("response_type", "code".into()),
        ("scope", SCOPES.join(" ")),
        ("code_challenge", pkce_challenge(&verifier)),
        ("code_challenge_method", "S256".into()),
        ("state", state.clone()),
        ("access_type", "offline".into()),
        ("prompt", "consent".into()),
    ];
    if let Some(h) = hint {
        p.push(("login_hint", h.into()));
    }
    open(reqwest::Url::parse_with_params(&c.ep.auth, &p)?.as_str())?;
    let code = wait_callback(l, &state, timeout_secs).await?;
    let r = send(c, || c.http.post(&c.ep.token).form(&[("grant_type", "authorization_code"), ("code", code.as_str()), ("client_id", cid.as_str()), ("client_secret", sec.as_str()), ("code_verifier", verifier.as_str()), ("redirect_uri", redirect.as_str())])).await?;
    let v = parse(r).await.map_err(|e| AppErr::from(format!("Google rejected the sign-in: {}", e.msg)))?;
    let scope = v["scope"].as_str().unwrap_or("");
    for need in &SCOPES[..3] {
        if !scope.contains(need) {
            return fail("Some permissions were not granted. Sign in again and tick every permission box.");
        }
    }
    let (Some(rt), Some(at)) = (v["refresh_token"].as_str(), v["access_token"].as_str()) else { return fail("Google did not return a refresh token. Remove My WorkDesk at myaccount.google.com/permissions and retry.") };
    let at = at.to_string();
    let u = parse(send(c, || c.http.get(&c.ep.userinfo).bearer_auth(&at)).await?).await?;
    let email = u["email"].as_str().ok_or_else(|| AppErr::from("Google did not share the email address"))?.to_lowercase();
    Ok(Tokens { email, refresh: rt.into(), access: at, expires_in: v["expires_in"].as_u64().unwrap_or(3600) })
}
async fn store_tokens(c: &Core, id: &str, t: &Tokens) -> R<()> {
    c.secrets.set(&format!("gtoken:{id}"), &t.refresh)?;
    c.tokens.lock().await.insert(id.into(), (t.access.clone(), Instant::now() + Duration::from_secs(t.expires_in)));
    Ok(())
}
pub async fn account_add(c: &Arc<Core>, open: impl Fn(&str) -> R<()>) -> R<Account> {
    let t = run_flow(c, open, None, 300).await?;
    let existing = c.db(|d| Ok(d.query_row("SELECT id FROM accounts WHERE email=?", [&t.email], |r| r.get::<_, String>(0)).ok()))?;
    let id = match existing {
        Some(id) => id,
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let n: i64 = c.db(|d| Ok(d.query_row("SELECT count(*) FROM accounts", [], |r| r.get(0))?))?;
            c.db(|d| Ok(d.execute("INSERT INTO accounts(id,email,label,color) VALUES(?,?,?,?)", params![id, t.email, t.email, COLORS[n as usize % COLORS.len()]])?))?;
            id
        }
    };
    store_tokens(c, &id, &t).await?;
    mark_ok(c, &id);
    c.emit("accounts-changed", json!({}));
    spawn_refresh(c, &id);
    account(c, &id)
}
pub async fn account_reconnect(c: &Arc<Core>, id: &str, open: impl Fn(&str) -> R<()>) -> R<Account> {
    let a = account(c, id)?;
    let t = run_flow(c, open, Some(&a.email), 300).await?;
    if t.email != a.email {
        return fail(format!("You signed in as {} but this account is {}. Try again with the right Google account.", t.email, a.email));
    }
    store_tokens(c, id, &t).await?;
    mark_ok(c, id);
    c.emit("accounts-changed", json!({}));
    spawn_refresh(c, id);
    account(c, id)
}
fn spawn_refresh(c: &Arc<Core>, id: &str) {
    let (c, id) = (c.clone(), id.to_string());
    tokio::spawn(async move {
        let _ = refresh_account(&c, &id).await;
        c.kick.notify_one();
    });
}
pub async fn account_remove(c: &Arc<Core>, id: &str) -> R<()> {
    let a = account(c, id)?;
    if let Some(rt) = c.secrets.get(&format!("gtoken:{id}")) {
        let _ = send(c, || c.http.post(&c.ep.revoke).form(&[("token", rt.as_str())])).await;
    }
    c.secrets.del(&format!("gtoken:{id}"));
    c.tokens.lock().await.remove(id);
    c.db(|d| {
        for q in ["DELETE FROM mail WHERE account_id=?1", "DELETE FROM events WHERE account_id=?1", "DELETE FROM accounts WHERE id=?1"] {
            d.execute(q, [id])?;
        }
        // unlink tasks that pointed at this account; local task content stays
        let rows: Vec<Item> = crate::items::list_all_tasks(d)?;
        for mut it in rows {
            let mut ch = false;
            for k in ["gtask", "gevent"] {
                if it.data[k]["account"] == id {
                    it.data[k] = Value::Null;
                    ch = true;
                }
            }
            if ch {
                d.execute("UPDATE items SET data=?,dirty=1 WHERE id=?", params![it.data.to_string(), it.id])?;
                d.execute("DELETE FROM gsync WHERE item_id=?", [&it.id])?;
            }
        }
        Ok(())
    })?;
    if c.setting_str("tasksAccount").as_deref() == Some(id) {
        c.set_setting("tasksAccount", &Value::Null)?;
    }
    let _ = a;
    for ev in ["accounts-changed", "mail-changed", "cal-changed"] {
        c.emit(ev, json!({}));
    }
    Ok(())
}

// ---------- Gmail ----------
fn unescape(s: &str) -> String {
    s.replace("&#39;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}
pub fn mail_from_msg(acct: &str, m: &Value) -> Option<Mail> {
    let h = |n: &str| m["payload"]["headers"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str().map(|s| s.eq_ignore_ascii_case(n)).unwrap_or(false))).and_then(|x| x["value"].as_str()).unwrap_or("").to_string();
    let from = h("From");
    let name = from.split('<').next().unwrap_or("").trim().trim_matches('"').trim().to_string();
    let from = if name.is_empty() { from.trim_matches(|c| c == '<' || c == '>').to_string() } else { name };
    let ms: i64 = m["internalDate"].as_str()?.parse().ok()?;
    let labels: Vec<&str> = m["labelIds"].as_array().map(|a| a.iter().filter_map(|l| l.as_str()).collect()).unwrap_or_default();
    Some(Mail {
        id: m["id"].as_str()?.into(),
        thread_id: m["threadId"].as_str()?.into(),
        account_id: acct.into(),
        from,
        subject: h("Subject"),
        snippet: unescape(m["snippet"].as_str().unwrap_or("")),
        date: chrono::DateTime::from_timestamp_millis(ms)?.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        unread: labels.contains(&"UNREAD"),
        starred: labels.contains(&"STARRED"),
    })
}
async fn list_ids(c: &Core, acct: &str, q: &[(&str, String)]) -> R<Vec<String>> {
    let v = gcall(c, acct, Method::GET, &format!("{}/messages", c.ep.gmail), q, None).await?;
    Ok(v["messages"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect()).unwrap_or_default())
}
async fn fetch_meta(c: &Arc<Core>, acct: &str, ids: Vec<String>) -> R<Vec<Mail>> {
    let sem = Arc::new(tokio::sync::Semaphore::new(8));
    let mut set = tokio::task::JoinSet::new();
    for id in ids {
        let (c, sem, acct) = (c.clone(), sem.clone(), acct.to_string());
        set.spawn(async move {
            let _p = sem.acquire().await;
            let q = [("format", "metadata".to_string()), ("metadataHeaders", "From".into()), ("metadataHeaders", "Subject".into()), ("metadataHeaders", "Date".into())];
            gcall(&c, &acct, Method::GET, &format!("{}/messages/{}", c.ep.gmail, enc(&id)), &q, None).await.map(|v| mail_from_msg(&acct, &v))
        });
    }
    let mut out = vec![];
    while let Some(r) = set.join_next().await {
        if let Some(m) = r.map_err(AppErr::from)?? {
            out.push(m);
        }
    }
    Ok(out)
}
fn lid(extra: &str) -> Vec<(&'static str, String)> {
    vec![("labelIds", "INBOX".into()), ("labelIds", extra.into()), ("maxResults", "200".into())]
}
async fn gmail_refresh_one(c: &Arc<Core>, a: &str) -> R<()> {
    let all = list_ids(c, a, &[("labelIds", "INBOX".to_string()), ("maxResults", "200".into())]).await?;
    let unread = list_ids(c, a, &lid("UNREAD")).await?;
    let starred = list_ids(c, a, &lid("STARRED")).await?;
    let label = gcall(c, a, Method::GET, &format!("{}/labels/INBOX", c.ep.gmail), &[], None).await?;
    let known: std::collections::HashSet<String> = c.db(|d| {
        let mut s = d.prepare("SELECT id FROM mail WHERE account_id=?")?;
        let v = s.query_map([a], |r| r.get(0))?.collect::<Result<_, _>>()?;
        Ok(v)
    })?;
    let fresh = fetch_meta(c, a, all.iter().filter(|i| !known.contains(*i)).cloned().collect()).await?;
    c.db(|d| {
        d.execute_batch("BEGIN")?;
        let r = (|| -> R<()> {
            let keep: std::collections::HashSet<&String> = all.iter().collect();
            for k in known.iter().filter(|k| !keep.contains(k)) {
                d.execute("DELETE FROM mail WHERE account_id=? AND id=?", params![a, k])?;
            }
            for m in &fresh {
                let ts = parse_ts(&m.date).map(|t| t.timestamp_millis()).unwrap_or(0);
                d.execute("INSERT OR REPLACE INTO mail(account_id,id,thread_id,sender,subject,snippet,ts,unread,starred) VALUES(?,?,?,?,?,?,?,0,0)", params![a, m.id, m.thread_id, m.from, m.subject, m.snippet, ts])?;
            }
            d.execute("UPDATE mail SET unread=0,starred=0 WHERE account_id=?", [a])?;
            for i in &unread {
                d.execute("UPDATE mail SET unread=1 WHERE account_id=? AND id=?", params![a, i])?;
            }
            for i in &starred {
                d.execute("UPDATE mail SET starred=1 WHERE account_id=? AND id=?", params![a, i])?;
            }
            d.execute("UPDATE accounts SET unread=? WHERE id=?", params![label["messagesUnread"].as_i64().unwrap_or(unread.len() as i64), a])?;
            Ok(())
        })();
        d.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        r
    })
}
pub async fn refresh_account(c: &Arc<Core>, id: &str) -> R<()> {
    let r = async {
        gmail_refresh_one(c, id).await?;
        c.emit("mail-changed", json!({}));
        cal_refresh_one(c, id).await?;
        c.emit("cal-changed", json!({}));
        Ok::<(), AppErr>(())
    }
    .await;
    match &r {
        Ok(()) => mark_ok(c, id),
        Err(e) if e.msg == "Reconnect needed" => {}
        Err(e) => mark_err(c, id, e),
    }
    c.emit("accounts-changed", json!({}));
    r
}
pub async fn gmail_refresh(c: &Arc<Core>) -> R<Vec<Value>> {
    let mut out = vec![];
    for a in accounts(c)? {
        if a.status == "reconnect" {
            out.push(json!({"accountId": a.id, "error": "Reconnect needed"}));
            continue;
        }
        let r = async {
            gmail_refresh_one(c, &a.id).await?;
            c.emit("mail-changed", json!({}));
            Ok::<(), AppErr>(())
        }
        .await;
        match r {
            Ok(()) => {
                mark_ok(c, &a.id);
                out.push(json!({"accountId": a.id}))
            }
            Err(e) => {
                if e.msg != "Reconnect needed" {
                    mark_err(c, &a.id, &e)
                }
                out.push(json!({"accountId": a.id, "error": e.msg}))
            }
        }
    }
    c.emit("accounts-changed", json!({}));
    Ok(out)
}
pub fn gmail_list(c: &Core, acct: Option<&str>) -> R<Vec<Mail>> {
    c.db(|d| {
        let mut s = d.prepare("SELECT account_id,id,thread_id,sender,subject,snippet,ts,unread,starred FROM mail WHERE (?1 IS NULL OR account_id=?1) ORDER BY ts DESC")?;
        let v = s
            .query_map([acct], |r| {
                Ok(Mail {
                    account_id: r.get(0)?,
                    id: r.get(1)?,
                    thread_id: r.get(2)?,
                    from: r.get(3)?,
                    subject: r.get(4)?,
                    snippet: r.get(5)?,
                    date: chrono::DateTime::from_timestamp_millis(r.get(6)?).map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()).unwrap_or_default(),
                    unread: r.get::<_, i64>(7)? != 0,
                    starred: r.get::<_, i64>(8)? != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })
}
pub async fn gmail_search(c: &Arc<Core>, q: &str, acct: Option<&str>) -> R<Vec<Mail>> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    let mut last_err = None;
    let list = match acct {
        Some(a) => vec![account(c, a)?],
        None => usable(c)?,
    };
    for a in list {
        let r = async {
            let ids = list_ids(c, &a.id, &[("q", q.to_string()), ("maxResults", "25".into())]).await?;
            fetch_meta(c, &a.id, ids).await
        }
        .await;
        match r {
            Ok(m) => out.extend(m),
            Err(e) => last_err = Some(e),
        }
    }
    if out.is_empty() {
        if let Some(e) = last_err {
            return Err(e);
        }
    }
    out.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(out)
}
pub fn gmail_url(email: &str, thread: &str) -> String {
    format!("https://mail.google.com/mail/u/{}/#all/{}", enc(email), enc(thread))
}

// ---------- Calendar ----------
pub fn ev_from_json(acct: &str, v: &Value) -> Option<(CalEvent, bool, String, String)> {
    if v["status"] == "cancelled" {
        return None;
    }
    let (s, e) = (&v["start"], &v["end"]);
    let all_day = s["date"].is_string();
    let g = |x: &Value| x["date"].as_str().or(x["dateTime"].as_str()).map(String::from);
    let (start, end) = (g(s)?, g(e).or_else(|| g(s))?);
    let key = |x: &str, day: bool| if day { format!("{x}T00:00:00.000Z") } else { norm_ts(x) };
    let ov = v["reminders"]["overrides"].as_array().and_then(|a| a.iter().find(|o| o["method"] == "popup")).and_then(|o| o["minutes"].as_i64());
    let ev = CalEvent {
        id: v["id"].as_str().map(String::from),
        account_id: acct.into(),
        title: v["summary"].as_str().unwrap_or("(no title)").into(),
        all_day,
        location: v["location"].as_str().map(String::from),
        notes: v["description"].as_str().map(String::from),
        link: v["htmlLink"].as_str().map(String::from),
        reminder_mins: ov,
        start: if all_day { start.clone() } else { norm_ts(&start) },
        end: if all_day { end.clone() } else { norm_ts(&end) },
    };
    let hidden = v["extendedProperties"]["private"]["workdeskTask"].is_string();
    let (ks, ke) = (key(&start, all_day), key(&end, all_day));
    Some((ev, hidden, ks, ke))
}
pub fn ev_body(e: &CalEvent) -> Value {
    let t = |x: &str| if e.all_day { json!({"date": x.get(..10).unwrap_or(x)}) } else { json!({"dateTime": x}) };
    let mut b = json!({"summary": e.title, "start": t(&e.start), "end": t(&e.end), "location": e.location.clone().unwrap_or_default(), "description": e.notes.clone().unwrap_or_default()});
    if let Some(m) = e.reminder_mins {
        b["reminders"] = json!({"useDefault": false, "overrides": [{"method": "popup", "minutes": m}]});
    }
    b
}
fn cache_event(c: &Core, ev: &CalEvent, hidden: bool, s: &str, e: &str) -> R<()> {
    c.db(|d| {
        d.execute("INSERT OR REPLACE INTO events(account_id,id,data,s,e,hidden) VALUES(?,?,?,?,?,?)", params![ev.account_id, ev.id, serde_json::to_string(ev)?, s, e, hidden as i64])?;
        Ok(())
    })
}
async fn cal_refresh_one(c: &Arc<Core>, a: &str) -> R<()> {
    let now = chrono::Utc::now();
    let fmt = |d: chrono::DateTime<chrono::Utc>| d.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let mut rows = vec![];
    let mut page: Option<String> = None;
    for _ in 0..6 {
        let mut q = vec![("singleEvents", "true".to_string()), ("orderBy", "startTime".into()), ("maxResults", "500".into()), ("timeMin", fmt(now - chrono::Duration::days(30))), ("timeMax", fmt(now + chrono::Duration::days(150)))];
        if let Some(p) = &page {
            q.push(("pageToken", p.clone()));
        }
        let v = gcall(c, a, Method::GET, &format!("{}/calendars/primary/events", c.ep.cal), &q, None).await?;
        rows.extend(v["items"].as_array().cloned().unwrap_or_default());
        match v["nextPageToken"].as_str() {
            Some(t) => page = Some(t.into()),
            None => break,
        }
    }
    c.db(|d| {
        d.execute("DELETE FROM events WHERE account_id=?", [a])?;
        Ok(())
    })?;
    for r in rows {
        if let Some((ev, hidden, s, e)) = ev_from_json(a, &r) {
            cache_event(c, &ev, hidden, &s, &e)?;
        }
    }
    Ok(())
}
pub async fn cal_refresh(c: &Arc<Core>) -> R<()> {
    let mut first = None;
    for a in usable(c)? {
        match cal_refresh_one(c, &a.id).await {
            Ok(()) => mark_ok(c, &a.id),
            Err(e) => {
                if e.msg != "Reconnect needed" {
                    mark_err(c, &a.id, &e)
                }
                first.get_or_insert(e);
            }
        }
    }
    c.emit("cal-changed", json!({}));
    c.emit("accounts-changed", json!({}));
    first.map_or(Ok(()), Err)
}
pub fn cal_list(c: &Core, from: &str, to: &str) -> R<Vec<CalEvent>> {
    let (f, t) = (norm_ts(from), norm_ts(to));
    let (f, t) = (if parse_ts(from).is_some() { f } else { format!("{}T00:00:00.000Z", from.get(..10).unwrap_or(from)) }, if parse_ts(to).is_some() { t } else { format!("{}T23:59:59.999Z", to.get(..10).unwrap_or(to)) });
    c.db(|d| {
        let mut s = d.prepare("SELECT data FROM events WHERE hidden=0 AND s<?2 AND (e>?1 OR s>=?1) ORDER BY s")?;
        let v = s.query_map([f, t], |r| r.get::<_, String>(0))?.filter_map(|r| r.ok()).filter_map(|j| serde_json::from_str(&j).ok()).collect();
        Ok(v)
    })
}
pub async fn cal_save(c: &Arc<Core>, e: CalEvent) -> R<CalEvent> {
    account(c, &e.account_id)?;
    if e.title.trim().is_empty() {
        return fail("Event title is required");
    }
    let body = ev_body(&e);
    let v = match e.id.clone().filter(|i| !i.is_empty()) {
        Some(id) => gcall(c, &e.account_id, Method::PATCH, &format!("{}/calendars/primary/events/{}", c.ep.cal, enc(&id)), &[], Some(&body)).await?,
        None => gcall(c, &e.account_id, Method::POST, &format!("{}/calendars/primary/events", c.ep.cal), &[], Some(&body)).await?,
    };
    let (ev, hidden, s, en) = ev_from_json(&e.account_id, &v).ok_or_else(|| AppErr::from("Google returned an unreadable event"))?;
    cache_event(c, &ev, hidden, &s, &en)?;
    c.emit("cal-changed", json!({}));
    Ok(ev)
}
pub async fn cal_delete(c: &Arc<Core>, acct: &str, id: &str) -> R<()> {
    match gcall(c, acct, Method::DELETE, &format!("{}/calendars/primary/events/{}", c.ep.cal, enc(id)), &[], None).await {
        Ok(_) => {}
        Err(e) if e.status == 404 || e.status == 410 => {}
        Err(e) => return Err(e),
    }
    c.db(|d| Ok(d.execute("DELETE FROM events WHERE account_id=? AND id=?", params![acct, id])?))?;
    c.emit("cal-changed", json!({}));
    Ok(())
}

// ---------- Drive ----------
pub async fn drive_search(c: &Arc<Core>, q: &str) -> R<Vec<Value>> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    let esc = q.replace('\\', "\\\\").replace('\'', "\\'");
    let mut out: Vec<Value> = vec![];
    let mut err = None;
    for a in usable(c)? {
        let qs = [("q", format!("name contains '{esc}' and trashed=false")), ("pageSize", "10".into()), ("orderBy", "modifiedTime desc".into()), ("fields", "files(id,name,webViewLink,iconLink,modifiedTime)".into())];
        match gcall(c, &a.id, Method::GET, &format!("{}/files", c.ep.drive), &qs, None).await {
            Ok(v) => out.extend(v["files"].as_array().into_iter().flatten().map(|f| json!({"accountId": a.id, "name": f["name"], "url": f["webViewLink"], "icon": f["iconLink"], "modified": f["modifiedTime"]}))),
            Err(e) => err = Some(e),
        }
    }
    if out.is_empty() {
        if let Some(e) = err {
            return Err(e);
        }
    }
    out.sort_by(|a, b| b["modified"].as_str().cmp(&a["modified"].as_str()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn eps(b: &str) -> Endpoints {
        Endpoints { auth: format!("{b}/auth"), token: format!("{b}/token"), userinfo: format!("{b}/userinfo"), revoke: format!("{b}/revoke"), gmail: format!("{b}/gmail"), cal: format!("{b}/cal"), tasks: format!("{b}/tasks"), drive: format!("{b}/drive") }
    }
    fn bearer(req: &str) -> String {
        req.lines().find_map(|l| l.strip_prefix("authorization: Bearer ").or(l.strip_prefix("Authorization: Bearer "))).unwrap_or("").trim().to_string()
    }
    /// One fake Google serving two users (a, b) distinguished by their access token.
    fn google_fake(req: &str) -> (u16, String) {
        let line = req.lines().next().unwrap_or("");
        let body = req.split("\r\n\r\n").nth(1).unwrap_or("");
        let who = bearer(req);
        let w = who.trim_start_matches("at-");
        if line.starts_with("POST /token") {
            let scope = SCOPES.join(" ");
            if body.contains("refresh_token=rt-bad") {
                return (400, json!({"error":"invalid_grant","error_description":"Token has been expired or revoked."}).to_string());
            }
            if body.contains("grant_type=authorization_code") {
                let code = body.split("code=").nth(1).unwrap_or("").split('&').next().unwrap_or("");
                if !body.contains("code_verifier=") {
                    return (400, json!({"error":"invalid_request"}).to_string());
                }
                return (200, json!({"access_token": format!("at-{code}"), "refresh_token": format!("rt-{code}"), "expires_in": 3600, "scope": scope}).to_string());
            }
            let rt = body.split("refresh_token=").nth(1).unwrap_or("").split('&').next().unwrap_or("").trim_start_matches("rt-");
            return (200, json!({"access_token": format!("at-{rt}"), "expires_in": 3600}).to_string());
        }
        if line.starts_with("GET /userinfo") {
            return (200, json!({"email": format!("{w}@example.com")}).to_string());
        }
        if line.starts_with("GET /gmail/labels/INBOX") {
            return (200, json!({"messagesUnread": if w == "a" { 7 } else { 3 }}).to_string());
        }
        if line.starts_with("GET /gmail/messages?") {
            let ids: Vec<String> = if w == "a" { vec!["a1".into(), "a2".into()] } else { vec!["b1".into()] };
            let ids: Vec<String> = if line.contains("UNREAD") { ids.into_iter().take(1).collect() } else if line.contains("STARRED") { vec![] } else { ids };
            return (200, json!({"messages": ids.iter().map(|i| json!({"id": i})).collect::<Vec<_>>()}).to_string());
        }
        if let Some(rest) = line.strip_prefix("GET /gmail/messages/") {
            let id = rest.split(['?', ' ']).next().unwrap();
            return (200, json!({"id": id, "threadId": format!("t{id}"), "internalDate": "1700000000000", "snippet": "it&#39;s &amp; ok", "labelIds": ["INBOX"], "payload": {"headers": [{"name":"From","value":"\"Ann\" <ann@x.com>"},{"name":"Subject","value": format!("subject of {id}")}]}}).to_string());
        }
        if line.starts_with("GET /cal/calendars/primary/events") {
            return (200, json!({"items": [
                {"id": format!("ev-{w}"), "summary": format!("meeting {w}"), "start": {"dateTime": "2030-01-01T10:00:00+01:00"}, "end": {"dateTime": "2030-01-01T11:00:00+01:00"}},
                {"id": "hid", "summary": "task event", "start": {"dateTime": "2030-01-01T12:00:00Z"}, "end": {"dateTime": "2030-01-01T12:30:00Z"}, "extendedProperties": {"private": {"workdeskTask": "x"}}}]}).to_string());
        }
        (404, json!({"error": {"message": "nope"}}).to_string())
    }
    fn browser(redirect_from: &str) -> impl Fn(&str) -> R<()> {
        let code = redirect_from.to_string();
        move |url: &str| {
            let u = reqwest::Url::parse(url).unwrap();
            let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
            assert_eq!(q["code_challenge_method"], "S256");
            assert_eq!((q["access_type"].as_str(), q["prompt"].as_str(), q["response_type"].as_str()), ("offline", "consent", "code"));
            assert!(q["redirect_uri"].starts_with("http://127.0.0.1:") && q["scope"].contains("drive.metadata.readonly") && q["scope"].contains("tasks"));
            let target = format!("{}?code={}&state={}", q["redirect_uri"], code, q["state"]);
            tokio::spawn(async move {
                let _ = reqwest::get(target).await;
            });
            Ok(())
        }
    }
    async fn setup() -> (Arc<Core>, tempfile::TempDir, Spy, Srv) {
        let srv = Srv::start(google_fake).await;
        let (c, d, spy) = test_core_ep(eps(&srv.base));
        creds_set(&c, "cid", "csecret").unwrap();
        (c, d, spy, srv)
    }

    #[test]
    fn pkce_s256_matches_rfc7636() {
        assert_eq!(pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(rand_str(64).len(), 64);
    }
    #[tokio::test]
    async fn callback_validates_state_and_times_out() {
        let get = |l: &TcpListener, q: &str| {
            let url = format!("http://{}/{q}", l.local_addr().unwrap());
            tokio::spawn(async move { reqwest::get(url).await.unwrap().text().await.unwrap() })
        };
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fav = get(&l, "favicon.ico");
        let ok = get(&l, "oauth?code=abc&state=S1");
        assert_eq!(wait_callback(l, "S1", 5).await.unwrap(), "abc");
        assert_eq!(fav.await.unwrap(), "Not found");
        assert!(ok.await.unwrap().contains("Connected"));
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let bad = get(&l, "oauth?code=abc&state=EVIL");
        assert!(wait_callback(l, "S1", 5).await.unwrap_err().msg.contains("rejected"));
        assert!(bad.await.unwrap().contains("rejected"));
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let _no = get(&l, "oauth?error=access_denied&state=S1");
        assert!(wait_callback(l, "S1", 5).await.unwrap_err().msg.contains("access_denied"));
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        assert!(wait_callback(l, "S1", 1).await.unwrap_err().msg.contains("timed out"));
    }
    #[tokio::test]
    async fn two_accounts_are_fully_isolated() {
        let (c, _d, _spy, _srv) = setup().await;
        let a = account_add(&c, browser("a")).await.unwrap();
        let b = account_add(&c, browser("b")).await.unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!((a.email.as_str(), b.email.as_str()), ("a@example.com", "b@example.com"));
        assert_eq!(c.secrets.get(&format!("gtoken:{}", a.id)).unwrap(), "rt-a");
        assert_eq!(c.secrets.get(&format!("gtoken:{}", b.id)).unwrap(), "rt-b");
        assert_ne!(access_token(&c, &a.id).await.unwrap(), access_token(&c, &b.id).await.unwrap());
        let res = gmail_refresh(&c).await.unwrap();
        assert!(res.iter().all(|r| r["error"].is_null()), "{res:?}");
        let la = gmail_list(&c, Some(&a.id)).unwrap();
        let lb = gmail_list(&c, Some(&b.id)).unwrap();
        assert_eq!(la.len(), 2);
        assert_eq!(lb.len(), 1);
        assert!(la.iter().all(|m| m.account_id == a.id && m.id.starts_with('a')));
        assert!(lb.iter().all(|m| m.account_id == b.id && m.id.starts_with('b')));
        assert_eq!(gmail_list(&c, None).unwrap().len(), 3);
        assert_eq!((la.iter().filter(|m| m.unread).count(), la[0].from.as_str(), la[0].snippet.as_str()), (1, "Ann", "it's & ok"));
        let (a2, b2) = (account(&c, &a.id).unwrap(), account(&c, &b.id).unwrap());
        assert_eq!((a2.unread, b2.unread), (7, 3));
        cal_refresh(&c).await.unwrap();
        let ev = cal_list(&c, "2029-12-31T00:00:00Z", "2030-01-02T00:00:00Z").unwrap();
        assert_eq!(ev.len(), 2, "task-created events are hidden");
        assert!(ev.iter().any(|e| e.account_id == a.id && e.title == "meeting a") && ev.iter().any(|e| e.account_id == b.id && e.title == "meeting b"));
        assert!(cal_list(&c, "2031-01-01", "2031-02-01").unwrap().is_empty());
        // removing A leaves B untouched and deletes A's token + cache
        account_remove(&c, &a.id).await.unwrap();
        assert!(c.secrets.get(&format!("gtoken:{}", a.id)).is_none());
        assert!(c.secrets.get(&format!("gtoken:{}", b.id)).is_some());
        assert!(gmail_list(&c, Some(&a.id)).unwrap().is_empty());
        assert_eq!(gmail_list(&c, None).unwrap().len(), 1);
        // searching A's id yields nothing of B's
        assert!(account(&c, &a.id).is_err());
    }
    #[tokio::test]
    async fn invalid_grant_marks_reconnect_with_one_toast() {
        let (c, _d, spy, srv) = setup().await;
        c.db(|d| Ok(d.execute("INSERT INTO accounts(id,email,label,color) VALUES('x','x@example.com','X','#fff')", [])?)).unwrap();
        c.secrets.set("gtoken:x", "rt-bad").unwrap();
        for _ in 0..3 {
            assert_eq!(access_token(&c, "x").await.unwrap_err().msg, "Reconnect needed");
        }
        assert_eq!(account(&c, "x").unwrap().status, "reconnect");
        assert_eq!(spy.toasts().len(), 1);
        let r = gmail_refresh(&c).await.unwrap();
        assert_eq!(r[0]["error"], "Reconnect needed");
        assert_eq!(srv.count("POST /token"), 1, "no hammering Google with a dead token");
        assert!(spy.events().contains(&"accounts-changed".to_string()));
        // reconnect with the wrong Google account is refused, the right one clears the state
        assert!(account_reconnect(&c, "x", browser("zzz")).await.unwrap_err().msg.contains("zzz@example.com"));
        c.db(|d| Ok(d.execute("UPDATE accounts SET email='zzz@example.com' WHERE id='x'", [])?)).unwrap();
        let ok = account_reconnect(&c, "x", browser("zzz")).await.unwrap();
        assert_eq!((ok.status.as_str(), c.secrets.get("gtoken:x").as_deref()), ("ok", Some("rt-zzz")));
    }
    #[tokio::test]
    async fn retries_429_and_5xx_with_backoff() {
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let srv = Srv::start(move |_| match n2.fetch_add(1, Ordering::SeqCst) {
            0 => (503, "{}".into()),
            1 => (429, "{}".into()),
            _ => (200, json!({"ok": true}).to_string()),
        })
        .await;
        let (c, _d) = test_core();
        let r = send(&c, || c.http.get(format!("{}/x", srv.base))).await.unwrap();
        assert_eq!(r.status().as_u16(), 200);
        assert_eq!(n.load(Ordering::SeqCst), 3);
        let dead = Srv::start(|_| (500, "{}".into())).await;
        let r = send(&c, || c.http.get(format!("{}/x", dead.base))).await.unwrap();
        assert_eq!((r.status().as_u16(), dead.log.lock().unwrap().len()), (500, 5));
        let e = send(&c, || c.http.get("http://127.0.0.1:1/x")).await.unwrap_err();
        assert!(e.offline());
    }
    #[test]
    fn parsers() {
        let (e, hidden, s, _) = ev_from_json("a", &json!({"id":"1","summary":"Trip","start":{"date":"2030-02-01"},"end":{"date":"2030-02-03"}})).unwrap();
        assert!(e.all_day && !hidden && e.start == "2030-02-01" && s.starts_with("2030-02-01T00"));
        assert!(ev_from_json("a", &json!({"status":"cancelled","id":"1","start":{"date":"x"},"end":{"date":"x"}})).is_none());
        let body = ev_body(&CalEvent { account_id: "a".into(), title: "T".into(), start: "2030-01-01T10:00:00.000Z".into(), end: "2030-01-01T11:00:00.000Z".into(), reminder_mins: Some(10), ..Default::default() });
        assert_eq!(body["reminders"]["overrides"][0]["minutes"], 10);
        assert_eq!(gmail_url("a+b@x.com", "t1"), "https://mail.google.com/mail/u/a%2Bb%40x.com/#all/t1");
        assert!(mail_from_msg("a", &json!({"id":"1"})).is_none());
    }
    #[tokio::test]
    async fn event_save_and_delete_roundtrip() {
        let srv = Srv::start(|req| {
            let l = req.lines().next().unwrap();
            if l.starts_with("POST /cal/calendars/primary/events") {
                (200, json!({"id":"new1","summary":"Lunch","start":{"dateTime":"2030-03-01T12:00:00Z"},"end":{"dateTime":"2030-03-01T13:00:00Z"},"htmlLink":"https://calendar.google.com/x"}).to_string())
            } else if l.starts_with("POST /token") {
                (200, json!({"access_token":"at","expires_in":3600}).to_string())
            } else if l.starts_with("DELETE") {
                (410, json!({"error":{"message":"Resource has been deleted"}}).to_string())
            } else {
                (404, "{}".into())
            }
        })
        .await;
        let (c, _d, _s) = test_core_ep(eps(&srv.base));
        creds_set(&c, "i", "s").unwrap();
        c.db(|d| Ok(d.execute("INSERT INTO accounts(id,email,label,color) VALUES('a','a@x.com','A','#fff')", [])?)).unwrap();
        c.secrets.set("gtoken:a", "rt-a").unwrap();
        let ev = cal_save(&c, CalEvent { account_id: "a".into(), title: "Lunch".into(), start: "2030-03-01T12:00:00Z".into(), end: "2030-03-01T13:00:00Z".into(), reminder_mins: Some(15), ..Default::default() }).await.unwrap();
        assert_eq!((ev.id.as_deref(), ev.link.is_some()), (Some("new1"), true));
        assert_eq!(cal_list(&c, "2030-03-01T00:00:00Z", "2030-03-02T00:00:00Z").unwrap().len(), 1);
        cal_delete(&c, "a", "new1").await.unwrap();
        assert!(cal_list(&c, "2030-03-01T00:00:00Z", "2030-03-02T00:00:00Z").unwrap().is_empty());
        assert!(cal_save(&c, CalEvent { account_id: "a".into(), ..Default::default() }).await.is_err());
    }
}
