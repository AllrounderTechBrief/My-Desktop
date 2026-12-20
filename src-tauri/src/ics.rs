//! Read-only private calendar links (iCloud, published Outlook): fetch safely, parse iCalendar, expand recurrences.
use crate::cal::*;
use crate::core::*;
use crate::google::{account, send, Account, COLORS};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc, Weekday};
use chrono_tz::Tz;
use rand::Rng;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::Arc;

const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_EVENTS: usize = 5000;
const ID: &str = "ics";

// ---------- URL safety ----------
fn private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            a.is_loopback() || a.is_private() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || a.is_multicast() || (o[0] == 100 && (64..128).contains(&o[1])) || o[0] == 0
        }
        IpAddr::V6(a) => {
            if let Some(v4) = a.to_ipv4_mapped() {
                return private_ip(IpAddr::V4(v4));
            }
            let s = a.segments();
            a.is_loopback() || a.is_unspecified() || a.is_multicast() || (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80
        }
    }
}
pub fn norm_url(c: &Core, raw: &str) -> R<reqwest::Url> {
    let raw = raw.trim();
    let low = raw.to_lowercase();
    let raw = if low.starts_with("webcals:") { format!("https:{}", &raw[8..]) } else if low.starts_with("webcal:") { format!("https:{}", &raw[7..]) } else { raw.to_string() };
    let u = reqwest::Url::parse(&raw).map_err(|_| AppErr::from("That does not look like a calendar link"))?;
    if u.scheme() != "https" && !(c.allow_private && u.scheme() == "http") {
        return fail("Only https (or webcal) calendar links are allowed");
    }
    let h = u.host_str().unwrap_or("").to_lowercase();
    let bare = h.trim_matches(['[', ']']);
    let bad = h.is_empty() || h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") || h.ends_with(".internal") || bare.parse::<IpAddr>().map(private_ip).unwrap_or(false);
    if bad && !c.allow_private {
        return fail("Calendar links on this computer or local network are not allowed");
    }
    Ok(u)
}
async fn check_resolved(c: &Core, u: &reqwest::Url) -> R<()> {
    if c.allow_private {
        return Ok(());
    }
    let (h, p) = (u.host_str().unwrap_or(""), u.port_or_known_default().unwrap_or(443));
    if h.trim_matches(['[', ']']).parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    let addrs = tokio::net::lookup_host((h, p)).await.map_err(|_| AppErr { msg: "offline: cannot find the calendar server".into(), status: 0 })?;
    if addrs.into_iter().any(|a| private_ip(a.ip())) {
        return fail("Calendar links on this computer or local network are not allowed");
    }
    Ok(())
}
pub enum Got {
    Same,
    Body { text: String, etag: Option<String>, lm: Option<String> },
}
/// Redirects are followed by hand so every hop is checked. Errors never contain the URL.
pub async fn fetch(c: &Core, start: &reqwest::Url, cond: Option<(Option<String>, Option<String>)>) -> R<Got> {
    let mut u = start.clone();
    for _ in 0..6 {
        check_resolved(c, &u).await?;
        let r = send(c, || {
            let mut b = c.http_nr.get(u.clone()).header("Accept", "text/calendar, */*");
            if let Some((e, l)) = &cond {
                if let Some(e) = e {
                    b = b.header("If-None-Match", e);
                }
                if let Some(l) = l {
                    b = b.header("If-Modified-Since", l);
                }
            }
            b
        })
        .await
        .map_err(|e| if e.offline() { AppErr { msg: "offline: cannot reach the calendar link".into(), status: 0 } } else { AppErr::from("Could not fetch the calendar link") })?;
        let st = r.status().as_u16();
        if st == 304 {
            return Ok(Got::Same);
        }
        if (301..=308).contains(&st) {
            let Some(loc) = r.headers().get("location").and_then(|h| h.to_str().ok()) else { return fail("The calendar link redirects nowhere") };
            let next = u.join(loc).map_err(|_| AppErr::from("The calendar link redirects to a bad address"))?;
            u = norm_url(c, next.as_str())?;
            continue;
        }
        if !(200..300).contains(&st) {
            return Err(http_err(st, format!("The calendar link answered with error {st}. It may have been turned off or reset.")));
        }
        if r.content_length().map(|l| l as usize > MAX_BYTES).unwrap_or(false) {
            return fail("The calendar file is larger than 10 MB");
        }
        let hv = |k: &str| r.headers().get(k).and_then(|h| h.to_str().ok()).map(String::from);
        let (etag, lm) = (hv("etag"), hv("last-modified"));
        let mut r = r;
        let mut buf: Vec<u8> = vec![];
        while let Some(ch) = r.chunk().await.map_err(|_| AppErr::from("The calendar download was interrupted"))? {
            buf.extend_from_slice(&ch);
            if buf.len() > MAX_BYTES {
                return fail("The calendar file is larger than 10 MB");
            }
        }
        return Ok(Got::Body { text: String::from_utf8_lossy(&buf).to_string(), etag, lm });
    }
    fail("The calendar link redirects too many times")
}

// ---------- iCalendar parsing ----------
#[derive(Clone, Debug)]
struct Dt {
    all_day: bool,
    wall: NaiveDateTime,
    tz: Tz,
}
impl Dt {
    fn utc(&self) -> DateTime<Utc> {
        wall_to_utc(self.wall, self.tz)
    }
    fn utc_or_day(&self) -> DateTime<Utc> {
        if self.all_day {
            chrono::TimeZone::from_utc_datetime(&Utc, &self.wall)
        } else {
            self.utc()
        }
    }
    /// identity of an occurrence for EXDATE / RECURRENCE-ID matching
    fn key(&self) -> String {
        if self.all_day {
            self.wall.date().to_string()
        } else {
            self.utc().format("%Y%m%dT%H%M%SZ").to_string()
        }
    }
}
#[derive(Default, Clone, Debug)]
struct Ev {
    uid: String,
    start: Option<Dt>,
    end: Option<Dt>,
    dur: Option<Duration>,
    summary: String,
    location: Option<String>,
    desc: Option<String>,
    url: Option<String>,
    rrule: Option<String>,
    ex: Vec<Dt>,
    rdate: Vec<Dt>,
    rid: Option<Dt>,
    status: String,
    transp: String,
    cats: Vec<String>,
    organizer: Option<String>,
    alarm: Option<i64>,
    join: Option<String>,
}
fn unfold(t: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in t.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        if (l.starts_with(' ') || l.starts_with('\t')) && !out.is_empty() {
            out.last_mut().unwrap().push_str(&l[1..]);
        } else {
            out.push(l.to_string());
        }
    }
    out
}
type Props = HashMap<String, String>;
fn split_prop(l: &str) -> Option<(String, Props, String)> {
    let mut q = false;
    let i = l.char_indices().find(|(_, ch)| {
        if *ch == '"' {
            q = !q;
        }
        *ch == ':' && !q
    })?;
    let (head, val) = (&l[..i.0], &l[i.0 + 1..]);
    let mut parts = vec![];
    let (mut cur, mut inq) = (String::new(), false);
    for ch in head.chars() {
        match ch {
            '"' => inq = !inq,
            ';' if !inq => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    parts.push(cur);
    let name = parts.remove(0).to_uppercase();
    let params = parts.iter().filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_uppercase(), v.to_string())).collect();
    Some((name, params, val.to_string()))
}
fn unesc(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') | Some('N') => o.push('\n'),
                Some(x) => o.push(x),
                None => {}
            }
        } else {
            o.push(c);
        }
    }
    o
}
fn parse_dt(v: &str, p: &Props, def: Tz) -> Option<Dt> {
    let v = v.trim();
    if v.len() == 8 {
        return Some(Dt { all_day: true, wall: NaiveDate::parse_from_str(v, "%Y%m%d").ok()?.and_time(NaiveTime::MIN), tz: def });
    }
    let utc = v.ends_with('Z');
    let wall = NaiveDateTime::parse_from_str(v.trim_end_matches('Z'), "%Y%m%dT%H%M%S").ok()?;
    let tz = if utc { chrono_tz::UTC } else { p.get("TZID").and_then(|t| tz_by_name(t)).unwrap_or(def) };
    Some(Dt { all_day: false, wall, tz })
}
fn parse_dur(v: &str) -> Option<Duration> {
    let (neg, v) = match v.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, v.trim_start_matches('+')),
    };
    let v = v.strip_prefix('P')?;
    let (mut total, mut num, mut time) = (0i64, String::new(), false);
    for ch in v.chars() {
        match ch {
            'T' => time = true,
            '0'..='9' => num.push(ch),
            _ => {
                let n: i64 = std::mem::take(&mut num).parse().ok()?;
                total += n * match (ch, time) {
                    ('W', _) => 604800,
                    ('D', _) => 86400,
                    ('H', true) => 3600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => return None,
                };
            }
        }
    }
    Some(Duration::seconds(if neg { -total } else { total }))
}
pub struct Parsed {
    evs: Vec<Ev>,
    pub name: Option<String>,
}
pub fn parse_ics(text: &str, def: Tz) -> R<Parsed> {
    let lines = unfold(text);
    if !lines.iter().any(|l| l.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR")) {
        return fail("That link is not a calendar (iCal) file");
    }
    let (mut evs, mut cur, mut alarm, mut name) = (vec![], None::<Ev>, false, None);
    for l in &lines {
        let Some((n, p, v)) = split_prop(l) else { continue };
        match (n.as_str(), v.trim()) {
            ("BEGIN", "VEVENT") => cur = Some(Ev::default()),
            ("END", "VEVENT") => evs.extend(cur.take()),
            ("BEGIN", "VALARM") => alarm = true,
            ("END", "VALARM") => alarm = false,
            ("X-WR-CALNAME", _) if cur.is_none() => name = Some(unesc(&v)),
            _ => {
                let Some(e) = cur.as_mut() else { continue };
                if alarm {
                    if n == "TRIGGER" && e.alarm.is_none() {
                        e.alarm = parse_dur(v.trim()).map(|d| (-d.num_minutes()).max(0));
                    }
                    continue;
                }
                match n.as_str() {
                    "UID" => e.uid = v.trim().to_string(),
                    "DTSTART" => e.start = parse_dt(&v, &p, def),
                    "DTEND" => e.end = parse_dt(&v, &p, def),
                    "DURATION" => e.dur = parse_dur(v.trim()),
                    "SUMMARY" => e.summary = unesc(&v),
                    "LOCATION" => e.location = Some(unesc(&v)).filter(|s| !s.is_empty()),
                    "DESCRIPTION" => e.desc = Some(unesc(&v)).filter(|s| !s.is_empty()),
                    "URL" => e.url = Some(v.trim().to_string()),
                    "RRULE" => e.rrule = Some(v.trim().to_string()),
                    "EXDATE" => e.ex.extend(v.split(',').filter_map(|x| parse_dt(x, &p, def))),
                    "RDATE" => e.rdate.extend(v.split(',').filter(|x| !x.contains('/')).filter_map(|x| parse_dt(x, &p, def))),
                    "RECURRENCE-ID" => e.rid = parse_dt(&v, &p, def),
                    "STATUS" => e.status = v.trim().to_uppercase(),
                    "TRANSP" => e.transp = v.trim().to_uppercase(),
                    "CATEGORIES" => e.cats.extend(v.split(',').map(|s| unesc(s).trim().to_string()).filter(|s| !s.is_empty())),
                    "ORGANIZER" => e.organizer = p.get("CN").cloned().or(Some(v.trim().trim_start_matches("mailto:").to_string())),
                    "X-MICROSOFT-SKYPETEAMSMEETINGURL" | "X-GOOGLE-CONFERENCE" => e.join = Some(v.trim().to_string()),
                    _ => {}
                }
            }
        }
    }
    Ok(Parsed { evs, name })
}

// ---------- recurrence ----------
fn wd(s: &str) -> Option<Weekday> {
    Some(match s {
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        "SU" => Weekday::Sun,
        _ => return None,
    })
}
fn add_months(y: i32, m: u32, k: i64) -> (i32, u32) {
    let t = y as i64 * 12 + (m as i64 - 1) + k;
    (t.div_euclid(12) as i32, t.rem_euclid(12) as u32 + 1)
}
fn dim(y: i32, m: u32) -> u32 {
    let (ny, nm) = add_months(y, m, 1);
    NaiveDate::from_ymd_opt(ny, nm, 1).and_then(|d| d.pred_opt()).map(|d| d.day()).unwrap_or(28)
}
fn nth_wd(y: i32, m: u32, w: Weekday, n: i32) -> Option<NaiveDate> {
    let off = |a: Weekday, b: Weekday| (a.num_days_from_monday() as i64 - b.num_days_from_monday() as i64).rem_euclid(7);
    let d = if n > 0 {
        let f = NaiveDate::from_ymd_opt(y, m, 1)?;
        f + Duration::days(off(w, f.weekday()) + 7 * (n as i64 - 1))
    } else {
        let l = NaiveDate::from_ymd_opt(y, m, dim(y, m))?;
        l - Duration::days(off(l.weekday(), w) + 7 * (-n as i64 - 1))
    };
    (d.month() == m).then_some(d)
}
struct Rule {
    freq: String,
    interval: i64,
    count: Option<usize>,
    until: Option<Dt>,
    byday: Vec<(Option<i32>, Weekday)>,
    bymonthday: Vec<i32>,
    bymonth: Vec<u32>,
}
fn rule(s: &str, def: Tz) -> Option<Rule> {
    let m: HashMap<String, String> = s.split(';').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_uppercase(), v.to_string())).collect();
    let byday = m
        .get("BYDAY")
        .map(|v| {
            v.split(',')
                .filter_map(|x| {
                    let x = x.trim();
                    let (n, d) = x.split_at(x.len().checked_sub(2)?);
                    Some((n.parse::<i32>().ok(), wd(d)?))
                })
                .collect()
        })
        .unwrap_or_default();
    let nums = |k: &str| m.get(k).map(|v| v.split(',').filter_map(|x| x.trim().parse::<i32>().ok()).collect::<Vec<_>>()).unwrap_or_default();
    Some(Rule {
        freq: m.get("FREQ")?.to_uppercase(),
        interval: m.get("INTERVAL").and_then(|v| v.parse().ok()).filter(|n| *n > 0).unwrap_or(1),
        count: m.get("COUNT").and_then(|v| v.parse().ok()),
        until: m.get("UNTIL").and_then(|v| parse_dt(v, &HashMap::new(), def)),
        byday,
        bymonthday: nums("BYMONTHDAY"),
        bymonth: nums("BYMONTH").into_iter().map(|x| x as u32).collect(),
    })
}
/// Wall-clock starts of a series up to `stop` (inclusive). Kept in the event's own zone so DST never moves them.
fn series_starts(s: &Dt, r: &Rule, stop: NaiveDate) -> Vec<NaiveDateTime> {
    let (t, d0) = (s.wall.time(), s.wall.date());
    let mut out: Vec<NaiveDateTime> = vec![];
    let until_ok = |w: NaiveDateTime| match &r.until {
        None => true,
        Some(u) if u.all_day => w.date() <= u.wall.date(),
        Some(u) => wall_to_utc(w, s.tz) <= u.utc(),
    };
    'outer: for k in 0..100_000i64 {
        let step = k * r.interval;
        let days: Vec<NaiveDate> = match r.freq.as_str() {
            "DAILY" => Some(d0 + Duration::days(step)).into_iter().filter(|d| r.byday.is_empty() || r.byday.iter().any(|(_, w)| *w == d.weekday())).collect(),
            "WEEKLY" => {
                let ws = d0 - Duration::days(d0.weekday().num_days_from_monday() as i64) + Duration::days(7 * step);
                let mut w: Vec<Weekday> = if r.byday.is_empty() { vec![d0.weekday()] } else { r.byday.iter().map(|x| x.1).collect() };
                w.sort_by_key(|x| x.num_days_from_monday());
                w.into_iter().map(|x| ws + Duration::days(x.num_days_from_monday() as i64)).collect()
            }
            "MONTHLY" | "YEARLY" => {
                let monthly = r.freq == "MONTHLY";
                let (y, m) = if monthly { add_months(d0.year(), d0.month(), step) } else { (d0.year() + step as i32, d0.month()) };
                let months: Vec<u32> = if monthly { vec![m] } else if r.bymonth.is_empty() { vec![d0.month()] } else { r.bymonth.clone() };
                let mut v = vec![];
                for mm in months {
                    if !r.bymonthday.is_empty() {
                        for d in &r.bymonthday {
                            let day = if *d < 0 { dim(y, mm) as i32 + d + 1 } else { *d };
                            v.extend(NaiveDate::from_ymd_opt(y, mm, day.max(0) as u32));
                        }
                    } else if !r.byday.is_empty() && monthly {
                        for (n, w) in &r.byday {
                            match n {
                                Some(n) => v.extend(nth_wd(y, mm, *w, *n)),
                                None => v.extend((1..=dim(y, mm)).filter_map(|d| NaiveDate::from_ymd_opt(y, mm, d)).filter(|d| d.weekday() == *w)),
                            }
                        }
                    } else {
                        v.extend(NaiveDate::from_ymd_opt(y, mm, d0.day()));
                    }
                }
                v.sort();
                v
            }
            _ => return out,
        };
        for d in days {
            let w = d.and_time(t);
            if w < s.wall {
                continue;
            }
            if d > stop || !until_ok(w) {
                break 'outer;
            }
            out.push(w);
            if r.count.map(|c| out.len() >= c).unwrap_or(false) {
                break 'outer;
            }
        }
        if d0 + Duration::days(step.min(36500)) > stop + Duration::days(400) {
            break;
        }
    }
    out
}
struct Occ<'a> {
    ev: &'a Ev,
    start: Dt,
    end: Dt,
    id: String,
    series: bool,
}
fn finish<'a>(e: &'a Ev, s: Dt, id: String, series: bool) -> Occ<'a> {
    let end = if s.all_day {
        let days = e.end.as_ref().filter(|x| x.all_day).map(|x| (x.wall.date() - s.wall.date()).num_days()).or(e.dur.map(|d| d.num_days())).filter(|d| *d > 0).unwrap_or(1);
        Dt { wall: s.wall + Duration::days(days), ..s.clone() }
    } else {
        let d = e.end.as_ref().map(|x| x.utc() - e.start.as_ref().map(|b| b.utc()).unwrap_or(s.utc())).or(e.dur).filter(|d| *d >= Duration::zero()).unwrap_or_else(Duration::zero);
        Dt { all_day: false, wall: (s.utc() + d).naive_utc(), tz: chrono_tz::UTC }
    };
    Occ { ev: e, start: s, end, id, series }
}
/// All occurrences overlapping [wf, wt). Exceptions (RECURRENCE-ID) replace the occurrence they name.
fn expand(p: &Parsed, wf: DateTime<Utc>, wt: DateTime<Utc>) -> Vec<Occ<'_>> {
    let mut out = vec![];
    let mut ovr: HashMap<&str, Vec<&Ev>> = HashMap::new();
    for e in p.evs.iter().filter(|e| e.rid.is_some()) {
        ovr.entry(e.uid.as_str()).or_default().push(e);
    }
    let keep = |o: &Occ| o.end.utc_or_day() > wf && o.start.utc_or_day() < wt;
    for e in p.evs.iter().filter(|e| e.rid.is_none() && e.start.is_some() && e.status != "CANCELLED") {
        let s = e.start.clone().unwrap();
        let skip: HashSet<String> = ovr.get(e.uid.as_str()).map(|v| v.iter().filter_map(|o| o.rid.as_ref().map(|r| r.key())).collect()).unwrap_or_default();
        let ex: HashSet<String> = e.ex.iter().map(|d| d.key()).collect();
        let mut starts: Vec<Dt> = vec![];
        match e.rrule.as_deref().and_then(|r| rule(r, s.tz)) {
            Some(r) => {
                starts.extend(series_starts(&s, &r, wt.date_naive() + Duration::days(1)).into_iter().map(|w| Dt { wall: w, ..s.clone() }));
                starts.extend(e.rdate.iter().cloned());
            }
            None => {
                starts.push(s.clone());
                starts.extend(e.rdate.iter().cloned());
            }
        }
        let recurring = e.rrule.is_some() || !e.rdate.is_empty() || ovr.contains_key(e.uid.as_str());
        let mut seen = HashSet::new();
        for st in starts {
            let k = st.key();
            if !seen.insert(k.clone()) || ex.contains(&k) || skip.contains(&k) {
                continue;
            }
            let id = if recurring { format!("{}_{k}", e.uid) } else { e.uid.clone() };
            let o = finish(e, st, id, recurring);
            if keep(&o) {
                out.push(o);
            }
        }
    }
    for o in ovr.values().flatten().filter(|o| o.status != "CANCELLED" && o.start.is_some()) {
        let k = o.rid.as_ref().map(|r| r.key()).unwrap_or_default();
        let oc = finish(o, o.start.clone().unwrap(), format!("{}_{k}", o.uid), true);
        if keep(&oc) {
            out.push(oc);
        }
    }
    out
}
pub fn events(p: &Parsed, acct: &str, wf: DateTime<Utc>, wt: DateTime<Utc>) -> Vec<Row> {
    let mut v: Vec<Row> = expand(p, wf, wt)
        .into_iter()
        .take(MAX_EVENTS)
        .map(|o| {
            let e = o.ev;
            let (start, end) = if o.start.all_day { (o.start.wall.date().to_string(), o.end.wall.date().to_string()) } else { (utc_iso(o.start.utc()), utc_iso(o.end.utc())) };
            let join = e.join.clone().and_then(|u| join_kind(&u).map(|k| (u, k))).or_else(|| find_join(&[e.url.as_deref().unwrap_or(""), e.location.as_deref().unwrap_or(""), e.desc.as_deref().unwrap_or("")]));
            let ev = CalEvent {
                id: Some(o.id),
                account_id: acct.into(),
                calendar_id: ID.into(),
                provider: "ics".into(),
                title: if e.summary.is_empty() { "(no title)".into() } else { e.summary.clone() },
                all_day: o.start.all_day,
                start,
                end,
                tz: (!o.start.all_day).then(|| o.start.tz.name().to_string()),
                location: e.location.clone(),
                notes: e.desc.clone(),
                link: e.url.clone().filter(|u| u.starts_with("https://")),
                join_kind: join.as_ref().map(|j| j.1.to_string()),
                join_url: join.map(|j| j.0),
                reminder_mins: e.alarm,
                editable: false,
                read_only_reason: Some("Calendar links are read-only".into()),
                recurring: o.series,
                series_id: o.series.then(|| e.uid.clone()),
                categories: e.cats.clone(),
                status: Some(if e.status == "TENTATIVE" { "tentative" } else if e.transp == "TRANSPARENT" { "free" } else { "confirmed" }.into()),
                organizer: e.organizer.clone(),
                ..Default::default()
            };
            Row { ev, hidden: false, uid: Some(e.uid.clone()).filter(|u| !u.is_empty()), mine: false }
        })
        .collect();
    v.sort_by(|a, b| a.ev.start.cmp(&b.ev.start));
    v
}

// ---------- account + sync ----------
fn window() -> (DateTime<Utc>, DateTime<Utc>) {
    let n = Utc::now();
    (n - Duration::days(30), n + Duration::days(180))
}
fn state(etag: &Option<String>, lm: &Option<String>) -> String {
    json!({"etag": etag, "lm": lm}).to_string()
}
pub async fn ics_add(c: &Arc<Core>, url: &str, label: &str, color: &str) -> R<Account> {
    let u = norm_url(c, url)?;
    let Got::Body { text, etag, lm } = fetch(c, &u, None).await? else { return fail("The calendar link returned nothing") };
    let p = parse_ics(&text, tz_for(c))?;
    let label = Some(label.trim()).filter(|l| !l.is_empty()).map(String::from).or(p.name.clone()).unwrap_or_else(|| "Calendar link".into());
    let n: usize = c.db(|d| Ok(d.query_row("SELECT count(*) FROM accounts", [], |r| r.get(0))?))?;
    let color = if color.len() == 7 && color.starts_with('#') { color.to_string() } else { COLORS[n % COLORS.len()].to_string() };
    let id = uuid::Uuid::new_v4().to_string();
    let suffix: String = (0..6).map(|_| rand::thread_rng().gen_range(b'a'..=b'z') as char).collect();
    let email = format!("{label}-{suffix}");
    c.secrets.set(&format!("icsurl:{id}"), u.as_str())?;
    let r = (|| -> R<()> {
        c.db(|d| Ok(d.execute("INSERT INTO accounts(id,provider,email,label,color) VALUES(?,'ics',?,?,?)", params![id, email, label, color])?))?;
        upsert_calendars(c, &id, &[CalMeta { id: ID.into(), name: label.clone(), pcolor: None, editable: false, visible: true, primary: true }])?;
        let (wf, wt) = window();
        replace_events(c, &id, ID, &events(&p, &id, wf, wt))?;
        cal_done(c, &id, ID, Some(&state(&etag, &lm)), true, None);
        c.db(|d| Ok(d.execute("UPDATE accounts SET cal_last_sync=? WHERE id=?", params![now_iso(), id])?))?;
        Ok(())
    })();
    if let Err(e) = r {
        c.secrets.del(&format!("icsurl:{id}"));
        let _ = c.db(|d| Ok(d.execute("DELETE FROM calendars WHERE account_id=?", [&id])?));
        let _ = c.db(|d| Ok(d.execute("DELETE FROM events WHERE account_id=?", [&id])?));
        let _ = c.db(|d| Ok(d.execute("DELETE FROM accounts WHERE id=?", [&id])?));
        return Err(e);
    }
    c.emit("accounts-changed", json!({}));
    c.emit("cal-changed", json!({}));
    account(c, &id)
}
pub async fn sync(c: &Arc<Core>, acct: &str) -> R<()> {
    let Some(raw) = c.secrets.get(&format!("icsurl:{acct}")) else { return fail("The calendar link is missing from this computer. Remove it and add it again.") };
    let u = norm_url(c, &raw)?;
    let cal = calendar(c, acct, ID)?;
    // conditional requests only while the cached expansion is fresh (the window rolls forward)
    let fresh = cal.last_full.as_deref().and_then(parse_ts).map(|t| Utc::now() - t < Duration::hours(12)).unwrap_or(false);
    let old: Value = cal.sync.as_deref().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    let cond = fresh.then(|| (old["etag"].as_str().map(String::from), old["lm"].as_str().map(String::from)));
    match fetch(c, &u, cond).await? {
        Got::Same => cal_done(c, acct, ID, cal.sync.as_deref(), false, None),
        Got::Body { text, etag, lm } => {
            let p = parse_ics(&text, tz_for(c))?;
            let (wf, wt) = window();
            replace_events(c, acct, ID, &events(&p, acct, wf, wt))?;
            cal_done(c, acct, ID, Some(&state(&etag, &lm)), true, None);
        }
    }
    Ok(())
}
#[cfg(test)]
pub fn expand_text(text: &str, tz: Tz, wf: DateTime<Utc>, wt: DateTime<Utc>) -> R<Vec<Row>> {
    Ok(events(&parse_ics(text, tz)?, "t", wf, wt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn t(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }
    fn cal(body: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Home\r\n{body}END:VCALENDAR\r\n")
    }
    const SERIES: &str = "BEGIN:VEVENT\r\nUID:s1@x\r\nDTSTART;TZID=Europe/Dublin:20300304T090000\r\nDTEND;TZID=Europe/Dublin:20300304T100000\r\nRRULE:FREQ=WEEKLY;COUNT=9\r\nEXDATE;TZID=Europe/Dublin:20300318T090000\r\nSUMMARY:Stand\\, up\r\nLOCATION:Room 1\r\nBEGIN:VALARM\r\nTRIGGER:-PT15M\r\nACTION:DISPLAY\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:s1@x\r\nRECURRENCE-ID;TZID=Europe/Dublin:20300325T090000\r\nDTSTART;TZID=Europe/Dublin:20300325T110000\r\nDTEND;TZID=Europe/Dublin:20300325T120000\r\nSUMMARY:Stand-up moved\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:s1@x\r\nRECURRENCE-ID;TZID=Europe/Dublin:20300401T090000\r\nDTSTART;TZID=Europe/Dublin:20300401T090000\r\nSTATUS:CANCELLED\r\nSUMMARY:gone\r\nEND:VEVENT\r\n";

    #[test]
    fn recurrence_exdate_exceptions_and_dst() {
        let r = expand_text(&cal(SERIES), chrono_tz::Europe::Dublin, t("2030-03-01T00:00:00Z"), t("2030-05-30T00:00:00Z")).unwrap();
        let starts: Vec<&str> = r.iter().map(|x| x.ev.start.as_str()).collect();
        // Dublin 09:00 = 09:00Z until DST starts on 31 March 2030, then 08:00Z; 18 Mar excluded, 25 Mar moved to 11:00, 1 Apr cancelled
        assert_eq!(starts, ["2030-03-04T09:00:00.000Z", "2030-03-11T09:00:00.000Z", "2030-03-25T11:00:00.000Z", "2030-04-08T08:00:00.000Z", "2030-04-15T08:00:00.000Z", "2030-04-22T08:00:00.000Z", "2030-04-29T08:00:00.000Z"]);
        assert_eq!((r[0].ev.title.as_str(), r[0].ev.reminder_mins, r[0].ev.editable, r[0].ev.recurring), ("Stand, up", Some(15), false, true));
        assert_eq!(r[2].ev.title, "Stand-up moved");
        assert_eq!(r[0].uid.as_deref(), Some("s1@x"));
        assert_eq!(r.iter().map(|x| x.ev.id.clone().unwrap()).collect::<HashSet<_>>().len(), r.len());
        // window clips
        assert_eq!(expand_text(&cal(SERIES), chrono_tz::UTC, t("2030-04-20T00:00:00Z"), t("2030-04-24T00:00:00Z")).unwrap().len(), 1);
    }
    #[test]
    fn all_day_monthly_yearly_until() {
        let body = "BEGIN:VEVENT\r\nUID:a\r\nDTSTART;VALUE=DATE:20300201\r\nDTEND;VALUE=DATE:20300203\r\nSUMMARY:Trip\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nDTSTART:20300125T180000Z\r\nDTEND:20300125T190000Z\r\nRRULE:FREQ=MONTHLY;BYDAY=-1FR\r\nSUMMARY:Last Friday\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:c\r\nDTSTART;VALUE=DATE:20300315\r\nRRULE:FREQ=YEARLY\r\nSUMMARY:Birthday\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:d\r\nDTSTART:20300101T100000Z\r\nRRULE:FREQ=DAILY;UNTIL=20300103T235959Z\r\nSUMMARY:Short\r\nEND:VEVENT\r\n";
        let r = expand_text(&cal(body), chrono_tz::UTC, t("2030-01-01T00:00:00Z"), t("2032-04-01T00:00:00Z")).unwrap();
        let by = |n: &str| r.iter().filter(|x| x.ev.title == n).map(|x| x.ev.start.clone()).collect::<Vec<_>>();
        let trip = r.iter().find(|x| x.ev.title == "Trip").unwrap();
        assert_eq!((trip.ev.all_day, trip.ev.start.as_str(), trip.ev.end.as_str(), trip.ev.tz.clone()), (true, "2030-02-01", "2030-02-03", None));
        assert_eq!(&by("Last Friday")[..3], ["2030-01-25T18:00:00.000Z", "2030-02-22T18:00:00.000Z", "2030-03-29T18:00:00.000Z"]);
        assert_eq!(by("Birthday"), ["2030-03-15", "2031-03-15", "2032-03-15"]);
        assert_eq!(by("Short").len(), 3);
        assert_eq!(r.iter().find(|x| x.ev.title == "Birthday").unwrap().ev.end, "2030-03-16");
    }
    #[test]
    fn windows_zone_names_folding_and_join_links() {
        let body = "BEGIN:VEVENT\r\nUID:w\r\nDTSTART;TZID=\"W. Europe Standard Time\":20300110T100000\r\nDTEND;TZID=\"W. Europe Standard Time\":20300110T110000\r\nSUMMARY:Long\r\n title folded\r\nDESCRIPTION:Join https://teams.microsoft.com/l/meetup-join/xyz\\nbye\r\nEND:VEVENT\r\n";
        let r = expand_text(&cal(body), chrono_tz::UTC, t("2030-01-01T00:00:00Z"), t("2030-02-01T00:00:00Z")).unwrap();
        assert_eq!((r[0].ev.start.as_str(), r[0].ev.title.as_str(), r[0].ev.join_kind.as_deref()), ("2030-01-10T09:00:00.000Z", "Longtitle folded", Some("teams")));
        assert!(parse_ics("hello", chrono_tz::UTC).is_err());
    }
    #[tokio::test]
    async fn url_rules() {
        let d = tempfile::tempdir().unwrap();
        let strict = Core::new(d.path().to_path_buf(), Box::new(|_, _| {}), Box::new(|_, _| {})).unwrap();
        for bad in ["http://example.com/a.ics", "https://127.0.0.1/a", "https://[::1]/a", "https://10.1.2.3/a", "https://192.168.0.5/a", "https://169.254.169.254/", "https://localhost/a", "https://printer.local/a", "file:///etc/passwd", "ftp://x.com/a", "https://[::ffff:127.0.0.1]/"] {
            assert!(norm_url(&strict, bad).is_err(), "{bad}");
        }
        assert_eq!(norm_url(&strict, "webcal://p01-caldav.icloud.com/published/2/abc").unwrap().as_str(), "https://p01-caldav.icloud.com/published/2/abc");
        assert!(check_resolved(&strict, &norm_url(&strict, "https://127.0.0.1.nip.invalid/").unwrap_or_else(|_| reqwest::Url::parse("https://x.invalid/").unwrap())).await.is_err());
    }
    #[tokio::test]
    async fn add_sync_etag_secret_and_limits() {
        let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let h2 = hits.clone();
        let day = (Utc::now() + Duration::days(3)).format("%Y%m%d").to_string();
        let ics = cal(&format!("BEGIN:VEVENT\r\nUID:z1\r\nDTSTART;VALUE=DATE:{day}\r\nSUMMARY:Soon\r\nEND:VEVENT\r\n"));
        let srv = Srv::start(move |r| {
            if r.contains("/secret-token-123/big") {
                return (200, "x".repeat(11 * 1024 * 1024));
            }
            if r.contains("/secret-token-123/redir") {
                return (302, "@@Location: file:///etc/passwd\n\n".into());
            }
            if r.contains("/secret-token-123/dead") {
                return (500, "{}".into());
            }
            if r.to_lowercase().contains("if-none-match: \"v1\"") {
                h2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                return (304, "".into());
            }
            (200, format!("@@ETag: \"v1\"\n\n{ics}"))
        })
        .await;
        let (c, _d, _) = test_core_ep(Endpoints::default());
        let url = format!("webcal://{}/secret-token-123/cal.ics", srv.base.trim_start_matches("http://"));
        let url = url.replace("webcal://", "http://"); // local fake is plain http; real links must be https (see url_rules)
        let a = ics_add(&c, &url, "Family", "#ff00ff").await.unwrap();
        assert_eq!((a.provider.as_str(), a.label.as_str(), a.color.as_str()), ("ics", "Family", "#ff00ff"));
        assert!(a.email.starts_with("Family-") && !a.email.contains("secret"));
        assert!(c.secrets.get(&format!("icsurl:{}", a.id)).unwrap().contains("secret-token-123"));
        let dump: String = c.db(|d| {
            let mut s = d.prepare("SELECT group_concat(email||label||ifnull(error,'')||ifnull(cal_error,''),'|') FROM accounts")?;
            let mut out: String = s.query_row([], |r| r.get::<_, String>(0))?;
            for q in ["SELECT group_concat(name||ifnull(sync,'')||ifnull(error,''),'|') FROM calendars", "SELECT group_concat(data,'|') FROM events"] {
                out += &d.prepare(q)?.query_row([], |r| r.get::<_, Option<String>>(0))?.unwrap_or_default();
            }
            Ok(out)
        })
        .unwrap();
        assert!(!dump.contains("secret-token-123") && !dump.contains("127.0.0.1"), "{dump}");
        assert_eq!(cal_list(&c, &(Utc::now()).to_rfc3339(), &(Utc::now() + Duration::days(10)).to_rfc3339()).unwrap().len(), 1);
        // fresh cache: conditional request, 304 keeps the cache
        crate::cal::refresh(&c, Some(&a.id)).await.unwrap();
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(cal_list(&c, &(Utc::now()).to_rfc3339(), &(Utc::now() + Duration::days(10)).to_rfc3339()).unwrap().len(), 1);
        // limits and failures never echo the link
        for (path, needle) in [("big", "10 MB"), ("redir", "https"), ("dead", "error 500")] {
            let e = ics_add(&c, &format!("{}/secret-token-123/{path}", srv.base), "x", "").await.unwrap_err();
            assert!(e.msg.contains(needle) && !e.msg.contains("secret-token-123") && !e.msg.contains("127.0.0.1"), "{path}: {}", e.msg);
        }
        // read-only
        let ev = cal_list(&c, &Utc::now().to_rfc3339(), &(Utc::now() + Duration::days(10)).to_rfc3339()).unwrap().remove(0);
        assert!(!ev.editable);
        let mut e2 = ev.clone();
        e2.title = "n".into();
        assert!(crate::cal::save(&c, e2, None).await.unwrap_err().msg.contains("read-only"));
        assert!(crate::cal::delete(&c, &a.id, "ics", ev.id.as_deref().unwrap(), None).await.is_err());
    }
}
