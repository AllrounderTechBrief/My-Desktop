//! Provider-neutral calendar model, cache, dedupe, refresh orchestration and write dispatch.
use crate::core::*;
use crate::google::{account, accounts, Account};
use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

pub const CONSENT_MSG: &str = "Your organisation needs an administrator to approve My Desktop Hub.";
pub const RECONNECT: &str = "Reconnect needed";
pub const STALE_MSG: &str = "This event was changed elsewhere. Refreshed, please try again.";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Also {
    pub account_id: String,
    pub calendar_id: String,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CalEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub account_id: String,
    pub calendar_id: String,
    pub provider: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tz: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reminder_mins: Option<i64>,
    pub categories: Vec<String>,
    pub editable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_only_reason: Option<String>,
    pub recurring: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recur: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recur_until: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organizer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    pub also: Vec<Also>,
}
/// A cached event plus the columns that are not part of the UI model.
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub ev: CalEvent,
    pub hidden: bool,
    pub uid: Option<String>,
    pub mine: bool,
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CalInfo {
    pub account_id: String,
    pub id: String,
    pub provider: String,
    pub name: String,
    pub color: String,
    pub editable: bool,
    pub visible: bool,
    pub primary: bool,
    pub last_sync: Option<String>,
    pub error: Option<String>,
}
#[derive(Deserialize, Default)]
pub struct CalPatch {
    pub visible: Option<bool>,
    pub color: Option<String>,
}
#[derive(Clone, Debug)]
pub struct CalMeta {
    pub id: String,
    pub name: String,
    pub pcolor: Option<String>,
    pub editable: bool,
    pub visible: bool,
    pub primary: bool,
}
#[derive(Clone, Debug)]
pub struct CalRow {
    pub id: String,
    pub editable: bool,
    pub sync: Option<String>,
    pub last_full: Option<String>,
}

// ---------- time helpers ----------
pub fn sort_key(t: &str, all_day: bool) -> String {
    if all_day {
        format!("{}T00:00:00.000Z", t.get(..10).unwrap_or(t))
    } else {
        norm_ts(t)
    }
}
pub fn date_of(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}
const WIN: [(&str, &str); 44] = [
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("Canada Central Standard Time", "America/Regina"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Argentina Standard Time", "America/Argentina/Buenos_Aires"),
    ("India Standard Time", "Asia/Kolkata"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("Arab Standard Time", "Asia/Riyadh"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Egypt Standard Time", "Africa/Cairo"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("W. Australia Standard Time", "Australia/Perth"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("Tonga Standard Time", "Pacific/Tongatapu"),
    ("Samoa Standard Time", "Pacific/Apia"),
    ("Line Islands Standard Time", "Pacific/Kiritimati"),
    ("UTC", "UTC"),
];
pub fn tz_by_name(n: &str) -> Option<Tz> {
    let n = n.trim().trim_matches('"');
    n.parse::<Tz>().ok().or_else(|| WIN.iter().find(|(w, _)| w.eq_ignore_ascii_case(n)).and_then(|(_, i)| i.parse().ok()))
}
/// Calendar zone: setting calTz, else Europe/Dublin for an Irish weather city, else the system zone.
pub fn tz_for(c: &Core) -> Tz {
    if let Some(t) = c.setting_str("calTz").and_then(|s| tz_by_name(&s)) {
        return t;
    }
    if let Some(city) = c.setting("city") {
        let (la, lo) = (city["lat"].as_f64().unwrap_or(0.0), city["lon"].as_f64().unwrap_or(0.0));
        if (51.3..=55.4).contains(&la) && (-10.7..=-6.0).contains(&lo) {
            return chrono_tz::Europe::Dublin;
        }
    }
    iana_time_zone::get_timezone().ok().and_then(|s| s.parse().ok()).unwrap_or(chrono_tz::UTC)
}
/// Local wall time to UTC; a time inside a DST gap moves forward an hour.
pub fn wall_to_utc(n: NaiveDateTime, tz: Tz) -> DateTime<Utc> {
    tz.from_local_datetime(&n).earliest().or_else(|| tz.from_local_datetime(&(n + chrono::Duration::hours(1))).earliest()).map(|d| d.with_timezone(&Utc)).unwrap_or_else(|| Utc.from_utc_datetime(&n))
}
pub fn parse_naive(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim_end_matches('Z');
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f").ok().or_else(|| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok())
}
pub fn utc_iso(d: DateTime<Utc>) -> String {
    d.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}
/// UTC start/end -> (date, date) of an all-day event whose midnight is in zone `tz`.
pub fn day_in(utc: &str, tz: Option<Tz>) -> Option<NaiveDate> {
    let n = parse_naive(utc)?;
    Some(match tz {
        Some(z) => Utc.from_utc_datetime(&n).with_timezone(&z).date_naive(),
        None => (n + chrono::Duration::hours(12)).date(), // unknown zone: nearest midnight
    })
}
pub struct Times {
    pub all_day: bool,
    pub start: String,
    pub end: String,
    pub tz: Tz,
}
/// Outgoing times as local wall clock + IANA zone (so recurring events stay at the same local hour across DST).
pub fn out_times(c: &Core, e: &CalEvent) -> R<Times> {
    let tz = e.tz.as_deref().and_then(tz_by_name).unwrap_or_else(|| tz_for(c));
    if e.all_day {
        let (Some(s), Some(en)) = (date_of(&e.start), date_of(&e.end)) else { return fail("Pick a valid date") };
        if en <= s {
            return fail("The end date must be after the start date");
        }
        return Ok(Times { all_day: true, start: s.to_string(), end: en.to_string(), tz });
    }
    let (Some(s), Some(en)) = (parse_ts(&e.start), parse_ts(&e.end)) else { return fail("Pick a valid start and end time") };
    if en <= s {
        return fail("The end time must be after the start time");
    }
    let w = |d: DateTime<Utc>| d.with_timezone(&tz).format("%Y-%m-%dT%H:%M:%S").to_string();
    Ok(Times { all_day: false, start: w(s), end: w(en), tz })
}

// ---------- join links ----------
pub fn join_kind(u: &str) -> Option<&'static str> {
    let url = reqwest::Url::parse(u).ok()?;
    if url.scheme() != "https" {
        return None;
    }
    let h = url.host_str()?.to_lowercase();
    let is = |d: &str| h == d || h.ends_with(&format!(".{d}"));
    if is("teams.microsoft.com") || is("teams.live.com") {
        Some("teams")
    } else if h == "meet.google.com" {
        Some("meet")
    } else if is("zoom.us") || is("zoom.com") || is("zoomgov.com") {
        Some("zoom")
    } else if is("webex.com") || is("whereby.com") || h == "meet.jit.si" || is("gotomeeting.com") {
        Some("other")
    } else {
        None
    }
}
pub fn find_join(texts: &[&str]) -> Option<(String, &'static str)> {
    for t in texts {
        let t = t.replace("&amp;", "&");
        for (i, _) in t.match_indices("https://") {
            let u: String = t[i..].chars().take_while(|c| !c.is_whitespace() && !"\"'<>)]".contains(*c)).collect();
            let u = u.trim_end_matches(['.', ',', ';']).to_string();
            if let Some(k) = join_kind(&u) {
                return Some((u, k));
            }
        }
    }
    None
}
pub fn join_open_ok(u: &str) -> R<()> {
    if join_kind(u).is_none() {
        return fail("Only https meeting links (Teams, Meet, Zoom, Webex) can be opened from here");
    }
    Ok(())
}

// ---------- db: events ----------
fn store(d: &Connection, r: &Row) -> R<()> {
    let e = &r.ev;
    d.execute(
        "INSERT OR REPLACE INTO events(account_id,calendar_id,id,data,s,e,hidden,ical_uid,mine) VALUES(?,?,?,?,?,?,?,?,?)",
        params![e.account_id, e.calendar_id, e.id, serde_json::to_string(e)?, sort_key(&e.start, e.all_day), sort_key(&e.end, e.all_day), r.hidden as i64, r.uid, r.mine as i64],
    )?;
    Ok(())
}
pub fn tx<T>(c: &Core, f: impl FnOnce(&Connection) -> R<T>) -> R<T> {
    c.db(|d| {
        d.execute_batch("BEGIN")?;
        let r = f(d);
        d.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        r
    })
}
pub fn replace_events(c: &Core, acct: &str, cal: &str, rows: &[Row]) -> R<()> {
    tx(c, |d| {
        d.execute("DELETE FROM events WHERE account_id=? AND calendar_id=?", params![acct, cal])?;
        rows.iter().try_for_each(|r| store(d, r))
    })
}
pub fn apply_events(c: &Core, acct: &str, cal: &str, up: &[Row], gone: &[String]) -> R<()> {
    tx(c, |d| {
        for g in gone {
            d.execute("DELETE FROM events WHERE account_id=? AND calendar_id=? AND id=?", params![acct, cal, g])?;
        }
        up.iter().try_for_each(|r| store(d, r))
    })
}
pub fn cached(c: &Core, acct: &str, cal: &str, id: &str) -> Option<Row> {
    c.db(|d| {
        Ok(d.query_row("SELECT data,hidden,ical_uid,mine FROM events WHERE account_id=? AND calendar_id=? AND id=?", params![acct, cal, id], |r| {
            Ok(Row { ev: serde_json::from_str(&r.get::<_, String>(0)?).unwrap_or_default(), hidden: r.get::<_, i64>(1)? != 0, uid: r.get(2)?, mine: r.get::<_, i64>(3)? != 0 })
        })
        .optional()?)
    })
    .ok()
    .flatten()
}
pub fn drop_event(c: &Core, acct: &str, cal: &str, id: &str) {
    let _ = c.db(|d| Ok(d.execute("DELETE FROM events WHERE account_id=? AND calendar_id=? AND id=?", params![acct, cal, id])?));
}
pub fn drop_series(c: &Core, acct: &str, cal: &str, series: &str) {
    let _ = c.db(|d| Ok(d.execute("DELETE FROM events WHERE account_id=? AND calendar_id=? AND json_extract(data,'$.seriesId')=?", params![acct, cal, series])?));
}

// ---------- db: calendars ----------
pub fn upsert_calendars(c: &Core, acct: &str, list: &[CalMeta]) -> R<()> {
    tx(c, |d| {
        for m in list {
            d.execute(
                "INSERT INTO calendars(account_id,id,name,pcolor,editable,visible,is_primary) VALUES(?,?,?,?,?,?,?) ON CONFLICT(account_id,id) DO UPDATE SET name=excluded.name,pcolor=excluded.pcolor,editable=excluded.editable,is_primary=excluded.is_primary",
                params![acct, m.id, m.name, m.pcolor, m.editable as i64, m.visible as i64, m.primary as i64],
            )?;
        }
        let have: Vec<String> = {
            let mut s = d.prepare("SELECT id FROM calendars WHERE account_id=?")?;
            let v = s.query_map([acct], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
            v
        };
        for h in have.iter().filter(|h| !list.iter().any(|m| &m.id == *h)) {
            d.execute("DELETE FROM calendars WHERE account_id=? AND id=?", params![acct, h])?;
            d.execute("DELETE FROM events WHERE account_id=? AND calendar_id=?", params![acct, h])?;
        }
        Ok(())
    })
}
pub fn calendars_of(c: &Core, acct: &str) -> R<Vec<CalRow>> {
    c.db(|d| {
        let mut s = d.prepare("SELECT id,editable,sync,last_full FROM calendars WHERE account_id=? ORDER BY is_primary DESC, name")?;
        let v = s.query_map([acct], |r| Ok(CalRow { id: r.get(0)?, editable: r.get::<_, i64>(1)? != 0, sync: r.get(2)?, last_full: r.get(3)? }))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })
}
pub fn calendar(c: &Core, acct: &str, id: &str) -> R<CalRow> {
    calendars_of(c, acct)?.into_iter().find(|r| r.id == id).ok_or_else(|| AppErr::from("Calendar not found. Refresh and try again."))
}
pub fn cal_done(c: &Core, acct: &str, cal: &str, sync: Option<&str>, full: bool, err: Option<&str>) {
    let _ = c.db(|d| {
        let now = now_iso();
        Ok(d.execute(
            "UPDATE calendars SET sync=?3,last_full=CASE WHEN ?4 THEN ?5 ELSE last_full END,last_sync=CASE WHEN ?6 IS NULL THEN ?5 ELSE last_sync END,error=?6 WHERE account_id=?1 AND id=?2",
            params![acct, cal, sync, full, now, err],
        )?)
    });
}
pub fn full_due(r: &CalRow) -> bool {
    r.sync.is_none() || r.last_full.as_deref().and_then(parse_ts).map(|t| Utc::now() - t > chrono::Duration::days(7)).unwrap_or(true)
}
pub fn calendars_list(c: &Core) -> R<Vec<CalInfo>> {
    c.db(|d| {
        let mut s = d.prepare("SELECT c.account_id,c.id,a.provider,c.name,COALESCE(c.color, CASE WHEN c.is_primary=0 THEN c.pcolor END, a.color),c.editable,c.visible,c.is_primary,c.last_sync,c.error FROM calendars c JOIN accounts a ON a.id=c.account_id ORDER BY a.rowid, c.is_primary DESC, c.name COLLATE NOCASE")?;
        let v = s
            .query_map([], |r| {
                Ok(CalInfo { account_id: r.get(0)?, id: r.get(1)?, provider: r.get(2)?, name: r.get(3)?, color: r.get(4)?, editable: r.get::<_, i64>(5)? != 0, visible: r.get::<_, i64>(6)? != 0, primary: r.get::<_, i64>(7)? != 0, last_sync: r.get(8)?, error: r.get(9)? })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })
}
pub fn calendar_set(c: &Core, acct: &str, id: &str, p: CalPatch) -> R<()> {
    if let Some(col) = &p.color {
        if !(col.len() == 7 && col.starts_with('#') && col[1..].chars().all(|x| x.is_ascii_hexdigit())) {
            return fail("Colour must look like #3b82f6");
        }
    }
    let n = c.db(|d| {
        let mut n = 0;
        if let Some(v) = p.visible {
            n += d.execute("UPDATE calendars SET visible=? WHERE account_id=? AND id=?", params![v as i64, acct, id])?;
        }
        if let Some(col) = &p.color {
            n += d.execute("UPDATE calendars SET color=? WHERE account_id=? AND id=?", params![col, acct, id])?;
        }
        Ok(n)
    })?;
    if n == 0 && p.visible.is_some() | p.color.is_some() {
        return fail("Calendar not found");
    }
    c.emit("cal-changed", json!({}));
    Ok(())
}

// ---------- list + dedupe ----------
/// One event per (iCalUID, start) or (join link, start); keep the editable copy, then the organiser's.
pub fn dedupe(v: Vec<(CalEvent, Option<String>, bool)>) -> Vec<CalEvent> {
    let mut grp: Vec<usize> = (0..v.len()).collect();
    fn root(g: &mut [usize], mut i: usize) -> usize {
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (i, (e, uid, _)) in v.iter().enumerate() {
        let mut keys = vec![];
        if let Some(u) = uid.as_ref().filter(|u| !u.is_empty()) {
            keys.push(format!("u|{u}|{}", e.start));
        }
        if let Some(j) = e.join_url.as_ref() {
            keys.push(format!("j|{j}|{}", e.start));
        }
        for k in keys {
            match seen.get(&k) {
                Some(&o) => {
                    let (a, b) = (root(&mut grp, o), root(&mut grp, i));
                    grp[b] = a;
                }
                None => {
                    seen.insert(k, i);
                }
            }
        }
    }
    let mut best: HashMap<usize, usize> = HashMap::new();
    for i in 0..v.len() {
        let r = root(&mut grp, i);
        let score = |k: usize| (v[k].0.editable, v[k].2);
        match best.get(&r) {
            Some(&b) if score(b) >= score(i) => {}
            _ => {
                best.insert(r, i);
            }
        }
    }
    let mut out = vec![];
    for i in 0..v.len() {
        let r = root(&mut grp, i);
        if best[&r] != i {
            continue;
        }
        let mut e = v[i].0.clone();
        for (k, o) in v.iter().enumerate() {
            if k != i && root(&mut grp, k) == r {
                e.also.push(Also { account_id: o.0.account_id.clone(), calendar_id: o.0.calendar_id.clone() });
            }
        }
        out.push(e);
    }
    out
}
pub fn cal_list(c: &Core, from: &str, to: &str) -> R<Vec<CalEvent>> {
    let f = if parse_ts(from).is_some() { norm_ts(from) } else { format!("{}T00:00:00.000Z", from.get(..10).unwrap_or(from)) };
    let t = if parse_ts(to).is_some() { norm_ts(to) } else { format!("{}T23:59:59.999Z", to.get(..10).unwrap_or(to)) };
    c.db(|d| {
        // task-reminder events the app made itself stay hidden, also where another calendar shows a copy
        let mut hide: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut s = d.prepare("SELECT id,ical_uid FROM events WHERE hidden=1")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))? {
            let (id, uid) = r?;
            hide.insert(id);
            hide.extend(uid);
        }
        for it in crate::items::list_all_tasks(d)? {
            if let Some(g) = it.data["gevent"]["id"].as_str() {
                hide.insert(g.to_string());
                hide.insert(format!("{g}@google.com"));
            }
        }
        let mut s = d.prepare("SELECT e.data,e.ical_uid,e.mine,c.editable,e.id FROM events e JOIN calendars c ON c.account_id=e.account_id AND c.id=e.calendar_id WHERE c.visible=1 AND e.hidden=0 AND e.s<?2 AND (e.e>?1 OR e.s>=?1) ORDER BY e.s, e.rowid")?;
        let mut v = vec![];
        for r in s.query_map([&f, &t], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)? != 0, r.get::<_, i64>(3)? != 0, r.get::<_, String>(4)?)))? {
            let (j, uid, mine, cal_ed, id) = r?;
            let Ok(mut e) = serde_json::from_str::<CalEvent>(&j) else { continue };
            if hide.contains(&id) || uid.as_ref().map(|u| hide.contains(u)).unwrap_or(false) {
                continue;
            }
            if !cal_ed && e.editable {
                e.editable = false;
                e.read_only_reason = Some("This calendar is read-only".into());
            }
            v.push((e, uid, mine));
        }
        Ok(dedupe(v))
    })
}

// ---------- refresh ----------
pub fn status_of(e: &AppErr) -> &'static str {
    if e.offline() {
        "offline"
    } else if e.msg == RECONNECT {
        "reconnect"
    } else if e.msg == CONSENT_MSG {
        "consent"
    } else {
        "error"
    }
}
struct Busy<'a>(&'a Core, String);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.cal_busy.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.1);
    }
}
fn set_cal_status(c: &Core, id: &str, st: &str, err: Option<&str>, ok: bool) {
    let _ = c.db(|d| Ok(d.execute("UPDATE accounts SET cal_status=?2,cal_error=?3,cal_last_sync=CASE WHEN ?4 THEN ?5 ELSE cal_last_sync END WHERE id=?1", params![id, st, err, ok, now_iso()])?));
}
/// Refresh one account's calendars. Independent of every other account; a second call while one runs is a no-op.
pub async fn refresh_account(c: &Arc<Core>, a: &Account, explicit: bool) -> R<()> {
    if !c.cal_busy.lock().unwrap_or_else(|e| e.into_inner()).insert(a.id.clone()) {
        return Ok(());
    }
    let _g = Busy(c, a.id.clone());
    if a.provider != "ics" && a.status == "reconnect" {
        set_cal_status(c, &a.id, "reconnect", a.error.as_deref(), false);
        return fail(RECONNECT);
    }
    if a.provider == "google" && !crate::google::has(c, &a.id, "calendar") {
        return Ok(());
    }
    if !explicit && a.cal_status == "consent" {
        return fail(CONSENT_MSG);
    }
    set_cal_status(c, &a.id, "syncing", None, false);
    c.emit("accounts-changed", json!({}));
    let r = match a.provider.as_str() {
        "google" => crate::gcal::sync(c, &a.id).await,
        "microsoft" => crate::msgraph::sync(c, &a.id).await,
        "ics" => crate::ics::sync(c, &a.id).await,
        p => fail(format!("Unknown calendar provider {p}")),
    };
    match &r {
        Ok(()) => set_cal_status(c, &a.id, "ok", None, true),
        Err(e) => {
            let st = status_of(e);
            let msg = if st == "offline" { "You appear to be offline. Showing saved events.".to_string() } else { e.msg.clone() };
            set_cal_status(c, &a.id, st, Some(&msg), false);
        }
    }
    c.emit("cal-changed", json!({}));
    c.emit("accounts-changed", json!({}));
    r
}
pub async fn refresh(c: &Arc<Core>, only: Option<&str>) -> R<()> {
    let list: Vec<Account> = match only {
        Some(id) => vec![account(c, id)?],
        None => accounts(c)?,
    };
    let mut first = None;
    for a in list {
        if let Err(e) = refresh_account(c, &a, only.is_some()).await {
            first.get_or_insert(e);
        }
    }
    if only.is_some() {
        first.map_or(Ok(()), Err)
    } else {
        Ok(())
    }
}

// ---------- write dispatch ----------
pub struct Edit {
    pub cal: CalRow,
    pub old: Option<Row>,
    /// 'all' on a recurring event: the series master id
    pub series: Option<String>,
    pub title: bool,
    pub location: bool,
    pub notes: bool,
    pub reminder: bool,
    pub time: bool,
}
fn opt(s: &Option<String>) -> &str {
    s.as_deref().unwrap_or("")
}
/// Common safety checks before any provider write.
pub fn prepare(c: &Core, e: &CalEvent, scope: &str, provider: &str) -> R<Edit> {
    if scope != "one" && scope != "all" {
        return fail("Scope must be 'one' or 'all'");
    }
    if e.title.trim().is_empty() {
        return fail("Event title is required");
    }
    let a = account(c, &e.account_id)?;
    if a.provider != provider {
        return fail("Event does not belong to this account");
    }
    out_times(c, e)?;
    let cal = calendar(c, &e.account_id, &e.calendar_id)?;
    if !cal.editable {
        return fail("This calendar is read-only. Pick another calendar.");
    }
    let id = e.id.clone().filter(|i| !i.is_empty());
    let Some(id) = id else {
        return Ok(Edit { cal, old: None, series: None, title: true, location: true, notes: true, reminder: true, time: true });
    };
    let Some(old) = cached(c, &e.account_id, &e.calendar_id, &id) else { return fail("This event is no longer in the cache. Refresh and try again.") };
    if !old.ev.editable || old.hidden {
        return fail(old.ev.read_only_reason.clone().unwrap_or_else(|| "You cannot edit this event".into()));
    }
    let o = &old.ev;
    let time = e.start != o.start || e.end != o.end || e.all_day != o.all_day;
    let series = if scope == "all" && o.recurring { o.series_id.clone() } else { None };
    if series.is_some() && time {
        return fail("Changing the time of every event in a series is not supported here. Edit one occurrence, or change the series in the original calendar app.");
    }
    Ok(Edit {
        title: e.title != o.title,
        location: opt(&e.location) != opt(&o.location),
        notes: opt(&e.notes) != opt(&o.notes),
        reminder: e.reminder_mins != o.reminder_mins,
        time,
        cal,
        old: Some(old),
        series,
    })
}
pub async fn save(c: &Arc<Core>, e: CalEvent, scope: Option<&str>) -> R<CalEvent> {
    let a = account(c, &e.account_id)?;
    let scope = scope.unwrap_or("one");
    let r = match a.provider.as_str() {
        "google" => crate::gcal::save(c, e, scope).await,
        "microsoft" => crate::msgraph::save(c, e, scope).await,
        _ => fail("This calendar is read-only"),
    };
    c.emit("cal-changed", json!({}));
    r
}
pub async fn delete(c: &Arc<Core>, acct: &str, cal: &str, id: &str, scope: Option<&str>) -> R<()> {
    let a = account(c, acct)?;
    let scope = scope.unwrap_or("one");
    if scope != "one" && scope != "all" {
        return fail("Scope must be 'one' or 'all'");
    }
    let calr = calendar(c, acct, cal)?;
    let Some(old) = cached(c, acct, cal, id) else { return fail("This event is no longer in the cache. Refresh and try again.") };
    if !calr.editable {
        return fail("This calendar is read-only");
    }
    if !old.ev.editable || old.hidden {
        return fail(old.ev.read_only_reason.clone().unwrap_or_else(|| "You cannot delete this event".into()));
    }
    let series = if scope == "all" && old.ev.recurring { old.ev.series_id.clone() } else { None };
    let r = match a.provider.as_str() {
        "google" => crate::gcal::delete(c, acct, cal, &old, series).await,
        "microsoft" => crate::msgraph::delete(c, acct, cal, &old, series).await,
        _ => fail("This calendar is read-only"),
    };
    c.emit("cal-changed", json!({}));
    r
}
/// 412: re-sync the account, then tell the user to retry.
pub async fn stale(c: &Arc<Core>, acct: &str) -> AppErr {
    if let Ok(a) = account(c, acct) {
        let _ = refresh_account(c, &a, true).await;
    }
    AppErr { msg: STALE_MSG.into(), status: 412 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn e(acct: &str, cal: &str, id: &str, start: &str, editable: bool) -> CalEvent {
        CalEvent { id: Some(id.into()), account_id: acct.into(), calendar_id: cal.into(), title: id.into(), start: start.into(), end: "2030-01-01T11:00:00.000Z".into(), editable, ..Default::default() }
    }
    fn row(ev: CalEvent, uid: Option<&str>, hidden: bool) -> Row {
        Row { ev, hidden, uid: uid.map(String::from), mine: true }
    }
    fn cal_meta(id: &str, editable: bool) -> CalMeta {
        CalMeta { id: id.into(), name: id.into(), pcolor: None, editable, visible: true, primary: false }
    }
    const S: &str = "2030-01-01T10:00:00.000Z";

    #[test]
    fn dedupe_prefers_editable_then_organiser_and_keeps_distinct_times() {
        let mut j = e("c", "x", "teams-copy", S, false);
        j.join_url = Some("https://teams.microsoft.com/l/meetup-join/1".into());
        let mut j2 = e("d", "y", "ms-copy", S, true);
        j2.join_url = j.join_url.clone();
        let v = vec![
            (e("a", "c1", "ro", S, false), Some("u1".into()), true),
            (e("b", "c2", "rw", S, true), Some("u1".into()), true),
            (e("a", "c1", "other-time", "2030-01-02T10:00:00.000Z", true), Some("u1".into()), true),
            (j, None, true),
            (j2, None, true),
            (e("a", "c1", "plain", S, true), None, true),
        ];
        let out = dedupe(v);
        let ids: Vec<&str> = out.iter().map(|x| x.id.as_deref().unwrap()).collect();
        assert_eq!(ids, ["rw", "other-time", "ms-copy", "plain"]);
        assert_eq!(out[0].also, vec![Also { account_id: "a".into(), calendar_id: "c1".into() }]);
        assert_eq!(out[2].also.len(), 1);
    }

    #[test]
    fn task_reminder_events_stay_hidden_including_copies_and_other_calendars() {
        let (c, _d) = test_core();
        add_account(&c, "g", "google", "g@x.com").unwrap();
        add_account(&c, "m", "microsoft", "m@x.com").unwrap();
        upsert_calendars(&c, "g", &[cal_meta("c1", true)]).unwrap();
        upsert_calendars(&c, "m", &[cal_meta("k", true)]).unwrap();
        let hidden = row(e("g", "c1", "task1", S, true), Some("task1@google.com"), true);
        let copy = row(e("m", "k", "ms-copy", S, true), Some("task1@google.com"), false);
        let by_id = row(e("m", "k", "gev-2", S, true), Some("zzz"), false);
        let shown = row(e("m", "k", "real", S, true), Some("r"), false);
        apply_events(&c, "g", "c1", &[hidden], &[]).unwrap();
        apply_events(&c, "m", "k", &[copy, by_id, shown], &[]).unwrap();
        crate::items::save(&c, "task", None, json!({"title": "t", "priority": "M", "done": false, "gevent": {"account": "g", "id": "gev-2"}})).unwrap();
        let l = cal_list(&c, "2030-01-01", "2030-01-02").unwrap();
        assert_eq!(l.iter().map(|x| x.id.as_deref().unwrap()).collect::<Vec<_>>(), ["real"]);
        // visibility toggle
        calendar_set(&c, "m", "k", CalPatch { visible: Some(false), color: None }).unwrap();
        assert!(cal_list(&c, "2030-01-01", "2030-01-02").unwrap().is_empty());
        assert!(calendar_set(&c, "m", "nope", CalPatch { visible: Some(true), color: None }).is_err());
        assert!(calendar_set(&c, "m", "k", CalPatch { visible: None, color: Some("red".into()) }).is_err());
    }

    #[test]
    fn same_email_in_two_providers_is_two_accounts_but_not_twice_in_one() {
        let (c, _d) = test_core();
        add_account(&c, "g", "google", "me@x.com").unwrap();
        add_account(&c, "m", "microsoft", "me@x.com").unwrap();
        assert!(add_account(&c, "g2", "google", "me@x.com").is_err());
        assert_eq!(crate::google::accounts(&c).unwrap().len(), 2);
        assert_eq!(crate::google::google_accounts(&c).unwrap().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["g"]);
        assert!(crate::google::google_account(&c, "m").is_err());
        // events of equal ids in different accounts do not collide
        upsert_calendars(&c, "g", &[cal_meta("c", true)]).unwrap();
        upsert_calendars(&c, "m", &[cal_meta("c", true)]).unwrap();
        apply_events(&c, "g", "c", &[row(e("g", "c", "same", S, true), None, false)], &[]).unwrap();
        apply_events(&c, "m", "c", &[row(e("m", "c", "same", S, true), None, false)], &[]).unwrap();
        assert!(cached(&c, "g", "c", "same").is_some() && cached(&c, "m", "c", "same").is_some());
        drop_event(&c, "g", "c", "same");
        assert!(cached(&c, "g", "c", "same").is_none() && cached(&c, "m", "c", "same").is_some());
    }

    #[test]
    fn calendar_zone_defaults() {
        let (c, _d) = test_core();
        c.set_setting("city", &json!({"name": "Dublin", "lat": 53.35, "lon": -6.26})).unwrap();
        assert_eq!(tz_for(&c), chrono_tz::Europe::Dublin);
        c.set_setting("calTz", &json!("America/New_York")).unwrap();
        assert_eq!(tz_for(&c), chrono_tz::America::New_York);
        // DST: 09:00 Dublin local on both sides of the March and October changes
        let tz = chrono_tz::Europe::Dublin;
        for (utc, wall) in [("2031-03-24T09:00:00Z", "09:00:00"), ("2031-03-31T08:00:00Z", "09:00:00"), ("2031-10-27T09:00:00Z", "09:00:00"), ("2031-10-20T08:00:00Z", "09:00:00")] {
            let e = CalEvent { start: utc.into(), end: parse_ts(utc).map(|d| (d + chrono::Duration::hours(1)).to_rfc3339()).unwrap(), tz: Some("Europe/Dublin".into()), ..Default::default() };
            let t = out_times(&c, &e).unwrap();
            assert!(t.start.ends_with(wall), "{utc} -> {}", t.start);
            assert_eq!(t.tz, tz);
        }
        assert!(out_times(&c, &CalEvent { start: "2030-01-02".into(), end: "2030-01-02".into(), all_day: true, ..Default::default() }).is_err());
        assert!(join_open_ok("http://teams.microsoft.com/x").is_err());
        assert!(join_open_ok("https://evil.example/teams.microsoft.com").is_err() && join_open_ok("https://us02web.zoom.us/j/1").is_ok());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn one_failing_account_never_blocks_another_and_offline_keeps_cache() {
        let srv = Srv::start(|r| {
            if r.starts_with("POST /token") {
                return (200, json!({"access_token": if r.contains("rt-a") { "at-a" } else { "at-b" }, "expires_in": 3600}).to_string());
            }
            if r.to_lowercase().contains("bearer at-a") {
                return (500, json!({"error": {"message": "boom"}}).to_string());
            }
            if r.starts_with("GET /cal/users/me/calendarList") {
                return (200, json!({"items": [{"id": "c1", "summary": "B", "accessRole": "owner", "primary": true}]}).to_string());
            }
            (200, json!({"items": [{"id": "eb", "summary": "b-event", "start": {"dateTime": "2030-01-01T10:00:00Z"}, "end": {"dateTime": "2030-01-01T11:00:00Z"}}], "nextSyncToken": "t"}).to_string())
        })
        .await;
        let (c, _d, _) = test_core_ep(Endpoints { token: format!("{}/token", srv.base), cal: format!("{}/cal", srv.base), ..Default::default() });
        crate::google::creds_set(&c, "i", "s").unwrap();
        for (id, rt) in [("a", "rt-a"), ("b", "rt-b")] {
            add_account(&c, id, "google", &format!("{id}@x.com")).unwrap();
            c.secrets.set(&format!("gtoken:{id}"), rt).unwrap();
        }
        refresh(&c, None).await.unwrap();
        let (a, b) = (crate::google::account(&c, "a").unwrap(), crate::google::account(&c, "b").unwrap());
        assert_eq!((a.cal_status.as_str(), b.cal_status.as_str()), ("error", "ok"));
        assert!(a.cal_error.is_some() && a.cal_last_sync.is_none() && b.cal_last_sync.is_some());
        assert_eq!(cal_list(&c, "2030-01-01", "2030-01-02").unwrap().len(), 1);
        // now the server disappears: status offline, cache kept, last successful sync stays
        let (c2, _d2, _) = test_core_ep(Endpoints { token: "http://127.0.0.1:1/token".into(), cal: "http://127.0.0.1:1/cal".into(), ..Default::default() });
        crate::google::creds_set(&c2, "i", "s").unwrap();
        add_account(&c2, "b", "google", "b@x.com").unwrap();
        c2.secrets.set("gtoken:b", "rt-b").unwrap();
        upsert_calendars(&c2, "b", &[cal_meta("c1", true)]).unwrap();
        apply_events(&c2, "b", "c1", &[row(e("b", "c1", "kept", S, true), None, false)], &[]).unwrap();
        c2.db(|d| Ok(d.execute("UPDATE accounts SET cal_last_sync='2030-01-01T00:00:00.000Z' WHERE id='b'", [])?)).unwrap();
        assert!(refresh(&c2, Some("b")).await.unwrap_err().offline());
        let b = crate::google::account(&c2, "b").unwrap();
        assert_eq!((b.cal_status.as_str(), b.cal_last_sync.as_deref()), ("offline", Some("2030-01-01T00:00:00.000Z")));
        assert_eq!(cal_list(&c2, "2030-01-01", "2030-01-02").unwrap().len(), 1);
        // concurrency guard: a second refresh of a busy account is a no-op
        c2.cal_busy.lock().unwrap().insert("b".into());
        assert!(refresh(&c2, Some("b")).await.is_ok());
    }
}
