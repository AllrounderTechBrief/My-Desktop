//! Microsoft 365 / Exchange calendars through Microsoft Graph (public client, PKCE, no secret).
use crate::cal::*;
use crate::core::*;
use crate::google::{account, mark_ok, mark_reconnect_msg, parse as parse_resp, send, wait_callback_on, Account, COLORS};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use chrono::{Datelike, Utc};
use rand::Rng;
use reqwest::Method;
use rusqlite::params;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpListener;

pub const SCOPE: &str = "openid profile email offline_access User.Read Calendars.ReadWrite";
const PREFER: &str = "outlook.timezone=\"UTC\", IdType=\"ImmutableId\", odata.maxpagesize=100, outlook.body-content-type=\"text\"";
const MAX_PAGES: usize = 100;

// ---------- credentials + error mapping ----------
pub fn creds(c: &Core) -> R<(String, String)> {
    match c.secrets.get("ms_client_id") {
        Some(id) => Ok((id, c.secrets.get("ms_tenant").unwrap_or_else(|| "common".into()))),
        None if builtin() => Ok((BUILTIN_ID.unwrap_or_default().into(), "common".into())),
        None => fail("Add your Microsoft application (client) ID in Settings first"),
    }
}
/// Public-client app ID built in by CI (GitHub secret MS_CLIENT_ID); no secret exists for this flow.
pub const BUILTIN_ID: Option<&str> = option_env!("MS_CLIENT_ID");
pub fn builtin() -> bool {
    BUILTIN_ID.is_some_and(|s| !s.is_empty())
}
pub fn configured(c: &Core) -> bool {
    creds(c).is_ok()
}
pub fn creds_set(c: &Core, client_id: &str, tenant: Option<&str>) -> R<()> {
    let id = client_id.trim();
    let tenant = tenant.map(str::trim).filter(|t| !t.is_empty()).unwrap_or("common");
    let ok = |s: &str| !s.is_empty() && s.len() <= 80 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    if !ok(id) || !ok(tenant) {
        return fail("The application ID and tenant may only contain letters, numbers, dashes and dots");
    }
    c.secrets.set("ms_client_id", id)?;
    c.secrets.set("ms_tenant", tenant)
}
#[derive(Debug, PartialEq)]
pub enum Fail {
    Consent,
    Reconnect(String),
    Other(String),
}
/// Map an Azure AD error to what the user must do. Policy is never worked around.
pub fn classify(err: &str, desc: &str) -> Fail {
    let code: String = desc.find("AADSTS").map(|i| desc[i + 6..].chars().take_while(|c| c.is_ascii_digit()).collect()).unwrap_or_default();
    let d = desc.to_lowercase();
    if ["65001", "90094", "90095", "900941"].contains(&code.as_str()) || err == "consent_required" || (err == "access_denied" && (d.contains("admin") || d.contains("consent"))) {
        Fail::Consent
    } else if code == "53003" {
        Fail::Reconnect("Your organisation's conditional access policy blocked this sign-in. Ask your administrator, then reconnect.".into())
    } else if ["invalid_grant", "interaction_required", "login_required"].contains(&err) || ["50076", "50079", "700082"].contains(&code.as_str()) {
        Fail::Reconnect("Microsoft sign-in expired. Please reconnect.".into())
    } else {
        Fail::Other(if desc.is_empty() { err.to_string() } else { desc.lines().next().unwrap_or("").chars().take(200).collect() })
    }
}
fn classify_body(body: &str) -> Fail {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    classify(v["error"].as_str().unwrap_or(""), v["error_description"].as_str().unwrap_or(""))
}
fn endpoint(c: &Core, tenant: &str, p: &str) -> String {
    format!("{}/{}/oauth2/v2.0/{p}", c.ep.ms_login, tenant)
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
        return fail(RECONNECT);
    }
    let Some(rt) = c.secrets.get(&format!("mstoken:{id}")) else {
        mark_reconnect_msg(c, id, None);
        return fail(RECONNECT);
    };
    let (cid, tenant) = creds(c)?;
    let r = send(c, || c.http.post(endpoint(c, &tenant, "token")).form(&[("grant_type", "refresh_token"), ("refresh_token", rt.as_str()), ("client_id", cid.as_str()), ("scope", SCOPE)])).await?;
    let st = r.status().as_u16();
    let body = r.text().await?;
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let Some(at) = v["access_token"].as_str().filter(|_| st < 300) else {
        return match classify_body(&body) {
            Fail::Consent => fail(CONSENT_MSG),
            Fail::Reconnect(t) => {
                cache.remove(id);
                mark_reconnect_msg(c, id, Some(&t));
                fail(RECONNECT)
            }
            Fail::Other(m) => Err(http_err(st, format!("Microsoft token refresh failed: {m}"))),
        };
    };
    // refresh tokens rotate: keep the newest one
    if let Some(n) = v["refresh_token"].as_str() {
        c.secrets.set(&format!("mstoken:{id}"), n)?;
    }
    cache.insert(id.into(), (at.to_string(), Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600))));
    Ok(at.to_string())
}
pub async fn mcall(c: &Core, acct: &str, m: Method, url: &str, body: Option<&Value>, hdr: &[(&str, String)]) -> R<Value> {
    for attempt in 0..2 {
        let tok = access_token(c, acct).await?;
        let r = send(c, || {
            let mut b = c.http.request(m.clone(), url).bearer_auth(&tok).header("Prefer", PREFER);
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
        return parse_resp(r).await;
    }
    fail("Unauthorized")
}
/// nextLink / deltaLink are only followed on the Graph host, so a bad link cannot send the token elsewhere.
fn safe_link(c: &Core, link: &str) -> R<String> {
    let (u, g) = (reqwest::Url::parse(link), reqwest::Url::parse(&c.ep.graph));
    match (u, g) {
        (Ok(u), Ok(g)) if u.host_str() == g.host_str() && u.port_or_known_default() == g.port_or_known_default() && u.scheme() == g.scheme() => Ok(link.to_string()),
        _ => fail("Microsoft sent an unexpected link. Sync stopped."),
    }
}

// ---------- sign-in ----------
struct Tokens {
    email: String,
    refresh: String,
    access: String,
    expires_in: u64,
}
fn rand_str(n: usize) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut r = rand::thread_rng();
    (0..n).map(|_| A[r.gen_range(0..A.len())] as char).collect()
}
async fn run_flow(c: &Core, open: impl Fn(&str) -> R<()>, hint: Option<&str>) -> R<Tokens> {
    let Ok(_g) = c.flow_lock.try_lock() else { return fail("A sign-in is already in progress") };
    let (cid, tenant) = creds(c)?;
    let (verifier, state) = (rand_str(64), rand_str(32));
    let l4 = TcpListener::bind("127.0.0.1:0").await?;
    let port = l4.local_addr()?.port();
    let mut ls = vec![l4];
    if let Ok(l6) = TcpListener::bind(("::1", port)).await {
        ls.push(l6);
    }
    let redirect = format!("http://localhost:{port}");
    let mut p = vec![
        ("client_id", cid.clone()),
        ("response_type", "code".into()),
        ("redirect_uri", redirect.clone()),
        ("response_mode", "query".into()),
        ("scope", SCOPE.into()),
        ("code_challenge", B64.encode(Sha256::digest(verifier.as_bytes()))),
        ("code_challenge_method", "S256".into()),
        ("state", state.clone()),
        ("prompt", "select_account".into()),
    ];
    if let Some(h) = hint {
        p.push(("login_hint", h.into()));
    }
    open(reqwest::Url::parse_with_params(&endpoint(c, &tenant, "authorize"), &p)?.as_str())?;
    let code = match wait_callback_on(ls, "/", &state, 300, "Microsoft").await {
        Ok(code) => code,
        Err(e) if e.msg.contains("sign-in failed") => {
            return match classify(if e.msg.contains("access_denied") { "access_denied" } else { "" }, &e.msg) {
                Fail::Consent => fail(CONSENT_MSG),
                _ => Err(e),
            }
        }
        Err(e) => return Err(e),
    };
    let r = send(c, || c.http.post(endpoint(c, &tenant, "token")).form(&[("grant_type", "authorization_code"), ("code", code.as_str()), ("client_id", cid.as_str()), ("code_verifier", verifier.as_str()), ("redirect_uri", redirect.as_str()), ("scope", SCOPE)])).await?;
    let (st, body) = (r.status().as_u16(), r.text().await?);
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let (Some(at), true) = (v["access_token"].as_str(), st < 300) else {
        return match classify_body(&body) {
            Fail::Consent => fail(CONSENT_MSG),
            Fail::Reconnect(t) | Fail::Other(t) => fail(format!("Microsoft rejected the sign-in: {t}")),
        };
    };
    if !v["scope"].as_str().unwrap_or("").to_lowercase().contains("calendars.readwrite") {
        return fail("The calendar permission was not granted. Sign in again and accept it, or ask your administrator.");
    }
    let Some(rt) = v["refresh_token"].as_str() else { return fail("Microsoft did not return a refresh token") };
    let at = at.to_string();
    let me = parse_resp(send(c, || c.http.get(format!("{}/me", c.ep.graph)).query(&[("$select", "mail,userPrincipalName")]).bearer_auth(&at)).await?).await?;
    let email = me["mail"].as_str().filter(|m| m.contains('@')).or(me["userPrincipalName"].as_str()).ok_or_else(|| AppErr::from("Microsoft did not share the account name"))?.to_lowercase();
    Ok(Tokens { email, refresh: rt.into(), access: at, expires_in: v["expires_in"].as_u64().unwrap_or(3600) })
}
async fn store(c: &Core, id: &str, t: &Tokens) -> R<()> {
    c.secrets.set(&format!("mstoken:{id}"), &t.refresh)?;
    c.tokens.lock().await.insert(id.into(), (t.access.clone(), Instant::now() + Duration::from_secs(t.expires_in)));
    Ok(())
}
fn spawn_sync(c: &Arc<Core>, a: Account) {
    let c = c.clone();
    tokio::spawn(async move {
        let _ = refresh_account(&c, &a, true).await;
    });
}
pub async fn account_add(c: &Arc<Core>, open: impl Fn(&str) -> R<()>) -> R<Account> {
    let t = run_flow(c, open, None).await?;
    let existing = c.db(|d| Ok(d.query_row("SELECT id FROM accounts WHERE provider='microsoft' AND email=?", [&t.email], |r| r.get::<_, String>(0)).ok()))?;
    let id = match existing {
        Some(id) => id,
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let n: i64 = c.db(|d| Ok(d.query_row("SELECT count(*) FROM accounts", [], |r| r.get(0))?))?;
            c.db(|d| Ok(d.execute("INSERT INTO accounts(id,provider,email,label,color) VALUES(?,'microsoft',?,?,?)", params![id, t.email, t.email, COLORS[n as usize % COLORS.len()]])?))?;
            id
        }
    };
    store(c, &id, &t).await?;
    mark_ok(c, &id);
    c.emit("accounts-changed", json!({}));
    let a = account(c, &id)?;
    spawn_sync(c, a.clone());
    Ok(a)
}
pub async fn account_reconnect(c: &Arc<Core>, id: &str, open: impl Fn(&str) -> R<()>) -> R<Account> {
    let a = account(c, id)?;
    let t = run_flow(c, open, Some(&a.email)).await?;
    if t.email != a.email {
        return fail(format!("You signed in as {} but this account is {}. Try again with the right Microsoft account.", t.email, a.email));
    }
    store(c, id, &t).await?;
    mark_ok(c, id);
    let a = account(c, id)?;
    c.emit("accounts-changed", json!({}));
    spawn_sync(c, a.clone());
    Ok(a)
}

// ---------- parsing ----------
fn zone(v: &Value) -> Option<chrono_tz::Tz> {
    v.as_str().and_then(tz_by_name)
}
/// (start, end) strings for the UI model. All-day events are rebuilt as plain dates in the zone they were created in,
/// because Graph converts their midnight to the requested zone (UTC) and a naive date would shift by a day.
fn times(v: &Value) -> Option<(bool, String, String)> {
    let all_day = v["isAllDay"].as_bool().unwrap_or(false);
    let one = |side: &str, orig: &str| -> Option<String> {
        let (dt, z) = (v[side]["dateTime"].as_str()?, v[side]["timeZone"].as_str().unwrap_or("UTC"));
        let n = parse_naive(dt)?;
        let in_utc = z.eq_ignore_ascii_case("utc");
        if all_day {
            let d = if in_utc { day_in(dt, zone(&v[orig])) } else { Some(n.date()) };
            return d.map(|d| d.to_string());
        }
        let utc = if in_utc { chrono::TimeZone::from_utc_datetime(&Utc, &n) } else { wall_to_utc(n, tz_by_name(z)?) };
        Some(utc_iso(utc))
    };
    Some((all_day, one("start", "originalStartTimeZone")?, one("end", "originalEndTimeZone")?))
}
pub fn parse(acct: &str, cal: &str, cal_editable: bool, v: &Value) -> Option<Row> {
    let id = v["id"].as_str()?;
    let (all_day, start, end) = times(v)?;
    let mine = v["isOrganizer"].as_bool().unwrap_or(true);
    let private = ["private", "confidential"].contains(&v["sensitivity"].as_str().unwrap_or(""));
    let loc = v["location"]["displayName"].as_str().filter(|s| !s.is_empty()).map(String::from);
    let notes = match v["body"]["contentType"].as_str() {
        Some("html") => v["bodyPreview"].as_str(),
        _ => v["body"]["content"].as_str().or(v["bodyPreview"].as_str()),
    }
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty() && !(private && !mine));
    let direct = v["onlineMeeting"]["joinUrl"].as_str().or(v["onlineMeetingUrl"].as_str()).map(String::from);
    let (join_url, jk) = match direct.or_else(|| find_join(&[loc.as_deref().unwrap_or(""), notes.as_deref().unwrap_or("")]).map(|x| x.0)) {
        Some(u) => {
            let k = join_kind(&u).unwrap_or(if v["onlineMeetingProvider"].as_str().unwrap_or("").starts_with("teams") { "teams" } else { "other" });
            (Some(u), Some(k.to_string()))
        }
        None => (None, None),
    };
    let reason = if !cal_editable {
        Some("This calendar is read-only")
    } else if !mine {
        Some("Organised by someone else")
    } else {
        None
    };
    let resp = v["responseStatus"]["response"].as_str().unwrap_or("");
    let show = v["showAs"].as_str().unwrap_or("");
    let status = if resp == "declined" {
        "declined"
    } else if resp == "tentativelyAccepted" || show == "tentative" {
        "tentative"
    } else if show == "free" {
        "free"
    } else {
        "confirmed"
    };
    let ty = v["type"].as_str().unwrap_or("");
    let tx = |k: &str| v[k].as_str().map(String::from);
    let ev = CalEvent {
        id: Some(id.into()),
        account_id: acct.into(),
        calendar_id: cal.into(),
        provider: "microsoft".into(),
        title: v["subject"].as_str().filter(|s| !s.is_empty()).unwrap_or("(no title)").into(),
        start,
        end,
        all_day,
        tz: zone(&v["originalStartTimeZone"]).map(|z| z.name().to_string()),
        location: loc,
        notes,
        link: tx("webLink"),
        join_url,
        join_kind: jk,
        reminder_mins: if v["isReminderOn"].as_bool().unwrap_or(false) { v["reminderMinutesBeforeStart"].as_i64() } else { None },
        categories: v["categories"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        editable: reason.is_none(),
        read_only_reason: reason.map(String::from),
        recurring: ty == "occurrence" || ty == "exception" || v["seriesMasterId"].is_string(),
        series_id: tx("seriesMasterId"),
        status: Some(status.into()),
        organizer: v["organizer"]["emailAddress"]["name"].as_str().or(v["organizer"]["emailAddress"]["address"].as_str()).map(String::from),
        etag: tx("@odata.etag"),
        ..Default::default()
    };
    Some(Row { ev, hidden: false, uid: tx("iCalUId"), mine })
}

// ---------- sync ----------
struct Feed {
    items: Vec<Value>,
    delta: Option<String>,
}
async fn feed(c: &Core, acct: &str, start: String) -> R<Feed> {
    let mut f = Feed { items: vec![], delta: None };
    let mut url = start;
    for _ in 0..MAX_PAGES {
        let v = mcall(c, acct, Method::GET, &url, None, &[]).await?;
        f.items.extend(v["value"].as_array().cloned().unwrap_or_default());
        if let Some(n) = v["@odata.nextLink"].as_str() {
            url = safe_link(c, n)?;
        } else {
            f.delta = v["@odata.deltaLink"].as_str().map(String::from);
            return Ok(f);
        }
    }
    fail("Calendar is too large to sync")
}
/// Turn a feed into upserts and removals. Delta occurrences can arrive with reduced fields: merge the series master.
async fn build(c: &Core, acct: &str, cal: &CalRow, items: Vec<Value>) -> R<(Vec<Row>, Vec<String>)> {
    let mut masters: HashMap<String, Value> = items.iter().filter(|i| i["type"] == "seriesMaster").filter_map(|i| Some((i["id"].as_str()?.to_string(), i.clone()))).collect();
    let (mut up, mut gone) = (vec![], vec![]);
    for it in items {
        let Some(id) = it["id"].as_str() else { continue };
        if it.get("@removed").is_some() || it["isCancelled"] == true {
            gone.push(id.to_string());
            continue;
        }
        if it["type"] == "seriesMaster" {
            continue;
        }
        let mut full = it.clone();
        if it.get("subject").is_none() {
            if let Some(m) = it["seriesMasterId"].as_str() {
                if !masters.contains_key(m) {
                    match mcall(c, acct, Method::GET, &format!("{}/me/events/{}", c.ep.graph, enc(m)), None, &[]).await {
                        Ok(v) => {
                            masters.insert(m.to_string(), v);
                        }
                        Err(e) if e.status == 404 => {}
                        Err(e) => return Err(e),
                    }
                }
                match masters.get(m) {
                    Some(base) => {
                        full = base.clone();
                        for (k, v) in it.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
                            full[k] = v.clone();
                        }
                    }
                    None => continue,
                }
            }
        }
        if let Some(r) = parse(acct, &cal.id, cal.editable, &full) {
            up.push(r);
        }
    }
    Ok((up, gone))
}
fn window_url(c: &Core, cal: &str, kind: &str) -> String {
    let now = Utc::now();
    let f = |d: chrono::DateTime<Utc>| d.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    format!("{}/me/calendars/{}/calendarView{kind}?startDateTime={}&endDateTime={}", c.ep.graph, enc(cal), enc(&f(now - chrono::Duration::days(30))), enc(&f(now + chrono::Duration::days(180))))
}
async fn sync_cal(c: &Core, acct: &str, cal: &CalRow) -> R<()> {
    if let (Some(link), false) = (cal.sync.as_deref().filter(|s| s.starts_with("http")), full_due(cal)) {
        match feed(c, acct, safe_link(c, link)?).await {
            Ok(f) => {
                let (up, gone) = build(c, acct, cal, f.items).await?;
                apply_events(c, acct, &cal.id, &up, &gone)?;
                cal_done(c, acct, &cal.id, f.delta.as_deref().or(Some(link)), false, None);
                return Ok(());
            }
            Err(e) if e.status == 410 => {} // syncStateNotFound: full resync
            Err(e) => return Err(e),
        }
    }
    let (f, delta) = match feed(c, acct, window_url(c, &cal.id, "/delta")).await {
        Ok(f) => (f, true),
        // a calendar without delta support: plain calendarView, replaced as a whole every time
        Err(e) if e.status == 400 || e.status == 501 => (feed(c, acct, format!("{}&$top=100", window_url(c, &cal.id, ""))).await?, false),
        Err(e) => return Err(e),
    };
    let (up, _) = build(c, acct, cal, f.items).await?;
    replace_events(c, acct, &cal.id, &up)?;
    cal_done(c, acct, &cal.id, if delta { f.delta.as_deref() } else { Some("plain") }, true, None);
    Ok(())
}
async fn list_calendars(c: &Core, acct: &str) -> R<Vec<CalMeta>> {
    let mut out = vec![];
    let mut url = format!("{}/me/calendars?$top=100", c.ep.graph);
    for _ in 0..10 {
        let v = mcall(c, acct, Method::GET, &url, None, &[]).await?;
        for i in v["value"].as_array().into_iter().flatten() {
            let Some(id) = i["id"].as_str() else { continue };
            let col = i["hexColor"].as_str().filter(|h| h.len() == 7 && h.starts_with('#')).map(String::from);
            out.push(CalMeta { id: id.into(), name: i["name"].as_str().unwrap_or(id).into(), pcolor: col, editable: i["canEdit"].as_bool().unwrap_or(false), visible: true, primary: i["isDefaultCalendar"].as_bool().unwrap_or(false) });
        }
        match v["@odata.nextLink"].as_str() {
            Some(n) => url = safe_link(c, n)?,
            None => break,
        }
    }
    Ok(out)
}
pub async fn sync(c: &Arc<Core>, acct: &str) -> R<()> {
    let metas = list_calendars(c, acct).await?;
    upsert_calendars(c, acct, &metas)?;
    let mut first = None;
    for cal in calendars_of(c, acct)? {
        if let Err(e) = sync_cal(c, acct, &cal).await {
            if e.msg == RECONNECT || e.msg == CONSENT_MSG || e.offline() {
                return Err(e);
            }
            cal_done(c, acct, &cal.id, cal.sync.as_deref(), false, Some(&e.msg));
            first.get_or_insert(e);
        }
    }
    first.map_or(Ok(()), Err)
}

// ---------- writes ----------
fn when(t: &Times, s: &str) -> Value {
    let dt = if t.all_day { format!("{}T00:00:00", s.get(..10).unwrap_or(s)) } else { s.to_string() };
    json!({"dateTime": dt, "timeZone": t.tz.name()})
}
fn recurrence(e: &CalEvent, t: &Times) -> R<Option<Value>> {
    let Some(r) = e.recur.as_deref() else { return Ok(None) };
    let Some(d) = date_of(&t.start) else { return fail("Pick a valid date") };
    let dow = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"][d.weekday().num_days_from_monday() as usize];
    let pat = match r {
        "daily" => json!({"type": "daily", "interval": 1}),
        "weekdays" => json!({"type": "weekly", "interval": 1, "daysOfWeek": ["monday", "tuesday", "wednesday", "thursday", "friday"], "firstDayOfWeek": "monday"}),
        "weekly" => json!({"type": "weekly", "interval": 1, "daysOfWeek": [dow], "firstDayOfWeek": "monday"}),
        "monthly" => json!({"type": "absoluteMonthly", "interval": 1, "dayOfMonth": d.day()}),
        "yearly" => json!({"type": "absoluteYearly", "interval": 1, "dayOfMonth": d.day(), "month": d.month()}),
        _ => return fail("Unknown repeat option"),
    };
    let range = match e.recur_until.as_deref().filter(|u| !u.is_empty()) {
        Some(u) => {
            let Some(u) = date_of(u) else { return fail("Pick a valid repeat-until date") };
            json!({"type": "endDate", "startDate": d.to_string(), "endDate": u.to_string()})
        }
        None => json!({"type": "noEnd", "startDate": d.to_string()}),
    };
    Ok(Some(json!({"pattern": pat, "range": range})))
}
fn body_of(e: &CalEvent) -> Value {
    json!({"contentType": "text", "content": e.notes.clone().unwrap_or_default()})
}
pub async fn save(c: &Arc<Core>, e: CalEvent, scope: &str) -> R<CalEvent> {
    let ed = prepare(c, &e, scope, "microsoft")?;
    let t = out_times(c, &e)?;
    let (v, recurring_write) = match &ed.old {
        None => {
            let mut b = json!({"subject": e.title, "start": when(&t, &t.start), "end": when(&t, &t.end), "isAllDay": t.all_day, "location": {"displayName": e.location.clone().unwrap_or_default()}, "body": body_of(&e), "categories": e.categories,
                "isReminderOn": e.reminder_mins.is_some()});
            if let Some(m) = e.reminder_mins {
                b["reminderMinutesBeforeStart"] = json!(m);
            }
            let rec = recurrence(&e, &t)?;
            let rw = rec.is_some();
            if let Some(r) = rec {
                b["recurrence"] = r;
            }
            (mcall(c, &e.account_id, Method::POST, &format!("{}/me/calendars/{}/events", c.ep.graph, enc(&e.calendar_id)), Some(&b), &[]).await?, rw)
        }
        Some(old) => {
            let mut b = json!({});
            if ed.title {
                b["subject"] = json!(e.title);
            }
            if ed.location {
                b["location"] = json!({"displayName": e.location.clone().unwrap_or_default()});
            }
            if ed.notes {
                b["body"] = body_of(&e);
            }
            if ed.reminder {
                b["isReminderOn"] = json!(e.reminder_mins.is_some());
                if let Some(m) = e.reminder_mins {
                    b["reminderMinutesBeforeStart"] = json!(m);
                }
            }
            if e.categories != old.ev.categories {
                b["categories"] = json!(e.categories);
            }
            if ed.time {
                b["start"] = when(&t, &t.start);
                b["end"] = when(&t, &t.end);
                b["isAllDay"] = json!(t.all_day);
            }
            if b.as_object().map(|o| o.is_empty()).unwrap_or(true) {
                return Ok(old.ev.clone());
            }
            let id = ed.series.clone().or(old.ev.id.clone()).unwrap_or_default();
            let etag = if ed.series.is_none() { e.etag.clone().or(old.ev.etag.clone()) } else { None };
            let h: Vec<(&str, String)> = etag.into_iter().map(|t| ("If-Match", t)).collect();
            let v = match mcall(c, &e.account_id, Method::PATCH, &format!("{}/me/events/{}", c.ep.graph, enc(&id)), Some(&b), &h).await {
                Err(x) if x.status == 412 => return Err(stale(c, &e.account_id).await),
                r => r?,
            };
            (v, ed.series.is_some())
        }
    };
    let Some(row) = parse(&e.account_id, &e.calendar_id, ed.cal.editable, &v) else { return fail("Microsoft returned an unreadable event") };
    if recurring_write {
        if let Ok(a) = account(c, &e.account_id) {
            let _ = refresh_account(c, &a, true).await;
        }
        let mut ev = row.ev;
        ev.recurring = true;
        return Ok(ev);
    }
    apply_events(c, &e.account_id, &e.calendar_id, std::slice::from_ref(&row), &[])?;
    Ok(row.ev)
}
pub async fn delete(c: &Arc<Core>, acct: &str, cal: &str, old: &Row, series: Option<String>) -> R<()> {
    let id = series.clone().or(old.ev.id.clone()).unwrap_or_default();
    let etag = if series.is_none() { old.ev.etag.clone() } else { None };
    let h: Vec<(&str, String)> = etag.into_iter().map(|t| ("If-Match", t)).collect();
    match mcall(c, acct, Method::DELETE, &format!("{}/me/events/{}", c.ep.graph, enc(&id)), None, &h).await {
        Ok(_) => {}
        Err(e) if e.status == 404 || e.status == 410 => {}
        Err(e) if e.status == 412 => return Err(stale(c, acct).await),
        Err(e) => return Err(e),
    }
    match series {
        Some(s) => {
            drop_series(c, acct, cal, &s);
            drop_event(c, acct, cal, &s);
        }
        None => drop_event(c, acct, cal, old.ev.id.as_deref().unwrap_or("")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    fn eps(b: &str) -> Endpoints {
        Endpoints { ms_login: format!("{b}/login"), graph: format!("{b}/v1.0"), ..Default::default() }
    }
    fn mev(id: &str, subj: &str) -> Value {
        json!({"id": id, "@odata.etag": format!("W/\"{id}\""), "subject": subj, "iCalUId": format!("uid-{id}"), "isOrganizer": true, "type": "singleInstance",
            "start": {"dateTime": "2030-01-01T10:00:00.0000000", "timeZone": "UTC"}, "end": {"dateTime": "2030-01-01T11:00:00.0000000", "timeZone": "UTC"}, "originalStartTimeZone": "GMT Standard Time", "originalEndTimeZone": "GMT Standard Time",
            "onlineMeeting": {"joinUrl": format!("https://teams.microsoft.com/l/meetup-join/{id}")}, "categories": ["Blue"], "isReminderOn": true, "reminderMinutesBeforeStart": 15, "showAs": "busy", "sensitivity": "normal"})
    }
    const W: (&str, &str) = ("2029-12-30T00:00:00Z", "2030-03-01T00:00:00Z");
    fn token_ok(n: &AtomicUsize, long: bool) -> (u16, String) {
        let i = n.fetch_add(1, Ordering::SeqCst) + 1;
        let rt = if long { format!("rt{i}-{}", "x".repeat(3000)) } else { format!("rt{i}") };
        (200, json!({"access_token": format!("at{i}"), "refresh_token": rt, "expires_in": 3600}).to_string())
    }
    async fn setup(h: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> (Arc<Core>, tempfile::TempDir, Srv) {
        let srv = Srv::start(h).await;
        let (c, d, _) = test_core_ep(eps(&srv.base));
        creds_set(&c, "app-id", None).unwrap();
        add_account(&c, "m", "microsoft", "me@corp.com").unwrap();
        c.secrets.set("mstoken:m", "rt0").unwrap();
        (c, d, srv)
    }

    #[test]
    fn error_mapping() {
        assert_eq!(classify("invalid_grant", "AADSTS65001: The user or administrator has not consented"), Fail::Consent);
        for code in ["90094", "90095", "900941"] {
            assert_eq!(classify("", &format!("AADSTS{code}: Admin consent required")), Fail::Consent);
        }
        assert_eq!(classify("access_denied", "The admin has not approved this app"), Fail::Consent);
        assert!(matches!(classify("invalid_grant", "AADSTS70008 expired"), Fail::Reconnect(_)));
        for code in ["50076", "50079", "700082"] {
            assert!(matches!(classify("", &format!("AADSTS{code}: x")), Fail::Reconnect(t) if t.contains("expired")));
        }
        assert!(matches!(classify("interaction_required", "AADSTS53003: Blocked by Conditional Access"), Fail::Reconnect(t) if t.contains("conditional access")));
        assert!(matches!(classify("server_error", "boom"), Fail::Other(_)));
    }

    #[tokio::test]
    async fn sign_in_pkce_localhost_no_secret_and_isolated_from_google() {
        let tok = Arc::new(AtomicUsize::new(0));
        let t2 = tok.clone();
        let srv = Srv::start(move |r| {
            if r.starts_with("POST /login/") && r.contains("/oauth2/v2.0/token") {
                let b = req_body(r);
                assert!(b.contains("code_verifier=") && !b.contains("client_secret") && b.contains("grant_type=authorization_code"), "{b}");
                let mut x: Value = serde_json::from_str(&token_ok(&t2, false).1).unwrap();
                x["scope"] = json!("User.Read Calendars.ReadWrite openid profile email");
                return (200, x.to_string());
            }
            if r.starts_with("GET /v1.0/me?") {
                return (200, json!({"mail": "Me@Corp.com"}).to_string());
            }
            (404, "{}".into())
        })
        .await;
        let (c, _d, _) = test_core_ep(eps(&srv.base));
        creds_set(&c, "app-id", Some("contoso.com")).unwrap();
        add_account(&c, "g", "google", "me@corp.com").unwrap(); // same email, other provider
        let open = |url: &str| -> R<()> {
            let u = reqwest::Url::parse(url).unwrap();
            let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
            assert!(u.path().starts_with("/login/contoso.com/oauth2/v2.0/authorize"));
            assert_eq!((q["code_challenge_method"].as_str(), q["prompt"].as_str(), q["scope"].as_str()), ("S256", "select_account", SCOPE));
            assert!(q["redirect_uri"].starts_with("http://localhost:") && !q["redirect_uri"].ends_with("/oauth"));
            let t = format!("{}/?code=c1&state={}", q["redirect_uri"].replace("localhost", "127.0.0.1"), q["state"]);
            tokio::spawn(async move {
                let _ = reqwest::get(t).await;
            });
            Ok(())
        };
        let a = account_add(&c, open).await.unwrap();
        assert_eq!((a.provider.as_str(), a.email.as_str()), ("microsoft", "me@corp.com"));
        assert_ne!(a.id, "g");
        assert_eq!(c.secrets.get(&format!("mstoken:{}", a.id)).as_deref(), Some("rt1"));
        assert_eq!(crate::google::google_accounts(&c).unwrap().len(), 1);
        assert!(c.secrets.get(&format!("gtoken:{}", a.id)).is_none());
        assert!(creds_set(&c, "bad id", None).is_err());
    }

    #[tokio::test]
    async fn paging_delta_removed_410_rotation_and_reduced_occurrences() {
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let phase = Arc::new(Mutex::new(0));
        let p2 = phase.clone();
        let (c, _d, srv) = setup_with(move |r, base| {
            if r.starts_with("POST /login/") {
                return token_ok(&n2, true);
            }
            if r.starts_with("GET /v1.0/me/calendars?") {
                return (200, json!({"value": [{"id": "cal1", "name": "Calendar", "canEdit": true, "isDefaultCalendar": true, "hexColor": "#ff0000"}, {"id": "cal2", "name": "Shared", "canEdit": false}]}).to_string());
            }
            if r.starts_with("GET /v1.0/me/calendars/cal1/calendarView/delta") {
                let ph = *p2.lock().unwrap();
                if ph == 0 {
                    let mut allday = mev("ad", "Holiday");
                    allday["isAllDay"] = json!(true);
                    allday["start"]["dateTime"] = json!("2030-02-02T13:00:00.0000000");
                    allday["end"]["dateTime"] = json!("2030-02-03T13:00:00.0000000");
                    allday["originalStartTimeZone"] = json!("AUS Eastern Standard Time");
                    allday["originalEndTimeZone"] = json!("AUS Eastern Standard Time");
                    return (200, json!({"value": [mev("e1", "One"), allday], "@odata.nextLink": format!("{base}/v1.0/page2")}).to_string());
                }
                return (410, json!({"error": {"code": "syncStateNotFound", "message": "gone"}}).to_string());
            }
            if r.starts_with("GET /v1.0/page2") {
                let master = json!({"id": "m1", "type": "seriesMaster", "subject": "Standup", "isOrganizer": true, "start": {"dateTime": "2030-01-01T09:00:00.0000000", "timeZone": "UTC"}, "end": {"dateTime": "2030-01-01T09:15:00.0000000", "timeZone": "UTC"}});
                let occ = json!({"id": "o1", "type": "occurrence", "seriesMasterId": "m1", "start": {"dateTime": "2030-01-08T09:00:00.0000000", "timeZone": "UTC"}, "end": {"dateTime": "2030-01-08T09:15:00.0000000", "timeZone": "UTC"}});
                let occ2 = json!({"id": "o2", "type": "occurrence", "seriesMasterId": "m2", "start": {"dateTime": "2030-01-09T09:00:00.0000000", "timeZone": "UTC"}, "end": {"dateTime": "2030-01-09T09:15:00.0000000", "timeZone": "UTC"}});
                return (200, json!({"value": [master, occ, occ2], "@odata.deltaLink": format!("{base}/v1.0/delta-2")}).to_string());
            }
            if r.starts_with("GET /v1.0/me/events/m2") {
                return (200, json!({"id": "m2", "type": "seriesMaster", "subject": "Fetched master", "isOrganizer": true, "start": {"dateTime": "2030-01-02T09:00:00.0000000", "timeZone": "UTC"}, "end": {"dateTime": "2030-01-02T09:15:00.0000000", "timeZone": "UTC"}}).to_string());
            }
            if r.starts_with("GET /v1.0/delta-2") {
                return (200, json!({"value": [{"id": "e1", "@removed": {"reason": "deleted"}}, mev("e9", "Nine")], "@odata.deltaLink": format!("{base}/v1.0/delta-3")}).to_string());
            }
            if r.starts_with("GET /v1.0/me/calendars/cal2/calendarView/delta") {
                return (400, json!({"error": {"code": "ErrorInvalidRequest", "message": "delta not supported"}}).to_string());
            }
            if r.starts_with("GET /v1.0/me/calendars/cal2/calendarView?") {
                return (200, json!({"value": [mev("s1", "Shared one")]}).to_string());
            }
            (404, json!({"error": {"message": "nope"}}).to_string())
        })
        .await;
        crate::cal::refresh(&c, Some("m")).await.unwrap();
        let cals = calendars_list(&c).unwrap();
        assert_eq!((cals[0].editable, cals[1].editable, cals[0].color.as_str()), (true, false, "#3b82f6"));
        assert_eq!(cals[1].color, "#3b82f6");
        let l = cal_list(&c, W.0, W.1).unwrap();
        let t = |x: &str| l.iter().find(|e| e.title == x).cloned().unwrap_or_else(|| panic!("{x} in {:?}", l.iter().map(|e| &e.title).collect::<Vec<_>>()));
        assert!(l.iter().any(|e| e.title == "Shared one"));
        assert_eq!((t("Holiday").start.as_str(), t("Holiday").end.as_str(), t("Holiday").all_day), ("2030-02-03", "2030-02-04", true));
        let o = l.iter().find(|e| e.id.as_deref() == Some("o1")).unwrap();
        assert_eq!((o.title.as_str(), o.recurring, o.series_id.as_deref()), ("Standup", true, Some("m1")));
        assert_eq!(l.iter().find(|e| e.id.as_deref() == Some("o2")).unwrap().title, "Fetched master");
        let one = t("One");
        assert_eq!((one.join_kind.as_deref(), one.categories.clone(), one.reminder_mins, one.tz.as_deref(), one.editable), (Some("teams"), vec!["Blue".to_string()], Some(15), Some("Europe/London"), true));
        assert!(srv.log.lock().unwrap().iter().filter(|r| r.contains("/calendarView/delta")).all(|r| r.contains("IdType=\"ImmutableId\"") && r.contains("outlook.timezone=\"UTC\"") && r.contains("odata.maxpagesize=100")));
        assert!(l.iter().find(|e| e.title == "Shared one").map(|e| !e.editable).unwrap());
        assert_eq!(calendars_list(&c).unwrap()[1].error, None);
        // rotation: newest long refresh token stored whole (4000 chars needs several keyring entries)
        let stored = c.secrets.get("mstoken:m").unwrap();
        assert!(stored.starts_with("rt1-") && stored.len() > 3000);
        // delta: @removed deletes, new item arrives
        crate::cal::refresh(&c, Some("m")).await.unwrap();
        let l = cal_list(&c, W.0, W.1).unwrap();
        assert!(!l.iter().any(|e| e.title == "One") && l.iter().any(|e| e.title == "Nine"));
        // 410 -> full resync from scratch
        *phase.lock().unwrap() = 1;
        let before = srv.count("/calendarView/delta");
        crate::cal::refresh(&c, Some("m")).await.unwrap_or(());
        assert!(srv.count("/calendarView/delta") > before);
        // unknown / foreign next links are never followed
        assert!(safe_link(&c, "https://evil.example/steal").is_err());
        assert!(safe_link(&c, &format!("{}/v1.0/ok", c.ep.graph)).is_ok());
    }
    async fn setup_with(h: impl Fn(&str, &str) -> (u16, String) + Send + Sync + 'static) -> (Arc<Core>, tempfile::TempDir, Srv) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        drop(l);
        // Srv binds its own port, so rebuild the handler with the base once it is known
        let cell = Arc::new(Mutex::new(String::new()));
        let c2 = cell.clone();
        let srv = Srv::start(move |r| h(r, &c2.lock().unwrap())).await;
        *cell.lock().unwrap() = srv.base.clone();
        let _ = base;
        let (c, d, _) = test_core_ep(eps(&srv.base));
        creds_set(&c, "app-id", None).unwrap();
        add_account(&c, "m", "microsoft", "me@corp.com").unwrap();
        c.secrets.set("mstoken:m", "rt0").unwrap();
        (c, d, srv)
    }

    #[tokio::test]
    async fn consent_and_reconnect_statuses_per_account() {
        for (rt, want, text) in [("rt-consent", "consent", CONSENT_MSG), ("rt-reauth", "reconnect", "sign-in expired"), ("rt-ca", "reconnect", "conditional access")] {
            let (c, _d, srv) = setup(move |r| {
                if r.starts_with("POST /login/") {
                    let b = req_body(r);
                    let d = if b.contains("refresh_token=rt-consent") { ("invalid_grant", "AADSTS65001: not consented") } else if b.contains("rt-ca") { ("interaction_required", "AADSTS53003: Blocked by CA") } else { ("invalid_grant", "AADSTS50076: MFA") };
                    return (400, json!({"error": d.0, "error_description": d.1}).to_string());
                }
                (404, "{}".into())
            })
            .await;
            c.secrets.set("mstoken:m", rt).unwrap();
            assert!(crate::cal::refresh(&c, Some("m")).await.is_err());
            let a = account(&c, "m").unwrap();
            assert_eq!(a.cal_status, want);
            assert!(a.cal_error.unwrap().contains(text) || a.error.unwrap_or_default().contains(text));
            // a dead account is not hammered by the background loop
            let n = srv.count("POST /login/");
            let _ = crate::cal::refresh(&c, None).await;
            assert_eq!(srv.count("POST /login/"), n);
        }
    }

    #[tokio::test]
    async fn writes_if_match_patch_only_412_and_readonly() {
        let (c, _d, srv) = setup(|r| {
            if r.starts_with("POST /login/") {
                return (200, json!({"access_token": "at", "expires_in": 3600}).to_string());
            }
            if r.starts_with("GET /v1.0/me/calendars?") {
                return (200, json!({"value": [{"id": "cal1", "name": "Calendar", "canEdit": true, "isDefaultCalendar": true}]}).to_string());
            }
            if r.starts_with("GET /v1.0/me/calendars/cal1/calendarView/delta") {
                let mut other = mev("o", "Not mine");
                other["isOrganizer"] = json!(false);
                return (200, json!({"value": [mev("e1", "One"), mev("bad", "Bad"), other], "@odata.deltaLink": "x"}).to_string().replace("\"x\"", "\"http://127.0.0.1:1/never\""));
            }
            if r.starts_with("PATCH /v1.0/me/events/bad") {
                return (412, json!({"error": {"message": "etag"}}).to_string());
            }
            if r.starts_with("PATCH /v1.0/me/events/") {
                return (200, mev("e1", "Renamed").to_string());
            }
            if r.starts_with("POST /v1.0/me/calendars/cal1/events") {
                return (201, json!({"id": "new", "type": "seriesMaster", "subject": "Weekly", "isOrganizer": true, "start": {"dateTime": "2031-04-07T08:00:00.0000000", "timeZone": "UTC"}, "end": {"dateTime": "2031-04-07T08:30:00.0000000", "timeZone": "UTC"}}).to_string());
            }
            (404, "{}".into())
        })
        .await;
        crate::cal::refresh(&c, Some("m")).await.unwrap();
        let l = cal_list(&c, W.0, W.1).unwrap();
        let mut one = l.iter().find(|e| e.title == "One").cloned().unwrap();
        one.title = "Renamed".into();
        crate::cal::save(&c, one, None).await.unwrap();
        let p = srv.log.lock().unwrap().iter().find(|r| r.starts_with("PATCH /v1.0/me/events/e1")).unwrap().clone();
        assert_eq!(serde_json::from_str::<Value>(&req_body(&p)).unwrap(), json!({"subject": "Renamed"}));
        assert!(p.to_lowercase().contains("if-match: w/\"e1\""));
        let mut bad = l.iter().find(|e| e.title == "Bad").cloned().unwrap();
        bad.title = "x".into();
        assert_eq!(crate::cal::save(&c, bad, None).await.unwrap_err().msg, STALE_MSG);
        let mut other = l.iter().find(|e| e.title == "Not mine").cloned().unwrap();
        assert!(!other.editable);
        other.title = "y".into();
        assert!(crate::cal::save(&c, other.clone(), None).await.unwrap_err().msg.contains("Organised"));
        assert!(crate::cal::delete(&c, "m", "cal1", "o", None).await.is_err());
        // DST-safe recurring create: wall time + IANA zone, Graph recurrence pattern
        let e = CalEvent { account_id: "m".into(), calendar_id: "cal1".into(), title: "Weekly".into(), tz: Some("Europe/Dublin".into()), start: "2031-04-07T08:00:00Z".into(), end: "2031-04-07T08:30:00Z".into(), recur: Some("weekly".into()), ..Default::default() };
        crate::cal::save(&c, e, None).await.unwrap();
        let b: Value = serde_json::from_str(&req_body(srv.log.lock().unwrap().iter().find(|r| r.starts_with("POST /v1.0/me/calendars/cal1/events")).unwrap())).unwrap();
        assert_eq!((b["start"]["dateTime"].as_str(), b["start"]["timeZone"].as_str()), (Some("2031-04-07T09:00:00"), Some("Europe/Dublin")));
        assert_eq!((b["recurrence"]["pattern"]["daysOfWeek"][0].as_str(), b["recurrence"]["range"]["type"].as_str()), (Some("monday"), Some("noEnd")));
        // read-only calendar
        c.db(|d| Ok(d.execute("UPDATE calendars SET editable=0", [])?)).unwrap();
        let mut one = cal_list(&c, W.0, W.1).unwrap().into_iter().find(|e| e.title == "Renamed").unwrap();
        one.title = "z".into();
        assert!(crate::cal::save(&c, one, None).await.unwrap_err().msg.contains("read-only"));
    }

    #[test]
    fn all_day_never_shifts_in_any_zone() {
        // midnight local in each zone, as Graph returns it after converting to UTC
        for (zone, utc) in [("Pacific Standard Time", "2030-06-15T07:00:00"), ("GMT Standard Time", "2030-06-14T23:00:00"), ("AUS Eastern Standard Time", "2030-06-14T14:00:00"), ("Line Islands Standard Time", "2030-06-14T10:00:00"), ("Samoa Standard Time", "2030-06-14T11:00:00")] {
            let end = utc.replace("-14T", "-15T").replace("-15T07", "-16T07");
            let _ = end;
            let v = json!({"id": "x", "subject": "d", "isAllDay": true, "start": {"dateTime": format!("{utc}.0000000"), "timeZone": "UTC"}, "end": {"dateTime": format!("{utc}.0000000"), "timeZone": "UTC"}, "originalStartTimeZone": zone, "originalEndTimeZone": zone});
            let (ad, s, _) = times(&v).unwrap();
            assert!(ad && s == "2030-06-15", "{zone}: {s}");
        }
    }
}
