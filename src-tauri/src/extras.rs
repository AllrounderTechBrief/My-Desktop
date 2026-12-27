use crate::core::*;
use crate::google::{parse, send};
use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// ---------- open_target ----------
#[derive(Debug, PartialEq)]
pub enum Target {
    Url(String),
    Path(PathBuf),
}
pub fn classify(t: &str) -> R<Target> {
    let t = t.trim();
    let l = t.to_lowercase();
    if l.starts_with("http://") || l.starts_with("https://") {
        return reqwest::Url::parse(t).map(|u| Target::Url(u.to_string())).map_err(|_| AppErr::from("That link is not valid"));
    }
    let scheme = t.split(':').next().unwrap_or("");
    if t.contains(':') && scheme.len() > 1 && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return fail("Only web links (http/https) and existing files or folders can be opened");
    }
    let p = PathBuf::from(t);
    if t.is_empty() || !p.exists() {
        return fail("That file or folder does not exist");
    }
    Ok(Target::Path(p))
}
#[derive(Serialize)]
pub struct Recent {
    pub name: String,
    pub path: String,
    pub modified: String,
}
pub fn recent_files() -> Vec<Recent> {
    let Some(dir) = dirs::data_dir().map(|d| d.join("Microsoft").join("Windows").join("Recent")) else { return vec![] };
    let mut v: Vec<(std::time::SystemTime, Recent)> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok())
                .filter(|e| e.path().extension().map(|x| x.eq_ignore_ascii_case("lnk")).unwrap_or(false))
                .filter_map(|e| {
                    let m = e.metadata().ok()?.modified().ok()?;
                    let p = e.path();
                    Some((m, Recent { name: p.file_stem()?.to_string_lossy().into(), path: p.to_string_lossy().into(), modified: DateTime::<Utc>::from(m).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string() }))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|b| std::cmp::Reverse(b.0));
    v.into_iter().take(30).map(|x| x.1).collect()
}
#[cfg(windows)]
pub fn search_computer() -> R<()> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe").arg("search-ms:").creation_flags(0x0800_0000).spawn()?;
    Ok(())
}
#[cfg(not(windows))]
pub fn search_computer() -> R<()> {
    fail("Windows only")
}

// ---------- weather ----------
/// MET Norway (CC BY 4.0, commercial use allowed with credit). Coordinates are cut to 2 decimals: about 1 km, enough for weather and kinder to privacy.
pub async fn weather(c: &Core, lat: f64, lon: f64) -> R<Value> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return fail("Bad location");
    }
    static CACHE: std::sync::Mutex<Option<(String, Instant, Value)>> = std::sync::Mutex::new(None);
    let key = format!("{lat:.2},{lon:.2}");
    if let Some((k, t, v)) = CACHE.lock().unwrap().as_ref() {
        if *k == key && t.elapsed() < Duration::from_secs(30 * 60) {
            return Ok(v.clone());
        }
    }
    let q = [("lat", format!("{lat:.2}")), ("lon", format!("{lon:.2}"))];
    let v = parse(send(c, || c.http.get("https://api.met.no/weatherapi/locationforecast/2.0/compact").header("user-agent", "MyDesktopHub/1.3 feedback@thestreamic.in").query(&q)).await?).await?;
    let w = weather_from(&v)?;
    *CACHE.lock().unwrap() = Some((key, Instant::now(), w.clone()));
    Ok(w)
}
/// MET symbol name to the weather codes the app already draws.
fn symbol_code(s: &str) -> i64 {
    let s = s.split('_').next().unwrap_or("");
    match s {
        "clearsky" => 0,
        "fair" => 1,
        "partlycloudy" => 2,
        "cloudy" => 3,
        "fog" => 45,
        x if x.contains("thunder") => 95,
        x if x.contains("snow") => 71,
        x if x.contains("sleet") => 67,
        x if x.contains("showers") => 80,
        x if x.contains("rain") => 61,
        _ => 3,
    }
}
/// Now, plus the highest and lowest of the next 24 hours.
pub fn weather_from(v: &Value) -> R<Value> {
    let ts = v["properties"]["timeseries"].as_array().filter(|a| !a.is_empty()).ok_or_else(|| AppErr::from("Weather service returned no data".to_string()))?;
    let temp = |x: &Value| x["data"]["instant"]["details"]["air_temperature"].as_f64();
    let Some(t) = temp(&ts[0]) else { return fail("Weather service returned no data") };
    let next = ["next_1_hours", "next_6_hours", "next_12_hours"].iter().find_map(|k| ts[0]["data"][*k]["summary"]["symbol_code"].as_str()).unwrap_or("cloudy");
    let start = ts[0]["time"].as_str().and_then(parse_ts);
    let day: Vec<f64> = ts.iter().filter(|x| match (start, x["time"].as_str().and_then(parse_ts)) { (Some(a), Some(b)) => (b - a).num_hours() < 24, _ => false }).filter_map(temp).collect();
    Ok(json!({"temp": t, "code": symbol_code(next), "isDay": !next.ends_with("_night"), "high": day.iter().cloned().fold(t, f64::max), "low": day.iter().cloned().fold(t, f64::min)}))
}
/// One quick look at a website the user listed. Any answer counts as reachable; the page decides how to show the code.
pub async fn site_check(c: &Core, url: &str) -> R<Value> {
    if !matches!(classify(url)?, Target::Url(_)) {
        return fail("Enter a web address starting with http:// or https://");
    }
    let t = Instant::now();
    for attempt in 0..2 {
        match c.http.get(url).header("cache-control", "no-cache").timeout(Duration::from_secs(15)).send().await {
            Ok(r) => {
                let csp = r.headers().get_all("content-security-policy").iter().any(|h| h.to_str().is_ok_and(|h| h.contains("frame-ancestors")));
                return Ok(json!({"status": r.status().as_u16(), "ms": t.elapsed().as_millis() as u64, "noframe": csp || r.headers().contains_key("x-frame-options")}));
            }
            Err(e) if attempt == 1 => return Ok(json!({"status": 0, "ms": 0, "error": if e.is_timeout() { "No answer in time" } else { "Cannot reach it" }})),
            Err(_) => {}
        }
    }
    fail("No answer")
}
/// City names come from a list inside the app (GeoNames, CC BY 4.0), so typing a city sends nothing anywhere.
pub fn city_search(q: &str) -> Vec<Value> {
    let q = q.trim().to_lowercase();
    if q.chars().count() < 2 {
        return vec![];
    }
    let rows = || include_str!("cities.tsv").lines().filter_map(|l| {
        let mut p = l.split('\t');
        Some((p.next()?, p.next()?, p.next()?.parse::<f64>().ok()?, p.next()?.parse::<f64>().ok()?))
    });
    let mut out: Vec<_> = rows().filter(|r| r.0.to_lowercase().starts_with(&q)).take(8).collect();
    if out.len() < 8 {
        out.extend(rows().filter(|r| { let n = r.0.to_lowercase(); !n.starts_with(&q) && n.contains(&q) }).take(8 - out.len()));
    }
    out.into_iter().map(|(n, c, la, lo)| json!({"name": n, "country": c, "lat": la, "lon": lo})).collect()
}

// ---------- clipboard (in-memory only) ----------
pub fn clip_push(c: &Core, text: String) {
    let mut q = c.clip.lock().unwrap();
    if text.trim().is_empty() || text.len() > 100_000 || q.front().map(|x| x.text == text).unwrap_or(false) {
        return;
    }
    q.push_front(Clip { id: uuid::Uuid::new_v4().to_string(), text, at: now_iso() });
    q.truncate(50);
}
pub fn clip_loop(c: std::sync::Arc<Core>) {
    std::thread::spawn(move || {
        let mut cb: Option<arboard::Clipboard> = None;
        let mut last = String::new();
        loop {
            std::thread::sleep(Duration::from_millis(1500));
            if c.setting("clipboardOn").and_then(|v| v.as_bool()) != Some(true) {
                cb = None;
                last.clear();
                c.clip.lock().unwrap().clear();
                continue;
            }
            if cb.is_none() {
                cb = arboard::Clipboard::new().ok();
            }
            if let Some(Ok(t)) = cb.as_mut().map(|x| x.get_text()) {
                if t != last {
                    last = t.clone();
                    clip_push(&c, t);
                }
            }
        }
    });
}

// ---------- reminders ----------
/// When a task should alert: due (date-only tasks at 09:00 local) or its snooze time if later.
pub fn fire_at(d: &Value) -> Option<DateTime<Utc>> {
    let due = d["due"].as_str().and_then(|s| {
        if d["hasTime"].as_bool().unwrap_or(false) {
            parse_ts(s)
        } else {
            let day = NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()?;
            Local.from_local_datetime(&day.and_hms_opt(9, 0, 0)?).earliest().map(|l| l.with_timezone(&Utc))
        }
    });
    let snooze = d["snoozeUntil"].as_str().and_then(parse_ts);
    match (due, snooze) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}
/// Next time a saved date comes round (bills, renewals, birthdays). One-off dates in the past give None.
pub fn next_date(d: &Value, today: NaiveDate) -> Option<NaiveDate> {
    use chrono::Datelike;
    let base = NaiveDate::parse_from_str(d["date"].as_str()?.get(..10)?, "%Y-%m-%d").ok()?;
    let rep = d["repeat"].as_str().unwrap_or(if d["yearly"].as_bool().unwrap_or(false) { "yearly" } else { "none" });
    let on = |y: i32, m: u32| (1..=base.day()).rev().find_map(|x| NaiveDate::from_ymd_opt(y, m, x));
    if base >= today {
        return Some(base);
    }
    match rep {
        "yearly" => on(today.year(), base.month()).filter(|x| *x >= today).or_else(|| on(today.year() + 1, base.month())),
        "monthly" => on(today.year(), today.month()).filter(|x| *x >= today).or_else(|| if today.month() == 12 { on(today.year() + 1, 1) } else { on(today.year(), today.month() + 1) }),
        _ => None,
    }
}
/// From 9 in the morning: one notice 2 days before and one on the day, for bills, renewals and birthdays added in Organiser.
pub fn dates_tick(c: &Core, now: DateTime<Local>) -> R<Vec<String>> {
    use chrono::Timelike;
    if now.hour() < 9 {
        return Ok(vec![]);
    }
    let today = now.date_naive();
    let mut out = vec![];
    for it in crate::items::list(c, "date")? {
        let Some(cat) = it.data["category"].as_str().filter(|x| ["bill", "renewal", "birthday"].contains(x)) else { continue };
        let Some(d) = next_date(&it.data, today) else { continue };
        let n = (d - today).num_days();
        if n != 0 && n != 2 {
            continue;
        }
        let (id, key) = (format!("date:{}", it.id), format!("{d}|{n}"));
        let new = c.db(|q| {
            let old: Option<String> = q.query_row("SELECT key FROM reminded WHERE task_id=?", [&id], |r| r.get(0)).ok();
            if old.as_deref() == Some(&key) {
                return Ok(false);
            }
            q.execute("INSERT INTO reminded(task_id,key) VALUES(?,?) ON CONFLICT(task_id) DO UPDATE SET key=excluded.key", params![id, key])?;
            Ok(true)
        })?;
        if new {
            let when = if n == 0 { "today" } else { "in 2 days" };
            let t = it.data["title"].as_str().unwrap_or("Date");
            let msg = match cat {
                "birthday" => format!("{t} is {when}"),
                "renewal" => format!("{t} renews {when}"),
                _ => format!("{t} is due {when}"),
            };
            c.toast("My Organiser", &msg);
            out.push(msg);
        }
    }
    Ok(out)
}
pub fn reminders_tick(c: &Core, now: DateTime<Utc>) -> R<Vec<String>> {
    let tasks = c.db(crate::items::list_all_tasks)?;
    let reminded: std::collections::HashMap<String, String> = c.db(|d| {
        let mut s = d.prepare("SELECT task_id,key FROM reminded")?;
        let v = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        Ok(v)
    })?;
    let mut due: Vec<(String, String, String)> = vec![];
    for t in tasks.iter().filter(|t| t.deleted_at.is_none() && !t.data["done"].as_bool().unwrap_or(false)) {
        let Some(f) = fire_at(&t.data) else { continue };
        let key = f.to_rfc3339();
        if f <= now && reminded.get(&t.id) != Some(&key) {
            due.push((t.id.clone(), t.data["title"].as_str().unwrap_or("Task").to_string(), key));
        }
    }
    if due.is_empty() {
        return Ok(vec![]);
    }
    c.db(|d| {
        for (id, _, key) in &due {
            d.execute("INSERT INTO reminded(task_id,key) VALUES(?,?) ON CONFLICT(task_id) DO UPDATE SET key=excluded.key", params![id, key])?;
        }
        Ok(())
    })?;
    if due.len() > 3 {
        let names: Vec<&str> = due.iter().take(3).map(|d| d.1.as_str()).collect();
        c.toast(&format!("{} tasks need attention", due.len()), &format!("{} and more", names.join(", ")));
    } else {
        for (id, title, _) in &due {
            c.toast("Task due", title);
            if !c.focused.load(Ordering::Relaxed) && due.len() == 1 {
                *c.last_toast.lock().unwrap() = Some((id.clone(), Instant::now()));
            }
        }
    }
    Ok(due.into_iter().map(|d| d.0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::save;
    use crate::testutil::*;

    #[test]
    fn open_target_rules() {
        assert!(matches!(classify("https://example.com/a?b=1"), Ok(Target::Url(_))));
        assert!(classify("ftp://x").is_err());
        assert!(classify("javascript:alert(1)").is_err());
        assert!(classify("file:///etc/passwd").is_err());
        assert!(classify("ms-settings:network").is_err());
        assert!(classify("/definitely/not/here").is_err());
        assert!(classify("").is_err());
        assert!(matches!(classify(&std::env::temp_dir().to_string_lossy()), Ok(Target::Path(_))));
    }
    #[tokio::test]
    async fn site_check_reports_code_and_unreachable() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (c, _d) = test_core();
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            for code in ["200 OK", "404 Not Found"] {
                let (mut s, _) = l.accept().await.unwrap();
                let mut b = [0u8; 2048];
                let _ = s.read(&mut b).await;
                let _ = s.write_all(format!("HTTP/1.1 {code}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").as_bytes()).await;
            }
        });
        assert_eq!(site_check(&c, &url).await.unwrap()["status"], 200);
        assert_eq!(site_check(&c, &url).await.unwrap()["status"], 404);
        h.await.unwrap();
        let r = site_check(&c, &url).await.unwrap();
        assert_eq!(r["status"], 0);
        assert!(r["error"].is_string());
        assert!(site_check(&c, "file:///etc/passwd").await.is_err());
    }
    #[test]
    fn weather_and_cities() {
        let row = |t: &str, d: f64| json!({"time": t, "data": {"instant": {"details": {"air_temperature": d}}, "next_1_hours": {"summary": {"symbol_code": "lightrainshowers_night"}}}});
        let w = weather_from(&json!({"properties":{"timeseries":[row("2026-12-27T18:00:00Z", 6.0), row("2026-12-28T03:00:00Z", 2.0), row("2026-12-28T14:00:00Z", 9.0), row("2026-12-29T14:00:00Z", 30.0)]}})).unwrap();
        assert_eq!((w["temp"].as_f64(), w["isDay"].as_bool(), w["low"].as_f64(), w["high"].as_f64(), w["code"].as_i64()), (Some(6.0), Some(false), Some(2.0), Some(9.0), Some(80)));
        assert!(weather_from(&json!({})).is_err());
        assert_eq!((city_search("ahmed")[0]["name"].as_str(), city_search("Dublin")[0]["country"].as_str()), (Some("Ahmedabad"), Some("IE")));
        assert!(city_search("x").is_empty());
    }
    #[tokio::test]
    #[ignore]
    async fn live_weather() {
        let (c, _d) = test_core();
        let w = weather(&c, 23.026, 72.587).await.unwrap();
        println!("{w}");
        assert!(w["temp"].as_f64().unwrap() > -20.0);
    }
    #[test]
    fn bills_and_dates_repeat_and_remind_once() {
        let day = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let n = |v: Value, t: &str| next_date(&v, day(t)).map(|d| d.to_string());
        assert_eq!(n(json!({"date":"2026-01-31","repeat":"monthly"}), "2026-02-10").as_deref(), Some("2026-02-28"));
        assert_eq!(n(json!({"date":"2024-02-29","yearly":true}), "2026-01-01").as_deref(), Some("2026-02-28"));
        assert_eq!(n(json!({"date":"2026-01-01"}), "2026-01-02"), None);
        let (c, _d) = test_core();
        let now = Local.with_ymd_and_hms(2026, 3, 8, 10, 0, 0).unwrap();
        save(&c, "date", None, json!({"title":"Rent","date":"2026-01-10","repeat":"monthly","category":"bill"})).unwrap();
        save(&c, "date", None, json!({"title":"Old style","date":"2026-03-08","yearly":true})).unwrap();
        assert_eq!(dates_tick(&c, now).unwrap(), vec!["Rent is due in 2 days"]);
        assert!(dates_tick(&c, now).unwrap().is_empty());
        assert_eq!(dates_tick(&c, now + chrono::Duration::days(2)).unwrap(), vec!["Rent is due today"]);
    }
    #[test]
    fn clipboard_is_capped_and_deduped() {
        let (c, _d) = test_core();
        for i in 0..60 {
            clip_push(&c, format!("t{i}"));
            clip_push(&c, format!("t{i}"));
        }
        clip_push(&c, "   ".into());
        let q = c.clip.lock().unwrap();
        assert_eq!(q.len(), 50);
        assert_eq!(q[0].text, "t59");
    }
    #[test]
    fn fire_time_rules() {
        let a = fire_at(&json!({"due":"2024-05-01T10:00:00.000Z","hasTime":true})).unwrap();
        assert_eq!(a.to_rfc3339(), "2024-05-01T10:00:00+00:00");
        let s = fire_at(&json!({"due":"2024-05-01T10:00:00.000Z","hasTime":true,"snoozeUntil":"2024-05-01T10:30:00.000Z"})).unwrap();
        assert_eq!(s.to_rfc3339(), "2024-05-01T10:30:00+00:00");
        assert!(fire_at(&json!({"title":"x"})).is_none());
        assert!(fire_at(&json!({"due":"2024-05-01","hasTime":false})).is_some());
    }
    #[test]
    fn reminders_fire_once_persist_and_group() {
        let (c, d, spy) = test_core_spy();
        let past = (Utc::now() - chrono::Duration::hours(2)).to_rfc3339();
        let t = save(&c, "task", None, json!({"title":"Call mum","due":past,"hasTime":true,"priority":"M","done":false})).unwrap();
        save(&c, "task", None, json!({"title":"Later","due":(Utc::now()+chrono::Duration::hours(2)).to_rfc3339(),"hasTime":true,"priority":"M","done":false})).unwrap();
        save(&c, "task", None, json!({"title":"Done","due":past,"hasTime":true,"priority":"M","done":true})).unwrap();
        assert_eq!(reminders_tick(&c, Utc::now()).unwrap(), vec![t.id.clone()]);
        assert_eq!(reminders_tick(&c, Utc::now()).unwrap().len(), 0);
        assert_eq!(spy.toasts().len(), 1);
        // "restart": same db, fresh Core -> still no repeat
        let path = c.dir.clone();
        drop(c);
        let (c2, _spy2) = reopen(&path);
        assert!(reminders_tick(&c2, Utc::now()).unwrap().is_empty());
        // snooze creates a new fire time -> one more toast
        let mut data = crate::items::list(&c2, "task").unwrap().into_iter().find(|i| i.id == t.id).unwrap().data;
        data["snoozeUntil"] = json!((Utc::now() + chrono::Duration::minutes(10)).to_rfc3339());
        save(&c2, "task", Some(t.id.clone()), data).unwrap();
        assert!(reminders_tick(&c2, Utc::now()).unwrap().is_empty());
        assert_eq!(reminders_tick(&c2, Utc::now() + chrono::Duration::minutes(11)).unwrap().len(), 1);
        drop(d);
        // many overdue at once -> one grouped toast
        let (c3, _d3, spy3) = test_core_spy();
        for i in 0..5 {
            save(&c3, "task", None, json!({"title":format!("t{i}"),"due":past,"hasTime":true,"priority":"L","done":false})).unwrap();
        }
        assert_eq!(reminders_tick(&c3, Utc::now()).unwrap().len(), 5);
        assert_eq!(spy3.toasts().len(), 1);
        assert!(spy3.toasts()[0].0.contains('5'));
    }
}
