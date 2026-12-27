//! Two-way Google Tasks sync: pure planner (`plan`) + applier over a `TasksApi`.
use crate::core::*;
use crate::google::{gcall, parse_ts_opt};
use chrono::{DateTime, Duration, Local, NaiveDate, Utc};
use reqwest::Method;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Base {
    pub local_updated: String,
    pub remote_updated: String,
}
#[derive(Clone, Debug)]
pub struct L {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub due: Option<NaiveDate>,
    pub done: bool,
    pub updated: DateTime<Utc>,
    pub updated_s: String,
    pub deleted: bool,
    pub gid: Option<String>,
    pub base: Option<Base>,
}
#[derive(Clone, Debug)]
pub struct Rm {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub due: Option<NaiveDate>,
    pub done: bool,
    pub completed: Option<String>,
    pub updated: DateTime<Utc>,
    pub updated_s: String,
    pub deleted: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Link { item: String, gid: String },
    Unlink { item: String },
    Base { item: String, local_updated: String, remote_updated: String },
    PullUpdate { item: String, gid: String },
    LocalDelete { item: String },
    LocalCreate { gid: String },
    PushInsert { item: String },
    PushUpdate { item: String, gid: String },
    PushDelete { item: String, gid: String },
}

pub fn same_content(l: &L, r: &Rm) -> bool {
    l.title.trim() == r.title.trim() && l.notes.trim() == r.notes.trim() && l.done == r.done && l.due == r.due
}
pub fn plan(locals: &[L], remotes: &[Rm]) -> Vec<Act> {
    let mut acts = vec![];
    let rmap: HashMap<&str, &Rm> = remotes.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut gids: HashMap<String, Option<String>> = locals.iter().map(|l| (l.id.clone(), l.gid.clone())).collect();
    let linked: HashSet<&str> = locals.iter().filter_map(|l| l.gid.as_deref()).collect();
    let mut taken: HashSet<String> = HashSet::new();
    // adopt identical unlinked pairs instead of duplicating
    for l in locals.iter().filter(|l| l.gid.is_none() && !l.deleted && !l.done) {
        if let Some(r) = remotes.iter().find(|r| !r.deleted && !r.done && !linked.contains(r.id.as_str()) && !taken.contains(&r.id) && r.title.trim() == l.title.trim() && r.due == l.due) {
            taken.insert(r.id.clone());
            gids.insert(l.id.clone(), Some(r.id.clone()));
            acts.push(Act::Link { item: l.id.clone(), gid: r.id.clone() });
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    for l in locals {
        let item = l.id.clone();
        let Some(gid) = gids[&l.id].clone() else {
            if !l.deleted && !l.done {
                acts.push(Act::PushInsert { item });
            }
            continue;
        };
        seen.insert(gid.clone());
        let r = rmap.get(gid.as_str()).filter(|r| !r.deleted);
        let lc = l.base.as_ref().map(|b| b.local_updated != l.updated_s).unwrap_or(true);
        if l.deleted {
            acts.push(if r.is_some() { Act::PushDelete { item, gid } } else { Act::Unlink { item } });
            continue;
        }
        let Some(r) = r else {
            // remote deleted: propagate unless we edited since the last sync
            let edited = l.base.as_ref().map(|b| b.local_updated != l.updated_s).unwrap_or(false);
            acts.push(if edited && !l.done { Act::Unlink { item: item.clone() } } else { Act::LocalDelete { item } });
            if let Some(Act::Unlink { item }) = acts.last().cloned() {
                acts.push(Act::PushInsert { item });
            }
            continue;
        };
        let rc = l.base.as_ref().map(|b| b.remote_updated != r.updated_s).unwrap_or(true);
        if same_content(l, r) {
            if lc || rc {
                acts.push(Act::Base { item, local_updated: l.updated_s.clone(), remote_updated: r.updated_s.clone() });
            }
            continue;
        }
        match (lc, rc) {
            (true, false) => acts.push(Act::PushUpdate { item, gid }),
            (false, true) => acts.push(Act::PullUpdate { item, gid }),
            (true, true) => acts.push(if l.updated >= r.updated { Act::PushUpdate { item, gid } } else { Act::PullUpdate { item, gid } }),
            _ => {}
        }
    }
    for r in remotes.iter().filter(|r| !r.deleted && !r.done && !seen.contains(&r.id) && !linked.contains(r.id.as_str()) && !taken.contains(&r.id)) {
        acts.push(Act::LocalCreate { gid: r.id.clone() });
    }
    acts
}
/// Google due is date-only: keep the local time when the date is unchanged.
pub fn merge_due(local_due: Option<&str>, has_time: bool, remote: Option<NaiveDate>) -> (Option<String>, bool) {
    let Some(rd) = remote else { return (None, false) };
    if let Some(ld) = local_due {
        if local_date(ld, has_time) == Some(rd) {
            return (Some(ld.into()), has_time);
        }
    }
    (Some(rd.format("%Y-%m-%d").to_string()), false)
}
pub fn local_date(due: &str, has_time: bool) -> Option<NaiveDate> {
    if has_time {
        parse_ts(due).map(|d| d.with_timezone(&Local).date_naive())
    } else {
        NaiveDate::parse_from_str(due.get(..10)?, "%Y-%m-%d").ok()
    }
}

// ---- conversion ----
fn str_of(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}
pub fn l_from_item(it: &Item, base: Option<Base>, acct: &str) -> Option<L> {
    let g = &it.data["gtask"];
    let gid = match g["account"].as_str() {
        Some(a) if a == acct => g["id"].as_str().map(String::from),
        Some(_) => return None,
        None => None,
    };
    let ht = it.data["hasTime"].as_bool().unwrap_or(false);
    Some(L {
        id: it.id.clone(),
        title: str_of(&it.data, "title"),
        notes: str_of(&it.data, "notes"),
        due: it.data["due"].as_str().and_then(|d| local_date(d, ht)),
        done: it.data["done"].as_bool().unwrap_or(false),
        updated: parse_ts(&it.updated_at)?,
        updated_s: it.updated_at.clone(),
        deleted: it.deleted_at.is_some(),
        gid,
        base,
    })
}
pub fn rm_from_json(v: &Value) -> Option<Rm> {
    Some(Rm {
        id: v["id"].as_str()?.into(),
        title: str_of(v, "title"),
        notes: str_of(v, "notes"),
        due: v["due"].as_str().and_then(|d| NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok()),
        done: v["status"] == "completed",
        completed: v["completed"].as_str().map(String::from),
        updated_s: str_of(v, "updated"),
        updated: parse_ts_opt(v["updated"].as_str())?,
        deleted: v["deleted"].as_bool().unwrap_or(false),
    })
}
fn push_body(l: &L) -> Value {
    json!({"title": l.title, "notes": l.notes, "due": l.due.map(|d| format!("{}T00:00:00.000Z", d.format("%Y-%m-%d"))), "status": if l.done {"completed"} else {"needsAction"}, "completed": if l.done { json!(now_iso()) } else { Value::Null }})
}

pub trait TasksApi {
    async fn list(&self) -> R<Vec<Value>>;
    async fn insert(&self, body: &Value) -> R<Value>;
    async fn patch(&self, id: &str, body: &Value) -> R<Value>;
    async fn delete(&self, id: &str) -> R<()>;
    async fn ev_insert(&self, body: &Value) -> R<String>;
    async fn ev_patch(&self, id: &str, body: &Value) -> R<()>;
    async fn ev_delete(&self, id: &str) -> R<()>;
}
pub struct GApi<'a> {
    pub c: &'a Core,
    pub acct: String,
}
fn gone(e: AppErr) -> R<()> {
    if e.status == 404 || e.status == 410 {
        Ok(())
    } else {
        Err(e)
    }
}
impl TasksApi for GApi<'_> {
    async fn list(&self) -> R<Vec<Value>> {
        let mut out = vec![];
        let mut page: Option<String> = None;
        for _ in 0..50 {
            let mut q = vec![("showCompleted", "true".to_string()), ("showHidden", "true".into()), ("showDeleted", "true".into()), ("maxResults", "100".into())];
            if let Some(p) = &page {
                q.push(("pageToken", p.clone()));
            }
            let v = gcall(self.c, &self.acct, Method::GET, &format!("{}/lists/@default/tasks", self.c.ep.tasks), &q, None).await?;
            out.extend(v["items"].as_array().cloned().unwrap_or_default());
            match v["nextPageToken"].as_str() {
                Some(t) => page = Some(t.into()),
                None => break,
            }
        }
        Ok(out)
    }
    async fn insert(&self, b: &Value) -> R<Value> {
        gcall(self.c, &self.acct, Method::POST, &format!("{}/lists/@default/tasks", self.c.ep.tasks), &[], Some(b)).await
    }
    async fn patch(&self, id: &str, b: &Value) -> R<Value> {
        gcall(self.c, &self.acct, Method::PATCH, &format!("{}/lists/@default/tasks/{}", self.c.ep.tasks, enc(id)), &[], Some(b)).await
    }
    async fn delete(&self, id: &str) -> R<()> {
        match gcall(self.c, &self.acct, Method::DELETE, &format!("{}/lists/@default/tasks/{}", self.c.ep.tasks, enc(id)), &[], None).await {
            Ok(_) => Ok(()),
            Err(e) => gone(e),
        }
    }
    async fn ev_insert(&self, b: &Value) -> R<String> {
        let v = gcall(self.c, &self.acct, Method::POST, &format!("{}/calendars/primary/events", self.c.ep.cal), &[], Some(b)).await?;
        v["id"].as_str().map(String::from).ok_or_else(|| AppErr::from("Calendar returned no event id"))
    }
    async fn ev_patch(&self, id: &str, b: &Value) -> R<()> {
        gcall(self.c, &self.acct, Method::PATCH, &format!("{}/calendars/primary/events/{}", self.c.ep.cal, enc(id)), &[], Some(b)).await.map(|_| ())
    }
    async fn ev_delete(&self, id: &str) -> R<()> {
        match gcall(self.c, &self.acct, Method::DELETE, &format!("{}/calendars/primary/events/{}", self.c.ep.cal, enc(id)), &[], None).await {
            Ok(_) => Ok(()),
            Err(e) => gone(e),
        }
    }
}

// ---- local db helpers ----
fn load(c: &Core, acct: &str) -> R<Vec<(Item, L)>> {
    c.db(|d| {
        let items = crate::items::list_all_tasks(d)?;
        let mut out = vec![];
        for it in items {
            let base = d
                .query_row("SELECT local_updated,remote_updated FROM gsync WHERE item_id=?", [&it.id], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?)))
                .ok()
                .and_then(|(a, b)| Some(Base { local_updated: a?, remote_updated: b? }));
            if let Some(l) = l_from_item(&it, base, acct) {
                out.push((it, l));
            }
        }
        Ok(out)
    })
}
fn set_base(c: &Core, item: &str, lu: &str, ru: &str) -> R<()> {
    c.db(|d| {
        d.execute("INSERT INTO gsync(item_id,local_updated,remote_updated) VALUES(?,?,?) ON CONFLICT(item_id) DO UPDATE SET local_updated=excluded.local_updated,remote_updated=excluded.remote_updated", params![item, lu, ru])?;
        Ok(())
    })
}
/// Silent data patch: keeps updated_at (so it is not seen as a user edit) but marks dirty so other devices learn the link.
fn patch_data(c: &Core, item: &str, f: impl FnOnce(&mut Value)) -> R<()> {
    c.db(|d| {
        let Some(mut it) = crate::items::get(d, item)? else { return Ok(()) };
        f(&mut it.data);
        d.execute("UPDATE items SET data=?,dirty=1 WHERE id=?", params![it.data.to_string(), item])?;
        Ok(())
    })
}
fn link(acct: &str, v: &Value) -> Value {
    json!({"account": acct, "id": v["id"], "updated": v["updated"]})
}
/// Re-read and only apply while the row still has the updated_at we planned on.
fn modify_if_unchanged(c: &Core, item: &str, planned: &str, f: impl FnOnce(&mut Item)) -> R<Option<Item>> {
    c.db(|d| {
        let Some(mut it) = crate::items::get(d, item)? else { return Ok(None) };
        if it.updated_at != planned {
            return Ok(None);
        }
        f(&mut it);
        it.updated_at = now_iso();
        crate::items::put(d, &it, true)?;
        Ok(Some(it))
    })
}

pub async fn run<A: TasksApi>(c: &Core, api: &A, acct: &str) -> R<bool> {
    let remotes: Vec<Rm> = api.list().await?.iter().filter_map(rm_from_json).collect();
    let rraw: HashMap<String, Rm> = remotes.iter().map(|r| (r.id.clone(), r.clone())).collect();
    let loaded = load(c, acct)?;
    let by_id: HashMap<String, (Item, L)> = loaded.iter().map(|(i, l)| (i.id.clone(), (i.clone(), l.clone()))).collect();
    let acts = plan(&loaded.iter().map(|(_, l)| l.clone()).collect::<Vec<_>>(), &remotes);
    let mut changed = false;
    let mut first_err: Option<AppErr> = None;
    let note = |e: AppErr, fe: &mut Option<AppErr>| {
        fe.get_or_insert(e);
    };
    for a in acts {
        let r: R<()> = async {
            match a {
                Act::Link { item, gid } => {
                    let r = &rraw[&gid];
                    patch_data(c, &item, |d| d["gtask"] = json!({"account": acct, "id": gid, "updated": r.updated_s}))?;
                }
                Act::Unlink { item } => {
                    patch_data(c, &item, |d| d["gtask"] = Value::Null)?;
                    c.db(|d| Ok(d.execute("UPDATE gsync SET local_updated=NULL,remote_updated=NULL WHERE item_id=?", [&item])?))?;
                }
                Act::Base { item, local_updated, remote_updated } => set_base(c, &item, &local_updated, &remote_updated)?,
                Act::LocalDelete { item } => {
                    let (_, l) = &by_id[&item];
                    if modify_if_unchanged(c, &item, &l.updated_s, |it| it.deleted_at = Some(now_iso()))?.is_some() {
                        changed = true;
                    }
                }
                Act::LocalCreate { gid } => {
                    let r = &rraw[&gid];
                    let mut data = json!({"title": r.title, "notes": r.notes, "due": Value::Null, "hasTime": false, "priority": "M", "done": false, "gtask": {"account": acct, "id": gid, "updated": r.updated_s}});
                    if let (Some(due), _) = merge_due(None, false, r.due) {
                        data["due"] = json!(due);
                    }
                    let it = Item { id: uuid::Uuid::new_v4().to_string(), kind: "task".into(), data, updated_at: now_iso(), deleted_at: None };
                    c.db(|d| crate::items::put(d, &it, true))?;
                    set_base(c, &it.id, &it.updated_at, &r.updated_s)?;
                    changed = true;
                }
                Act::PullUpdate { item, gid } => {
                    let (it0, l) = &by_id[&item];
                    let r = &rraw[&gid];
                    let ht = it0.data["hasTime"].as_bool().unwrap_or(false);
                    let (due, ht2) = merge_due(it0.data["due"].as_str(), ht, r.due);
                    if let Some(n) = modify_if_unchanged(c, &item, &l.updated_s, |it| {
                        it.data["title"] = json!(r.title);
                        it.data["notes"] = json!(r.notes);
                        it.data["due"] = json!(due);
                        it.data["hasTime"] = json!(ht2);
                        if it.data["done"].as_bool().unwrap_or(false) != r.done {
                            it.data["done"] = json!(r.done);
                            it.data["doneAt"] = if r.done { json!(r.completed.clone().unwrap_or_else(now_iso)) } else { Value::Null };
                        }
                    })? {
                        set_base(c, &item, &n.updated_at, &r.updated_s)?;
                        changed = true;
                    }
                }
                Act::PushInsert { item } => {
                    let (_, l) = &by_id[&item];
                    let v = api.insert(&push_body(l)).await?;
                    patch_data(c, &item, |d| d["gtask"] = link(acct, &v))?;
                    set_base(c, &item, &l.updated_s, v["updated"].as_str().unwrap_or(""))?;
                }
                Act::PushUpdate { item, gid } => {
                    let (_, l) = &by_id[&item];
                    let v = api.patch(&gid, &push_body(l)).await?;
                    set_base(c, &item, &l.updated_s, v["updated"].as_str().unwrap_or(""))?;
                }
                Act::PushDelete { item, gid } => {
                    api.delete(&gid).await?;
                    patch_data(c, &item, |d| d["gtask"] = Value::Null)?;
                }
            }
            Ok(())
        }
        .await;
        if let Err(e) = r {
            note(e, &mut first_err);
        }
    }
    match events_pass(c, api, acct).await {
        Ok(ch) => changed |= ch,
        Err(e) => note(e, &mut first_err),
    }
    first_err.map_or(Ok(changed), Err)
}

/// Timed tasks get a Calendar event with a popup reminder at 0 min.
async fn events_pass<A: TasksApi>(c: &Core, api: &A, acct: &str) -> R<bool> {
    let tasks = c.db(crate::items::list_all_tasks)?;
    let now = Utc::now();
    let mut first_err = None;
    for it in tasks {
        let d = &it.data;
        let gev = d["gevent"]["id"].as_str().map(String::from);
        let gev_acct = d["gevent"]["account"].as_str().map(String::from);
        let due = d["due"].as_str().unwrap_or("");
        let due_t = parse_ts(due);
        let want = it.deleted_at.is_none() && !d["done"].as_bool().unwrap_or(false) && d["hasTime"].as_bool().unwrap_or(false) && due_t.map(|t| t > now - Duration::days(1)).unwrap_or(false);
        if gev.is_none() && !want {
            continue;
        }
        if let (Some(ga), Some(_)) = (&gev_acct, &gev) {
            if ga != acct {
                continue; // belongs to another account's session; leave untouched
            }
        }
        let sig = format!("{}|{}", d["title"].as_str().unwrap_or(""), due);
        let old_sig: Option<String> = c.db(|x| Ok(x.query_row("SELECT ev_sig FROM gsync WHERE item_id=?", [&it.id], |r| r.get(0)).ok().flatten()))?;
        let r: R<()> = async {
            let body = || {
                let s = due_t.unwrap_or(now);
                json!({"summary": d["title"], "description": d["notes"], "start": {"dateTime": s.format("%Y-%m-%dT%H:%M:%SZ").to_string()}, "end": {"dateTime": (s + Duration::minutes(30)).format("%Y-%m-%dT%H:%M:%SZ").to_string()},
                    "reminders": {"useDefault": false, "overrides": [{"method": "popup", "minutes": 0}]}, "extendedProperties": {"private": {"workdeskTask": it.id}}})
            };
            let set_sig = |s: Option<&str>| c.db(|x| Ok(x.execute("INSERT INTO gsync(item_id,ev_sig) VALUES(?,?) ON CONFLICT(item_id) DO UPDATE SET ev_sig=excluded.ev_sig", params![it.id, s])?));
            match (want, gev) {
                (true, None) => {
                    let id = api.ev_insert(&body()).await?;
                    patch_data(c, &it.id, |d| d["gevent"] = json!({"account": acct, "id": id}))?;
                    set_sig(Some(&sig))?;
                }
                (true, Some(id)) => {
                    if old_sig.as_deref() != Some(&sig) {
                        if let Err(e) = api.ev_patch(&id, &body()).await {
                            if e.status != 404 && e.status != 410 {
                                return Err(e);
                            }
                            let nid = api.ev_insert(&body()).await?;
                            patch_data(c, &it.id, |d| d["gevent"] = json!({"account": acct, "id": nid}))?;
                        }
                        set_sig(Some(&sig))?;
                    }
                }
                (false, Some(id)) => {
                    api.ev_delete(&id).await?;
                    patch_data(c, &it.id, |d| d["gevent"] = Value::Null)?;
                    set_sig(None)?;
                    c.db(|x| Ok(x.execute("DELETE FROM events WHERE account_id=? AND id=?", params![acct, id])?))?;
                }
                (false, None) => {}
            }
            Ok(())
        }
        .await;
        if let Err(e) = r {
            first_err.get_or_insert(e);
        }
    }
    first_err.map_or(Ok(false), Err)
}

pub async fn sync_account(c: &std::sync::Arc<Core>) -> R<()> {
    let _g = c.gtasks_lock.lock().await;
    let Some(acct) = c.setting_str("tasksAccount") else { return fail("Pick a Google account for Tasks in Settings first") };
    let a = crate::google::google_account(c, &acct)?;
    if a.status == "reconnect" {
        return fail("Reconnect needed");
    }
    if !crate::google::has(c, &acct, "tasks") {
        return fail("Tasks was not allowed for this Google account. Tick Tasks in Settings → Accounts and reconnect.");
    }
    let r = run(c, &GApi { c, acct: acct.clone() }, &acct).await;
    match r {
        Ok(ch) => {
            if ch {
                c.emit("items-changed", json!({"kind": "task"}));
            }
            Ok(())
        }
        Err(e) => {
            c.emit("items-changed", json!({"kind": "task"}));
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{complete, delete, get, list, save};
    use crate::testutil::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        tasks: Mutex<Vec<Value>>,
        events: Mutex<HashMap<String, Value>>,
        n: Mutex<u32>,
        last: Mutex<i64>,
        muts: Mutex<u32>,
    }
    impl Fake {
        fn tick(&self) -> String {
            let mut l = self.last.lock().unwrap();
            *l = (*l + 1).max(Utc::now().timestamp_millis());
            DateTime::from_timestamp_millis(*l).unwrap().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
        }
        fn id(&self, p: &str) -> String {
            let mut n = self.n.lock().unwrap();
            *n += 1;
            format!("{p}{n}")
        }
        fn live(&self) -> Vec<Value> {
            self.tasks.lock().unwrap().iter().filter(|t| t["deleted"] != true).cloned().collect()
        }
        fn mutations(&self) -> u32 {
            *self.muts.lock().unwrap()
        }
        fn edit(&self, id: &str, f: impl FnOnce(&mut Value)) {
            let u = self.tick();
            let mut ts = self.tasks.lock().unwrap();
            let t = ts.iter_mut().find(|t| t["id"] == id).unwrap();
            f(t);
            t["updated"] = json!(u);
        }
        fn add(&self, title: &str, due: Option<&str>) -> String {
            let id = self.id("g");
            let u = self.tick();
            self.tasks.lock().unwrap().push(json!({"id": id, "title": title, "status": "needsAction", "due": due.map(|d| format!("{d}T00:00:00.000Z")), "updated": u}));
            id
        }
    }
    impl TasksApi for Fake {
        async fn list(&self) -> R<Vec<Value>> {
            Ok(self.tasks.lock().unwrap().clone())
        }
        async fn insert(&self, b: &Value) -> R<Value> {
            *self.muts.lock().unwrap() += 1;
            let id = self.id("g");
            let mut t = b.clone();
            t["id"] = json!(id);
            t["updated"] = json!(self.tick());
            self.tasks.lock().unwrap().push(t.clone());
            Ok(t)
        }
        async fn patch(&self, id: &str, b: &Value) -> R<Value> {
            *self.muts.lock().unwrap() += 1;
            let u = self.tick();
            let mut ts = self.tasks.lock().unwrap();
            let Some(t) = ts.iter_mut().find(|t| t["id"] == id) else { return Err(http_err(404, "gone")) };
            for (k, v) in b.as_object().unwrap() {
                t[k] = v.clone();
            }
            t["updated"] = json!(u);
            Ok(t.clone())
        }
        async fn delete(&self, id: &str) -> R<()> {
            *self.muts.lock().unwrap() += 1;
            self.edit(id, |t| t["deleted"] = json!(true));
            Ok(())
        }
        async fn ev_insert(&self, b: &Value) -> R<String> {
            *self.muts.lock().unwrap() += 1;
            let id = self.id("e");
            self.events.lock().unwrap().insert(id.clone(), b.clone());
            Ok(id)
        }
        async fn ev_patch(&self, id: &str, b: &Value) -> R<()> {
            *self.muts.lock().unwrap() += 1;
            self.events.lock().unwrap().insert(id.into(), b.clone());
            Ok(())
        }
        async fn ev_delete(&self, id: &str) -> R<()> {
            *self.muts.lock().unwrap() += 1;
            self.events.lock().unwrap().remove(id);
            Ok(())
        }
    }
    fn task(c: &Core, title: &str, extra: Value) -> Item {
        let mut d = json!({"title": title, "priority": "M", "done": false});
        for (k, v) in extra.as_object().unwrap() {
            d[k] = v.clone();
        }
        save(c, "task", None, d).unwrap()
    }
    fn data(c: &Core, id: &str) -> Value {
        c.db(|d| Ok(get(d, id)?.unwrap().data)).unwrap()
    }
    fn nap() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    #[tokio::test]
    async fn local_task_pushed_once_never_duplicated() {
        let (c, _d) = test_core();
        let f = Fake::default();
        let t = task(&c, "Buy milk", json!({"due":"2030-05-01","hasTime":false}));
        assert!(!run(&c, &f, "A").await.unwrap());
        assert_eq!(f.live().len(), 1);
        assert_eq!(data(&c, &t.id)["gtask"]["id"], f.live()[0]["id"]);
        let m = f.mutations();
        for _ in 0..3 {
            run(&c, &f, "A").await.unwrap();
        }
        assert_eq!((f.live().len(), f.mutations()), (1, m), "idempotent: no repeat pushes");
    }
    #[tokio::test]
    async fn remote_tasks_imported_once_and_identical_pairs_adopted() {
        let (c, _d) = test_core();
        let f = Fake::default();
        f.add("From phone", Some("2030-06-01"));
        task(&c, "Same thing", json!({"due":"2030-07-01","hasTime":false}));
        f.add("Same thing", Some("2030-07-01"));
        assert!(run(&c, &f, "A").await.unwrap());
        run(&c, &f, "A").await.unwrap();
        let l = list(&c, "task").unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(f.live().len(), 2, "identical task adopted, not duplicated");
        let imp = l.iter().find(|i| i.data["title"] == "From phone").unwrap();
        assert_eq!((imp.data["due"].as_str(), imp.data["hasTime"].as_bool(), imp.data["done"].as_bool()), (Some("2030-06-01"), Some(false), Some(false)));
    }
    #[tokio::test]
    async fn keeps_local_time_when_date_unchanged() {
        let (c, _d) = test_core();
        let f = Fake::default();
        let t = task(&c, "Dentist", json!({"due":"2030-05-01T12:30:00.000Z","hasTime":true}));
        run(&c, &f, "A").await.unwrap();
        let gid = f.live()[0]["id"].as_str().unwrap().to_string();
        let local_day = local_date("2030-05-01T12:30:00.000Z", true).unwrap();
        assert_eq!(f.live()[0]["due"], json!(format!("{}T00:00:00.000Z", local_day.format("%Y-%m-%d"))));
        f.edit(&gid, |t| t["title"] = json!("Dentist (moved room)"));
        run(&c, &f, "A").await.unwrap();
        let d = data(&c, &t.id);
        assert_eq!((d["title"].as_str(), d["due"].as_str(), d["hasTime"].as_bool()), (Some("Dentist (moved room)"), Some("2030-05-01T12:30:00.000Z"), Some(true)));
        let next = (local_day + Duration::days(2)).format("%Y-%m-%d").to_string();
        f.edit(&gid, |t| t["due"] = json!(format!("{next}T00:00:00.000Z")));
        run(&c, &f, "A").await.unwrap();
        let d = data(&c, &t.id);
        assert_eq!((d["due"].as_str(), d["hasTime"].as_bool()), (Some(next.as_str()), Some(false)));
    }
    #[tokio::test]
    async fn last_write_wins_both_directions() {
        let (c, _d) = test_core();
        let f = Fake::default();
        let a = task(&c, "A", json!({}));
        let b = task(&c, "B", json!({}));
        run(&c, &f, "A").await.unwrap();
        let (ga, gb) = (data(&c, &a.id)["gtask"]["id"].as_str().unwrap().to_string(), data(&c, &b.id)["gtask"]["id"].as_str().unwrap().to_string());
        // A: local edit first, remote edit later -> remote wins. B: remote first, local later -> local wins.
        save(&c, "task", Some(a.id.clone()), json!({"title":"A-local","priority":"M","done":false})).unwrap();
        nap();
        f.edit(&ga, |t| t["title"] = json!("A-remote"));
        f.edit(&gb, |t| t["title"] = json!("B-remote"));
        nap();
        save(&c, "task", Some(b.id.clone()), json!({"title":"B-local","priority":"M","done":false})).unwrap();
        run(&c, &f, "A").await.unwrap();
        run(&c, &f, "A").await.unwrap();
        assert_eq!(data(&c, &a.id)["title"], "A-remote");
        assert_eq!(data(&c, &b.id)["title"], "B-local");
        let live = f.live();
        assert_eq!(live.iter().find(|t| t["id"] == gb.as_str()).unwrap()["title"], "B-local");
        let m = f.mutations();
        run(&c, &f, "A").await.unwrap();
        assert_eq!(f.mutations(), m, "no bounce back");
    }
    #[tokio::test]
    async fn deletes_and_completions_propagate() {
        let (c, _d) = test_core();
        let f = Fake::default();
        let a = task(&c, "local-deleted", json!({}));
        let b = task(&c, "remote-deleted", json!({}));
        let d = task(&c, "delete-vs-edit", json!({}));
        let e = task(&c, "local-done", json!({}));
        let g = task(&c, "remote-done", json!({}));
        run(&c, &f, "A").await.unwrap();
        let gid = |id: &str| data(&c, id)["gtask"]["id"].as_str().unwrap().to_string();
        let (ga, gb, gd, ge, gg) = (gid(&a.id), gid(&b.id), gid(&d.id), gid(&e.id), gid(&g.id));
        delete(&c, &a.id).unwrap();
        f.edit(&gb, |t| t["deleted"] = json!(true));
        f.edit(&gd, |t| t["deleted"] = json!(true));
        nap();
        save(&c, "task", Some(d.id.clone()), json!({"title":"delete-vs-edit EDITED","priority":"M","done":false,"gtask":data(&c,&d.id)["gtask"].clone()})).unwrap();
        complete(&c, &e.id, true).unwrap();
        f.edit(&gg, |t| {
            t["status"] = json!("completed");
            t["completed"] = json!(now_iso());
        });
        run(&c, &f, "A").await.unwrap();
        run(&c, &f, "A").await.unwrap();
        let rl = f.live();
        assert!(!rl.iter().any(|t| t["id"] == ga.as_str()), "local delete reached Google");
        assert_eq!(rl.iter().find(|t| t["id"] == ge.as_str()).unwrap()["status"], "completed");
        assert!(list(&c, "task").unwrap().iter().all(|i| i.id != b.id), "remote delete reached local");
        assert_eq!(data(&c, &g.id)["done"], true);
        // edited locally after remote delete: local survives and is re-created remotely (no data loss)
        assert!(list(&c, "task").unwrap().iter().any(|i| i.id == d.id));
        assert!(rl.iter().any(|t| t["title"] == "delete-vs-edit EDITED"));
        assert_eq!(rl.iter().filter(|t| t["title"] == "delete-vs-edit EDITED").count(), 1);
    }
    #[tokio::test]
    async fn timed_tasks_get_and_lose_calendar_events() {
        let (c, _d) = test_core();
        let f = Fake::default();
        let due = (Utc::now() + Duration::days(2)).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
        let t = task(&c, "Call bank", json!({"due":due,"hasTime":true}));
        let past = task(&c, "Ancient", json!({"due":"2001-01-01T10:00:00.000Z","hasTime":true}));
        run(&c, &f, "A").await.unwrap();
        assert_eq!(f.events.lock().unwrap().len(), 1);
        let ev = f.events.lock().unwrap().values().next().unwrap().clone();
        assert_eq!(ev["reminders"]["overrides"][0]["minutes"], 0);
        assert_eq!(ev["extendedProperties"]["private"]["workdeskTask"], t.id.as_str());
        assert!(data(&c, &past.id)["gevent"].is_null());
        let m = f.mutations();
        run(&c, &f, "A").await.unwrap();
        assert_eq!(f.mutations(), m);
        save(&c, "task", Some(t.id.clone()), json!({"title":"Call bank NOW","due":due,"hasTime":true,"priority":"M","done":false})).unwrap();
        run(&c, &f, "A").await.unwrap();
        assert_eq!(f.events.lock().unwrap().len(), 1);
        assert_eq!(f.events.lock().unwrap().values().next().unwrap()["summary"], "Call bank NOW");
        complete(&c, &t.id, true).unwrap();
        run(&c, &f, "A").await.unwrap();
        assert!(f.events.lock().unwrap().is_empty());
        assert!(data(&c, &t.id)["gevent"].is_null());
    }
    #[test]
    fn planner_is_pure_and_loop_safe() {
        let now = Utc::now();
        let l = |id: &str, gid: Option<&str>, title: &str, upd: i64, base: Option<(&str, &str)>| L {
            id: id.into(),
            title: title.into(),
            notes: String::new(),
            due: None,
            done: false,
            updated: now + Duration::seconds(upd),
            updated_s: format!("L{upd}"),
            deleted: false,
            gid: gid.map(String::from),
            base: base.map(|(a, b)| Base { local_updated: a.into(), remote_updated: b.into() }),
        };
        let r = |id: &str, title: &str, upd: i64| Rm { id: id.into(), title: title.into(), notes: String::new(), due: None, done: false, completed: None, updated: now + Duration::seconds(upd), updated_s: format!("R{upd}"), deleted: false };
        // in sync -> nothing
        assert!(plan(&[l("1", Some("g"), "x", 0, Some(("L0", "R0")))], &[r("g", "x", 0)]).is_empty());
        // both changed, different content: newer side wins
        assert_eq!(plan(&[l("1", Some("g"), "mine", 5, Some(("L0", "R0")))], &[r("g", "theirs", 9)]), vec![Act::PullUpdate { item: "1".into(), gid: "g".into() }]);
        assert_eq!(plan(&[l("1", Some("g"), "mine", 9, Some(("L0", "R0")))], &[r("g", "theirs", 5)]), vec![Act::PushUpdate { item: "1".into(), gid: "g".into() }]);
        // both changed but same content -> only refresh the base (no ping-pong between devices)
        assert!(matches!(plan(&[l("1", Some("g"), "same", 9, Some(("L0", "R0")))], &[r("g", "same", 5)])[..], [Act::Base { .. }]));
        // a second device without a base converges without writing
        assert!(matches!(plan(&[l("1", Some("g"), "same", 9, None)], &[r("g", "same", 5)])[..], [Act::Base { .. }]));
        assert_eq!(merge_due(Some("2030-05-01T12:00:00.000Z"), true, None), (None, false));
    }
}
