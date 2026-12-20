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
pub async fn weather(c: &Core, lat: f64, lon: f64) -> R<Value> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return fail("Invalid coordinates");
    }
    let q = [("latitude", lat.to_string()), ("longitude", lon.to_string()), ("current", "temperature_2m,weather_code,is_day".into()), ("daily", "temperature_2m_max,temperature_2m_min".into()), ("timezone", "auto".into()), ("forecast_days", "1".into())];
    let v = parse(send(c, || c.http.get("https://api.open-meteo.com/v1/forecast").query(&q)).await?).await?;
    weather_from(&v)
}
pub fn weather_from(v: &Value) -> R<Value> {
    let cur = &v["current"];
    let (Some(t), Some(code)) = (cur["temperature_2m"].as_f64(), cur["weather_code"].as_i64()) else { return fail("Weather service returned no data") };
    Ok(json!({"temp": t, "code": code, "isDay": cur["is_day"].as_i64().unwrap_or(1) == 1, "high": v["daily"]["temperature_2m_max"][0].as_f64().unwrap_or(t), "low": v["daily"]["temperature_2m_min"][0].as_f64().unwrap_or(t)}))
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
pub async fn city_search(c: &Core, q: &str) -> R<Vec<Value>> {
    if q.trim().len() < 2 {
        return Ok(vec![]);
    }
    let qs = [("name", q.trim().to_string()), ("count", "8".into()), ("language", "en".into()), ("format", "json".into())];
    let v = parse(send(c, || c.http.get("https://geocoding-api.open-meteo.com/v1/search").query(&qs)).await?).await?;
    Ok(cities_from(&v))
}
pub fn cities_from(v: &Value) -> Vec<Value> {
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let admin = r["admin1"].as_str().filter(|a| *a != r["name"].as_str().unwrap_or(""));
            let name = match admin {
                Some(a) => format!("{}, {a}", r["name"].as_str()?),
                None => r["name"].as_str()?.to_string(),
            };
            Some(json!({"name": name, "country": r["country"].as_str().unwrap_or(""), "lat": r["latitude"].as_f64()?, "lon": r["longitude"].as_f64()?}))
        })
        .collect()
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
        let w = weather_from(&json!({"current":{"temperature_2m":12.5,"weather_code":3,"is_day":0},"daily":{"temperature_2m_max":[15.0],"temperature_2m_min":[8.0]}})).unwrap();
        assert_eq!((w["temp"].as_f64(), w["isDay"].as_bool(), w["low"].as_f64()), (Some(12.5), Some(false), Some(8.0)));
        assert!(weather_from(&json!({})).is_err());
        let c = cities_from(&json!({"results":[{"name":"Dublin","admin1":"Leinster","country":"Ireland","latitude":53.3,"longitude":-6.2}]}));
        assert_eq!(c[0]["name"], "Dublin, Leinster");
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
