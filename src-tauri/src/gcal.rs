//! Google Calendar: calendarList, incremental sync (syncToken) and writes.
use crate::cal::*;
use crate::core::*;
use crate::google::{account, gcall, gcall_h};
use chrono::Utc;
use reqwest::Method;
use serde_json::{json, Value};
use std::sync::Arc;

const MAX_PAGES: usize = 60;

async fn list_calendars(c: &Core, acct: &str) -> R<Vec<CalMeta>> {
    let mut out = vec![];
    let mut page: Option<String> = None;
    for _ in 0..10 {
        let mut q = vec![("maxResults", "250".to_string()), ("showHidden", "true".into())];
        if let Some(p) = &page {
            q.push(("pageToken", p.clone()));
        }
        let v = gcall(c, acct, Method::GET, &format!("{}/users/me/calendarList", c.ep.cal), &q, None).await?;
        for i in v["items"].as_array().into_iter().flatten() {
            let Some(id) = i["id"].as_str() else { continue };
            let role = i["accessRole"].as_str().unwrap_or("reader");
            let primary = i["primary"].as_bool().unwrap_or(false);
            out.push(CalMeta {
                id: id.into(),
                name: i["summaryOverride"].as_str().or(i["summary"].as_str()).unwrap_or(id).into(),
                pcolor: i["backgroundColor"].as_str().map(String::from),
                editable: role == "owner" || role == "writer",
                visible: i["selected"].as_bool().unwrap_or(false) || primary,
                primary,
            });
        }
        match v["nextPageToken"].as_str() {
            Some(t) => page = Some(t.into()),
            None => break,
        }
    }
    Ok(out)
}

pub fn parse(acct: &str, cal: &str, cal_editable: bool, v: &Value) -> Option<Row> {
    let (s, e) = (&v["start"], &v["end"]);
    let all_day = s["date"].is_string();
    let g = |x: &Value| x["date"].as_str().or(x["dateTime"].as_str()).map(String::from);
    let (start, end) = (g(s)?, g(e).or_else(|| g(s))?);
    let ov = v["reminders"]["overrides"].as_array().and_then(|a| a.iter().find(|o| o["method"] == "popup")).and_then(|o| o["minutes"].as_i64());
    let tx = |k: &str| v[k].as_str().map(String::from);
    let hang = v["conferenceData"]["entryPoints"].as_array().and_then(|a| a.iter().find(|p| p["entryPointType"] == "video")).and_then(|p| p["uri"].as_str()).or(v["hangoutLink"].as_str()).map(String::from);
    let found = find_join(&[v["location"].as_str().unwrap_or(""), v["description"].as_str().unwrap_or("")]);
    let (join_url, join_kind) = match hang.as_deref().and_then(|u| join_kind(u).map(|k| (u.to_string(), k))).or(found) {
        Some((u, k)) => (Some(u), Some(k.to_string())),
        None => (hang.clone(), hang.map(|_| "other".to_string())),
    };
    let mine = v["organizer"].is_null() || v["organizer"]["self"] == true;
    let special = v["eventType"].as_str().map(|t| t != "default").unwrap_or(false) || v["locked"] == true;
    let reason = if !cal_editable {
        Some("This calendar is read-only")
    } else if special {
        Some("This kind of event cannot be edited")
    } else if !mine && v["guestsCanModify"] != true {
        Some("Organised by someone else")
    } else {
        None
    };
    let declined = v["attendees"].as_array().map(|a| a.iter().any(|x| x["self"] == true && x["responseStatus"] == "declined")).unwrap_or(false);
    let status = if declined {
        "declined"
    } else if v["status"] == "tentative" {
        "tentative"
    } else if v["transparency"] == "transparent" {
        "free"
    } else {
        "confirmed"
    };
    let hidden = v["extendedProperties"]["private"]["workdeskTask"].is_string();
    let ev = CalEvent {
        id: tx("id"),
        account_id: acct.into(),
        calendar_id: cal.into(),
        provider: "google".into(),
        title: v["summary"].as_str().unwrap_or("(no title)").into(),
        all_day,
        start: if all_day { start } else { norm_ts(&start) },
        end: if all_day { end } else { norm_ts(&end) },
        tz: s["timeZone"].as_str().map(String::from),
        location: tx("location"),
        notes: tx("description"),
        link: tx("htmlLink"),
        join_url,
        join_kind,
        reminder_mins: ov,
        categories: vec![],
        editable: reason.is_none(),
        read_only_reason: reason.map(String::from),
        recurring: v["recurringEventId"].is_string() || v["recurrence"].is_array(),
        series_id: tx("recurringEventId"),
        status: Some(status.into()),
        organizer: v["organizer"]["displayName"].as_str().or(v["organizer"]["email"].as_str()).map(String::from),
        etag: tx("etag"),
        ..Default::default()
    };
    Some(Row { ev, hidden, uid: tx("iCalUID"), mine })
}

struct Feed {
    up: Vec<Row>,
    gone: Vec<String>,
    token: Option<String>,
}
async fn fetch(c: &Core, acct: &str, cal: &CalRow, q0: Vec<(&str, String)>) -> R<Feed> {
    let url = format!("{}/calendars/{}/events", c.ep.cal, enc(&cal.id));
    let mut f = Feed { up: vec![], gone: vec![], token: None };
    let mut page: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let mut q = q0.clone();
        if let Some(p) = &page {
            q.push(("pageToken", p.clone()));
        }
        let v = gcall(c, acct, Method::GET, &url, &q, None).await?;
        for i in v["items"].as_array().into_iter().flatten() {
            if i["status"] == "cancelled" {
                f.gone.extend(i["id"].as_str().map(String::from));
            } else if let Some(r) = parse(acct, &cal.id, cal.editable, i) {
                f.up.push(r);
            }
        }
        match v["nextPageToken"].as_str() {
            Some(t) => page = Some(t.into()),
            None => {
                f.token = v["nextSyncToken"].as_str().map(String::from);
                return Ok(f);
            }
        }
    }
    fail("Calendar is too large to sync")
}
async fn sync_cal(c: &Core, acct: &str, cal: &CalRow) -> R<()> {
    if let (Some(tok), false) = (&cal.sync, full_due(cal)) {
        let q = vec![("syncToken", tok.clone()), ("singleEvents", "true".into()), ("maxResults", "500".into())];
        match fetch(c, acct, cal, q).await {
            Ok(f) => {
                apply_events(c, acct, &cal.id, &f.up, &f.gone)?;
                cal_done(c, acct, &cal.id, f.token.as_deref().or(Some(tok)), false, None);
                return Ok(());
            }
            Err(e) if e.status == 410 => {} // token expired: full resync below
            Err(e) => return Err(e),
        }
    }
    let now = Utc::now();
    let fmt = |d: chrono::DateTime<Utc>| d.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let q = vec![("singleEvents", "true".to_string()), ("maxResults", "500".into()), ("timeMin", fmt(now - chrono::Duration::days(30))), ("timeMax", fmt(now + chrono::Duration::days(180)))];
    let f = fetch(c, acct, cal, q).await?;
    replace_events(c, acct, &cal.id, &f.up)?;
    cal_done(c, acct, &cal.id, f.token.as_deref(), true, None);
    Ok(())
}
pub async fn sync(c: &Arc<Core>, acct: &str) -> R<()> {
    let metas = match list_calendars(c, acct).await {
        Ok(m) => m,
        // calendar.calendarlist.readonly was not granted (account added before v1.3): primary only
        Err(e) if e.status == 403 => vec![CalMeta { id: "primary".into(), name: account(c, acct)?.email, pcolor: None, editable: true, visible: true, primary: true }],
        Err(e) => return Err(e),
    };
    upsert_calendars(c, acct, &metas)?;
    let mut first = None;
    for cal in calendars_of(c, acct)? {
        if let Err(e) = sync_cal(c, acct, &cal).await {
            if e.msg == RECONNECT || e.offline() {
                return Err(e);
            }
            cal_done(c, acct, &cal.id, cal.sync.as_deref(), false, Some(&e.msg));
            first.get_or_insert(e);
        }
    }
    first.map_or(Ok(()), Err)
}

// ---------- writes ----------
fn when(t: &Times, s: &str, update: bool) -> Value {
    if t.all_day {
        let mut v = json!({"date": s.get(..10).unwrap_or(s)});
        if update {
            v["dateTime"] = Value::Null;
            v["timeZone"] = Value::Null;
        }
        v
    } else {
        let mut v = json!({"dateTime": s, "timeZone": t.tz.name()});
        if update {
            v["date"] = Value::Null;
        }
        v
    }
}
fn rrule(e: &CalEvent, t: &Times) -> R<Option<Value>> {
    let Some(r) = e.recur.as_deref() else { return Ok(None) };
    let f = match r {
        "daily" => "FREQ=DAILY",
        "weekdays" => "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
        "weekly" => "FREQ=WEEKLY",
        "monthly" => "FREQ=MONTHLY",
        "yearly" => "FREQ=YEARLY",
        _ => return fail("Unknown repeat option"),
    };
    let mut s = format!("RRULE:{f}");
    if let Some(u) = e.recur_until.as_deref().filter(|u| !u.is_empty()) {
        let Some(d) = date_of(u) else { return fail("Pick a valid repeat-until date") };
        if t.all_day {
            s += &format!(";UNTIL={}", d.format("%Y%m%d"));
        } else {
            let end = wall_to_utc(d.and_hms_opt(23, 59, 59).unwrap_or_default(), t.tz);
            s += &format!(";UNTIL={}", end.format("%Y%m%dT%H%M%SZ"));
        }
    }
    Ok(Some(json!([s])))
}
fn reminder(m: Option<i64>) -> Value {
    match m {
        Some(m) => json!({"useDefault": false, "overrides": [{"method": "popup", "minutes": m}]}),
        None => json!({"useDefault": true}),
    }
}
pub async fn save(c: &Arc<Core>, e: CalEvent, scope: &str) -> R<CalEvent> {
    let ed = prepare(c, &e, scope, "google")?;
    let t = out_times(c, &e)?;
    let base = format!("{}/calendars/{}/events", c.ep.cal, enc(&e.calendar_id));
    let (v, recurring_write) = match &ed.old {
        None => {
            let mut b = json!({"summary": e.title, "start": when(&t, &t.start, false), "end": when(&t, &t.end, false), "location": e.location.clone().unwrap_or_default(), "description": e.notes.clone().unwrap_or_default()});
            if e.reminder_mins.is_some() {
                b["reminders"] = reminder(e.reminder_mins);
            }
            let rr = rrule(&e, &t)?;
            let rec = rr.is_some();
            if let Some(r) = rr {
                b["recurrence"] = r;
            }
            (gcall(c, &e.account_id, Method::POST, &base, &[], Some(&b)).await?, rec)
        }
        Some(old) => {
            let mut b = json!({});
            if ed.title {
                b["summary"] = json!(e.title);
            }
            if ed.location {
                b["location"] = json!(e.location.clone().unwrap_or_default());
            }
            if ed.notes {
                b["description"] = json!(e.notes.clone().unwrap_or_default());
            }
            if ed.reminder {
                b["reminders"] = reminder(e.reminder_mins);
            }
            if ed.time {
                b["start"] = when(&t, &t.start, true);
                b["end"] = when(&t, &t.end, true);
            }
            if b.as_object().map(|o| o.is_empty()).unwrap_or(true) {
                return Ok(old.ev.clone());
            }
            let id = ed.series.clone().or(old.ev.id.clone()).unwrap_or_default();
            let etag = if ed.series.is_none() { e.etag.clone().or(old.ev.etag.clone()) } else { None };
            let h: Vec<(&str, String)> = etag.into_iter().map(|t| ("If-Match", t)).collect();
            let v = match gcall_h(c, &e.account_id, Method::PATCH, &format!("{base}/{}", enc(&id)), &[], Some(&b), &h).await {
                Err(x) if x.status == 412 => return Err(stale(c, &e.account_id).await),
                r => r?,
            };
            (v, ed.series.is_some())
        }
    };
    let Some(row) = parse(&e.account_id, &e.calendar_id, ed.cal.editable, &v) else { return fail("Google returned an unreadable event") };
    if recurring_write {
        // instances arrive through the next incremental sync; the master is not a displayable occurrence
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
    match gcall_h(c, acct, Method::DELETE, &format!("{}/calendars/{}/events/{}", c.ep.cal, enc(cal), enc(&id)), &[], None, &h).await {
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
    use std::sync::Arc;

    fn eps(b: &str) -> Endpoints {
        Endpoints { token: format!("{b}/token"), cal: format!("{b}/cal"), ..Default::default() }
    }
    fn ev(id: &str, t: &str) -> Value {
        json!({"id": id, "etag": format!("\"e-{id}\""), "iCalUID": format!("{id}@google.com"), "summary": t, "start": {"dateTime": "2030-01-01T10:00:00+01:00", "timeZone": "Europe/Dublin"}, "end": {"dateTime": "2030-01-01T11:00:00+01:00"}, "organizer": {"self": true}})
    }
    fn setup(h: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> (Arc<Core>, tempfile::TempDir, Srv) {
        let rt = tokio::runtime::Handle::current();
        let srv = tokio::task::block_in_place(|| rt.block_on(Srv::start(move |r| if r.starts_with("POST /token") { (200, json!({"access_token": "at", "expires_in": 3600}).to_string()) } else { h(r) })));
        let (c, d, _) = test_core_ep(eps(&srv.base));
        crate::google::creds_set(&c, "i", "s").unwrap();
        add_account(&c, "a", "google", "a@x.com").unwrap();
        c.secrets.set("gtoken:a", "rt-a").unwrap();
        (c, d, srv)
    }
    fn lists(req: &str) -> Option<(u16, String)> {
        req.starts_with("GET /cal/users/me/calendarList").then(|| (200, json!({"items": [
            {"id": "c1", "summary": "Main", "accessRole": "owner", "primary": true, "selected": true},
            {"id": "c2", "summary": "Holidays", "accessRole": "reader", "selected": false}]}).to_string()))
    }
    const W: (&str, &str) = ("2029-12-31T00:00:00Z", "2030-01-03T00:00:00Z");

    #[tokio::test(flavor = "multi_thread")]
    async fn token_sync_cancelled_and_410() {
        let gone = Arc::new(AtomicUsize::new(0));
        let g2 = gone.clone();
        let (c, _d, srv) = setup(move |r| {
            if let Some(x) = lists(r) {
                return x;
            }
            if r.starts_with("GET /cal/calendars/c1/events") {
                if r.contains("syncToken=tok1") {
                    return (200, json!({"items": [{"id": "e1", "status": "cancelled"}, ev("e3", "three")], "nextSyncToken": "tok2"}).to_string());
                }
                if r.contains("syncToken=") {
                    g2.fetch_add(1, Ordering::SeqCst);
                    return (410, json!({"error": {"message": "Sync token is no longer valid"}}).to_string());
                }
                return (200, json!({"items": [ev("e1", "one"), ev("e2", "two")], "nextSyncToken": "tok1"}).to_string());
            }
            if r.starts_with("GET /cal/calendars/c2/events") {
                return (200, json!({"items": [ev("h1", "holiday")], "nextSyncToken": "h-tok"}).to_string());
            }
            (404, "{}".into())
        });
        crate::cal::refresh(&c, Some("a")).await.unwrap();
        let cals = calendars_list(&c).unwrap();
        assert_eq!(cals.len(), 2, "nothing is hidden silently");
        assert!(cals[0].editable && cals[0].visible && cals[0].primary);
        assert!(!cals[1].editable && !cals[1].visible);
        let l = cal_list(&c, W.0, W.1).unwrap();
        assert_eq!(l.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["one", "two"]);
        assert_eq!(l[0].tz.as_deref(), Some("Europe/Dublin"));
        calendar_set(&c, "a", "c2", CalPatch { visible: Some(true), color: Some("#112233".into()) }).unwrap();
        let l = cal_list(&c, W.0, W.1).unwrap();
        assert_eq!(l.len(), 3);
        assert!(l.iter().find(|e| e.title == "holiday").map(|e| !e.editable && e.read_only_reason.is_some()).unwrap());
        assert_eq!(calendars_list(&c).unwrap()[1].color, "#112233");
        // follow-up uses the token and none of the window parameters
        crate::cal::refresh(&c, Some("a")).await.unwrap();
        let log = srv.log.lock().unwrap().clone();
        let inc = log.iter().find(|r| r.contains("syncToken=tok1")).unwrap();
        assert!(!inc.contains("timeMin") && !inc.contains("timeMax") && !inc.contains("orderBy"), "{inc}");
        let titles: Vec<String> = cal_list(&c, W.0, W.1).unwrap().into_iter().map(|e| e.title).collect();
        assert!(titles.contains(&"three".to_string()) && !titles.contains(&"one".to_string()) && titles.contains(&"two".to_string()));
        // 410 => full resync
        crate::cal::refresh(&c, Some("a")).await.unwrap();
        assert_eq!(gone.load(Ordering::SeqCst), 1);
        let titles: Vec<String> = cal_list(&c, W.0, W.1).unwrap().into_iter().map(|e| e.title).collect();
        assert!(titles.contains(&"one".to_string()) && !titles.contains(&"three".to_string()));
        assert_eq!(account(&c, "a").unwrap().cal_status, "ok");
        assert!(account(&c, "a").unwrap().cal_last_sync.is_some());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn missing_calendarlist_scope_falls_back_to_primary() {
        let (c, _d, srv) = setup(|r| {
            if r.starts_with("GET /cal/users/me/calendarList") {
                return (403, json!({"error": {"message": "Request had insufficient authentication scopes."}}).to_string());
            }
            if r.starts_with("GET /cal/calendars/primary/events") {
                return (200, json!({"items": [ev("e1", "one")], "nextSyncToken": "t"}).to_string());
            }
            (404, "{}".into())
        });
        crate::cal::refresh(&c, Some("a")).await.unwrap();
        assert_eq!(calendars_list(&c).unwrap().len(), 1);
        assert_eq!(cal_list(&c, W.0, W.1).unwrap().len(), 1);
        assert_eq!(srv.count("calendars/primary/events"), 1);
        assert!(crate::google::SCOPES.contains(&"https://www.googleapis.com/auth/calendar.calendarlist.readonly"));
    }

    #[test]
    fn parse_join_and_ownership() {
        let v = json!({"id": "x", "summary": "S", "start": {"dateTime": "2030-01-01T10:00:00Z"}, "end": {"dateTime": "2030-01-01T11:00:00Z"}, "hangoutLink": "https://meet.google.com/abc-defg-hij", "organizer": {"email": "boss@x.com"}});
        let r = parse("a", "c", true, &v).unwrap();
        assert_eq!((r.ev.join_kind.as_deref(), r.ev.editable, r.ev.read_only_reason.as_deref()), (Some("meet"), false, Some("Organised by someone else")));
        let v = json!({"id": "x", "summary": "S", "location": "see https://teams.microsoft.com/l/meetup-join/19%3a123", "description": "zoom https://us02web.zoom.us/j/123?pwd=a.", "start": {"date": "2030-02-01"}, "end": {"date": "2030-02-02"}});
        let r = parse("a", "c", true, &v).unwrap();
        assert_eq!((r.ev.join_kind.as_deref(), r.ev.all_day, r.ev.editable), (Some("teams"), true, true));
        assert!(parse("a", "c", false, &v).unwrap().ev.read_only_reason.is_some());
        let task = json!({"id": "t", "summary": "T", "start": {"dateTime": "2030-01-01T10:00:00Z"}, "end": {"dateTime": "2030-01-01T10:30:00Z"}, "extendedProperties": {"private": {"workdeskTask": "1"}}});
        assert!(parse("a", "c", true, &task).unwrap().hidden);
    }

    fn mk(c: &Core, id: &str, editable_cal: bool) -> CalEvent {
        let _ = (c, editable_cal);
        CalEvent { id: Some(id.into()), account_id: "a".into(), calendar_id: "c1".into(), provider: "google".into(), title: "one".into(), start: "2030-01-01T09:00:00.000Z".into(), end: "2030-01-01T10:00:00.000Z".into(), ..Default::default() }
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn writes_dst_patch_only_changes_412_and_scopes() {
        let (c, _d, srv) = setup(|r| {
            if let Some(x) = lists(r) {
                return x;
            }
            if r.starts_with("POST /cal/calendars/c1/events") {
                return (200, json!({"id": "n1", "summary": "Standup", "recurrence": ["RRULE:FREQ=WEEKLY"], "start": {"dateTime": "2031-04-07T09:00:00+01:00"}, "end": {"dateTime": "2031-04-07T09:30:00+01:00"}}).to_string());
            }
            if r.starts_with("PATCH /cal/calendars/c1/events/bad") {
                return (412, json!({"error": {"message": "Precondition Failed"}}).to_string());
            }
            if r.starts_with("PATCH /cal/calendars/c1/events/") {
                return (200, ev("e1", "renamed").to_string());
            }
            if r.starts_with("GET /cal/calendars/c1/events") {
                return (200, json!({"items": [ev("e1", "one"), ev("bad", "bad"), json!({"id": "i1", "recurringEventId": "m1", "summary": "inst", "organizer": {"self": true}, "start": {"dateTime": "2030-01-01T12:00:00Z"}, "end": {"dateTime": "2030-01-01T13:00:00Z"}})], "nextSyncToken": "t"}).to_string());
            }
            if r.starts_with("DELETE") {
                return (204, "".into());
            }
            (200, "{}".into())
        });
        crate::cal::refresh(&c, Some("a")).await.unwrap();
        // DST: weekly 09:00 Dublin time in April (UTC+1) is sent as local wall time + zone, never as a fixed UTC hour
        let mut e = mk(&c, "", true);
        e.id = None;
        e.title = "Standup".into();
        e.tz = Some("Europe/Dublin".into());
        e.start = "2031-04-07T08:00:00Z".into();
        e.end = "2031-04-07T08:30:00Z".into();
        e.recur = Some("weekly".into());
        e.recur_until = Some("2031-12-31".into());
        let out = crate::cal::save(&c, e.clone(), None).await.unwrap();
        assert!(out.recurring);
        let post: Value = serde_json::from_str(&req_body(srv.log.lock().unwrap().iter().find(|r| r.starts_with("POST /cal/calendars/c1/events")).unwrap())).unwrap();
        assert_eq!((post["start"]["dateTime"].as_str(), post["start"]["timeZone"].as_str()), (Some("2031-04-07T09:00:00"), Some("Europe/Dublin")));
        assert!(post["recurrence"][0].as_str().unwrap().starts_with("RRULE:FREQ=WEEKLY;UNTIL=20311231T"));
        // winter start (UTC+0) is also 09:00 local
        e.start = "2031-01-06T09:00:00Z".into();
        e.end = "2031-01-06T09:30:00Z".into();
        crate::cal::save(&c, e, None).await.unwrap();
        assert!(srv.log.lock().unwrap().iter().filter(|r| r.starts_with("POST ")).any(|r| req_body(r).contains("2031-01-06T09:00:00")));
        // PATCH carries only the changed field plus If-Match
        let mut up = mk(&c, "e1", true);
        up.title = "renamed".into();
        up.start = cal_list(&c, W.0, W.1).unwrap().iter().find(|x| x.id.as_deref() == Some("e1")).unwrap().start.clone();
        up.end = cal_list(&c, W.0, W.1).unwrap().iter().find(|x| x.id.as_deref() == Some("e1")).unwrap().end.clone();
        crate::cal::save(&c, up, None).await.unwrap();
        let p = srv.log.lock().unwrap().iter().find(|r| r.starts_with("PATCH /cal/calendars/c1/events/e1")).unwrap().clone();
        assert_eq!(serde_json::from_str::<Value>(&req_body(&p)).unwrap(), json!({"summary": "renamed"}));
        assert!(p.to_lowercase().contains("if-match: \"e-e1\""));
        // 412 -> refreshed, readable message
        let cur = cal_list(&c, W.0, W.1).unwrap().into_iter().find(|x| x.id.as_deref() == Some("bad")).unwrap();
        let mut b = cur.clone();
        b.title = "x".into();
        let err = crate::cal::save(&c, b, None).await.unwrap_err();
        assert_eq!(err.msg, STALE_MSG);
        // series: time change refused, title change goes to the master
        let inst = cal_list(&c, W.0, W.1).unwrap().into_iter().find(|x| x.id.as_deref() == Some("i1")).unwrap();
        let mut t = inst.clone();
        t.start = "2030-01-01T13:00:00.000Z".into();
        t.end = "2030-01-01T14:00:00.000Z".into();
        assert!(crate::cal::save(&c, t, Some("all")).await.unwrap_err().msg.contains("time of every event"));
        let mut t = inst.clone();
        t.title = "all renamed".into();
        crate::cal::save(&c, t, Some("all")).await.unwrap();
        assert!(srv.count("PATCH /cal/calendars/c1/events/m1") == 1);
        crate::cal::delete(&c, "a", "c1", "i1", Some("all")).await.unwrap();
        assert_eq!(srv.count("DELETE /cal/calendars/c1/events/m1"), 1);
        // read-only calendar and foreign events are refused
        calendar_readonly(&c);
        let mut ro = mk(&c, "e1", false);
        ro.calendar_id = "c1".into();
        assert!(crate::cal::save(&c, ro, None).await.unwrap_err().msg.contains("read-only"));
        assert!(crate::cal::delete(&c, "a", "c1", "e1", None).await.unwrap_err().msg.contains("read-only"));
    }
    fn calendar_readonly(c: &Core) {
        c.db(|d| Ok(d.execute("UPDATE calendars SET editable=0", [])?)).unwrap();
    }
}
