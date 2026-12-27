use crate::core::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use rand::Rng;
use reqwest::Method;
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const SCOPES: [&str; 8] = [
    "https://www.googleapis.com/auth/gmail.readonly",
    "https://www.googleapis.com/auth/calendar.events",
    "https://www.googleapis.com/auth/tasks",
    "openid",
    "email",
    "profile",
    "https://www.googleapis.com/auth/drive.metadata.readonly",
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
];
pub const COLORS: [&str; 6] = ["#8b5cf6", "#3b82f6", "#10b981", "#f59e0b", "#ef4444", "#ec4899"];

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub provider: String,
    pub email: String,
    pub label: String,
    pub color: String,
    pub unread: i64,
    pub status: String,
    pub error: Option<String>,
    pub last_sync: Option<String>,
    pub cal_status: String,
    pub cal_error: Option<String>,
    pub cal_last_sync: Option<String>,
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
/// Built into the installer by CI (GitHub secrets). A desktop client secret is not confidential (Google docs); PKCE protects the flow.
pub const BUILTIN_ID: Option<&str> = option_env!("GOOGLE_CLIENT_ID");
pub const BUILTIN_SECRET: Option<&str> = option_env!("GOOGLE_CLIENT_SECRET");
pub fn builtin() -> bool {
    matches!((BUILTIN_ID, BUILTIN_SECRET), (Some(a), Some(b)) if !a.is_empty() && !b.is_empty())
}
pub fn creds(c: &Core) -> R<(String, String)> {
    match (c.secrets.get("google_client_id"), c.secrets.get("google_client_secret")) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ if builtin() => Ok((BUILTIN_ID.unwrap_or_default().into(), BUILTIN_SECRET.unwrap_or_default().into())),
        _ => fail("Add your Google client ID and secret in Settings first"),
    }
}
/// Services the user can pick. Gmail and Drive are Google "restricted" scopes, so they are off unless chosen.
pub const SERVICES: [(&str, &[&str]); 4] = [
    ("calendar", &["https://www.googleapis.com/auth/calendar.events", "https://www.googleapis.com/auth/calendar.calendarlist.readonly"]),
    ("tasks", &["https://www.googleapis.com/auth/tasks"]),
    ("gmail", &["https://www.googleapis.com/auth/gmail.readonly"]),
    ("drive", &["https://www.googleapis.com/auth/drive.metadata.readonly"]),
];
pub fn chosen(c: &Core) -> Vec<String> {
    let v: Vec<String> = c.setting("googleServices").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_else(|| {
        // People who set up their own Google project before keep everything they had.
        let own = c.secrets.get("google_client_id").is_some();
        (if own { vec!["calendar", "tasks", "gmail", "drive"] } else { vec!["calendar", "tasks"] }).into_iter().map(String::from).collect()
    });
    let v: Vec<String> = v.into_iter().filter(|s| SERVICES.iter().any(|(n, _)| n == s)).collect();
    if v.is_empty() { vec!["calendar".into()] } else { v }
}
pub fn scopes_for(svcs: &[String]) -> Vec<&'static str> {
    let mut out = vec!["openid", "email", "profile"];
    for (n, sc) in SERVICES {
        if svcs.iter().any(|s| s == n) {
            out.extend_from_slice(sc);
        }
    }
    out
}
/// Which services this account's sign-in actually granted. Accounts from before 2.3.6 have no record: treat as all.
pub fn granted(c: &Core, id: &str) -> Vec<String> {
    match c.secrets.get(&format!("gscope:{id}")) {
        Some(s) => SERVICES.iter().filter(|(_, sc)| s.contains(sc[0])).map(|(n, _)| n.to_string()).collect(),
        None => SERVICES.iter().map(|(n, _)| n.to_string()).collect(),
    }
}
pub fn has(c: &Core, id: &str, svc: &str) -> bool {
    granted(c, id).iter().any(|s| s == svc)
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
    Ok(Account { id: r.get(0)?, provider: r.get(1)?, email: r.get(2)?, label: r.get(3)?, color: r.get(4)?, status: r.get(5)?, error: r.get(6)?, last_sync: r.get(7)?, unread: r.get(8)?, cal_status: r.get(9)?, cal_error: r.get(10)?, cal_last_sync: r.get(11)? })
}
const ACOLS: &str = "id,provider,email,label,color,status,error,last_sync,unread,cal_status,cal_error,cal_last_sync";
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
/// Gmail, Drive and Tasks only ever talk to Google accounts.
pub fn google_accounts(c: &Core) -> R<Vec<Account>> {
    Ok(accounts(c)?.into_iter().filter(|a| a.provider == "google").collect())
}
fn usable(c: &Core) -> R<Vec<Account>> {
    Ok(google_accounts(c)?.into_iter().filter(|a| a.status != "reconnect").collect())
}
pub fn google_account(c: &Core, id: &str) -> R<Account> {
    let a = account(c, id)?;
    if a.provider != "google" {
        return fail("This is not a Google account");
    }
    Ok(a)
}
pub fn account_update(c: &Core, id: &str, label: &str, color: &str) -> R<()> {
    c.db(|d| Ok(d.execute("UPDATE accounts SET label=?,color=? WHERE id=?", params![label.trim(), color, id])?))?;
    c.emit("accounts-changed", json!({}));
    Ok(())
}
pub fn mark_ok(c: &Core, id: &str) {
    let _ = c.db(|d| Ok(d.execute("UPDATE accounts SET status='ok',error=NULL,last_sync=? WHERE id=?", params![now_iso(), id])?));
}
pub fn mark_err(c: &Core, id: &str, e: &AppErr) {
    let _ = c.db(|d| Ok(d.execute("UPDATE accounts SET status='error',error=? WHERE id=? AND status!='reconnect'", params![e.msg, id])?));
}
pub fn mark_reconnect(c: &Core, id: &str) {
    mark_reconnect_msg(c, id, None)
}
pub fn mark_reconnect_msg(c: &Core, id: &str, why: Option<&str>) {
    let Ok(a) = account(c, id) else { return };
    if a.status == "reconnect" {
        return;
    }
    let who = if a.provider == "microsoft" { "Microsoft" } else { "Google" };
    let msg = why.map(String::from).unwrap_or_else(|| format!("{who} sign-in expired. Please reconnect."));
    let _ = c.db(|d| Ok(d.execute("UPDATE accounts SET status='reconnect',error=? WHERE id=?", params![msg, id])?));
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
    gcall_h(c, acct, m, url, q, body, &[]).await
}
pub async fn gcall_h(c: &Core, acct: &str, m: Method, url: &str, q: &[(&str, String)], body: Option<&Value>, hdr: &[(&str, String)]) -> R<Value> {
    for attempt in 0..2 {
        let tok = access_token(c, acct).await?;
        let r = send(c, || {
            let mut b = c.http.request(m.clone(), url).bearer_auth(&tok).query(q);
            for (k, v) in hdr {
                b = b.header(*k, v);
            }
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
    pub scope: String,
}
pub fn pkce_challenge(verifier: &str) -> String {
    B64.encode(Sha256::digest(verifier.as_bytes()))
}
fn rand_str(n: usize) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut r = rand::thread_rng();
    (0..n).map(|_| A[r.gen_range(0..A.len())] as char).collect()
}
const PAGE: &str = "<!doctype html><meta charset=utf-8><title>My Desktop Hub</title><body style=\"font-family:system-ui;background:#111827;color:#fff;display:grid;place-items:center;height:100vh;margin:0\"><div style=\"text-align:center\"><div style=\"font-size:56px\">MSG_ICON</div><h2>MSG_TITLE</h2><p style=\"color:#9ca3af\">You can close this tab and go back to My Desktop Hub.</p></div>";
async fn respond(s: &mut tokio::net::TcpStream, code: &str, body: &str) {
    let _ = s.write_all(format!("HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
    let _ = s.shutdown().await;
}
pub async fn wait_callback(l: TcpListener, state: &str, secs: u64) -> R<String> {
    wait_callback_on(vec![l], "/oauth", state, secs, "Google").await
}
async fn accept_any(ls: &[TcpListener]) -> std::io::Result<tokio::net::TcpStream> {
    match ls {
        [a, b] => tokio::select! { r = a.accept() => r.map(|x| x.0), r = b.accept() => r.map(|x| x.0) },
        [a] => a.accept().await.map(|x| x.0),
        _ => Err(std::io::Error::other("no listener")),
    }
}
/// Serve the OAuth redirect on one or two loopback listeners (IPv4 + IPv6) and return the `code`.
pub async fn wait_callback_on(ls: Vec<TcpListener>, path: &str, state: &str, secs: u64, who: &str) -> R<String> {
    let fut = async {
        loop {
            let mut s = accept_any(&ls).await?;
            let mut buf = vec![0u8; 8192];
            let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut buf)).await.ok().and_then(|r| r.ok()).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let target = req.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string();
            let Ok(u) = reqwest::Url::parse(&format!("http://127.0.0.1{target}")) else {
                respond(&mut s, "400 Bad Request", "Bad request").await;
                continue;
            };
            if u.path() != path {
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
                return fail(format!("{who} sign-in failed: {e} {}", q.get("error_description").map(|x| x.as_str()).unwrap_or("")).trim().to_string());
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
        ("scope", scopes_for(&chosen(c)).join(" ")),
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
    let scope = v["scope"].as_str().unwrap_or("").to_string();
    if !SERVICES.iter().any(|(_, sc)| scope.contains(sc[0])) {
        return fail("No service was allowed. Sign in again and tick at least one box (for example Calendar).");
    }
    let (Some(rt), Some(at)) = (v["refresh_token"].as_str(), v["access_token"].as_str()) else { return fail("Google did not return a refresh token. Remove My Desktop Hub at myaccount.google.com/permissions and retry.") };
    let at = at.to_string();
    let u = parse(send(c, || c.http.get(&c.ep.userinfo).bearer_auth(&at)).await?).await?;
    let email = u["email"].as_str().ok_or_else(|| AppErr::from("Google did not share the email address"))?.to_lowercase();
    Ok(Tokens { email, refresh: rt.into(), access: at, expires_in: v["expires_in"].as_u64().unwrap_or(3600), scope })
}
async fn store_tokens(c: &Core, id: &str, t: &Tokens) -> R<()> {
    c.secrets.set(&format!("gtoken:{id}"), &t.refresh)?;
    if !t.scope.is_empty() {
        c.secrets.set(&format!("gscope:{id}"), &t.scope)?;
        if !has(c, id, "gmail") {
            // Gmail was not allowed this time: do not keep old copies of it.
            c.db(|d| {
                d.execute("DELETE FROM mail WHERE account_id=?", [id])?;
                Ok(d.execute("UPDATE accounts SET unread=0 WHERE id=?", [id])?)
            })?;
        }
        if !has(c, id, "calendar") {
            c.db(|d| Ok(d.execute("DELETE FROM events WHERE account_id=?", [id])?))?;
        }
    }
    c.tokens.lock().await.insert(id.into(), (t.access.clone(), Instant::now() + Duration::from_secs(t.expires_in)));
    Ok(())
}
pub async fn account_add(c: &Arc<Core>, open: impl Fn(&str) -> R<()>) -> R<Account> {
    let t = run_flow(c, open, None, 300).await?;
    let existing = c.db(|d| Ok(d.query_row("SELECT id FROM accounts WHERE provider='google' AND email=?", [&t.email], |r| r.get::<_, String>(0)).ok()))?;
    let id = match existing {
        Some(id) => id,
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let n: i64 = c.db(|d| Ok(d.query_row("SELECT count(*) FROM accounts", [], |r| r.get(0))?))?;
            c.db(|d| Ok(d.execute("INSERT INTO accounts(id,provider,email,label,color) VALUES(?,'google',?,?,?)", params![id, t.email, t.email, COLORS[n as usize % COLORS.len()]])?))?;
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
    match a.provider.as_str() {
        "microsoft" => return crate::msgraph::account_reconnect(c, id, open).await,
        "google" => {}
        _ => return fail("Calendar links do not need reconnecting. Remove the link and add it again."),
    }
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
    if a.provider == "google" {
        if let Some(rt) = c.secrets.get(&format!("gtoken:{id}")) {
            let _ = send(c, || c.http.post(&c.ep.revoke).form(&[("token", rt.as_str())])).await;
        }
    }
    for k in ["gtoken", "gscope", "mstoken", "icsurl"] {
        c.secrets.del(&format!("{k}:{id}"));
    }
    c.tokens.lock().await.remove(id);
    c.db(|d| {
        for q in ["DELETE FROM mail WHERE account_id=?1", "DELETE FROM events WHERE account_id=?1", "DELETE FROM calendars WHERE account_id=?1", "DELETE FROM accounts WHERE id=?1"] {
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
    let a = google_account(c, id)?;
    let r = async {
        if has(c, id, "gmail") {
            gmail_refresh_one(c, id).await?;
            c.emit("mail-changed", json!({}));
        }
        Ok::<(), AppErr>(())
    }
    .await;
    match &r {
        Ok(()) => mark_ok(c, id),
        Err(e) if e.msg == "Reconnect needed" => {}
        Err(e) => mark_err(c, id, e),
    }
    c.emit("accounts-changed", json!({}));
    let cr = crate::cal::refresh_account(c, &a, true).await;
    r.and(cr)
}
pub async fn gmail_refresh(c: &Arc<Core>) -> R<Vec<Value>> {
    let mut out = vec![];
    for a in google_accounts(c)? {
        if a.status == "reconnect" {
            out.push(json!({"accountId": a.id, "error": "Reconnect needed"}));
            continue;
        }
        if !has(c, &a.id, "gmail") {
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
    for a in list.into_iter().filter(|a| has(c, &a.id, "gmail")) {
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

// ---------- Drive ----------
pub async fn drive_search(c: &Arc<Core>, q: &str) -> R<Vec<Value>> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    let esc = q.replace('\\', "\\\\").replace('\'', "\\'");
    let mut out: Vec<Value> = vec![];
    let mut err = None;
    for a in usable(c)?.into_iter().filter(|a| has(c, &a.id, "drive")) {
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
        Endpoints { auth: format!("{b}/auth"), token: format!("{b}/token"), userinfo: format!("{b}/userinfo"), revoke: format!("{b}/revoke"), gmail: format!("{b}/gmail"), cal: format!("{b}/cal"), tasks: format!("{b}/tasks"), drive: format!("{b}/drive"), ..Default::default() }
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
        c.set_setting("googleServices", &json!(["calendar", "tasks", "gmail", "drive"])).unwrap();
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
        assert_eq!(gmail_url("a+b@x.com", "t1"), "https://mail.google.com/mail/u/a%2Bb%40x.com/#all/t1");
        assert!(mail_from_msg("a", &json!({"id":"1"})).is_none());
    }

    #[test]
    fn services_default_to_calendar_and_tasks_and_partial_grants_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let c = Core::new(d.path().into(), Box::new(|_, _| {}), Box::new(|_, _| {})).unwrap();
        assert_eq!(chosen(&c), vec!["calendar", "tasks"]);
        let sc = scopes_for(&chosen(&c)).join(" ");
        assert!(sc.contains("calendar.events") && sc.contains("/auth/tasks") && !sc.contains("gmail") && !sc.contains("drive"));
        assert_eq!(granted(&c, "old").len(), 4);
        c.secrets.set("gscope:x", "openid https://www.googleapis.com/auth/tasks").unwrap();
        assert!(has(&c, "x", "tasks") && !has(&c, "x", "gmail") && !has(&c, "x", "calendar"));
    }
}
