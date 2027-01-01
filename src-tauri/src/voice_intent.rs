use crate::core::*;
use crate::desktop;
use crate::extras;
use crate::items;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Intent {
    OpenTask,
    SearchTask,
    ListTasks,
    ShowOverdueTasks,
    CreateTask,
    CompleteTask,
    SnoozeTask,
    OpenWebsite,
    OpenFolder,
    OpenApplication,
    SearchFiles,
    RecentFiles,
    AnalyseFolder,
    CreateShortcut,
    ShowCalendar,
    FindCalendarEvent,
    CreateReminder,
    OpenNotes,
    CreateNote,
    OpenMail,
    OpenHome,
    OpenFiles,
    OpenWallpapers,
    OpenFocus,
    OpenSettings,
    ListMail,
    DaySummary,
    StartFocus,
    CancelAction,
}

impl Intent {
    pub fn as_str(self) -> &'static str {
        match self {
            Intent::OpenTask => "OPEN_TASK",
            Intent::SearchTask => "SEARCH_TASK",
            Intent::ListTasks => "LIST_TASKS",
            Intent::ShowOverdueTasks => "SHOW_OVERDUE_TASKS",
            Intent::CreateTask => "CREATE_TASK",
            Intent::CompleteTask => "COMPLETE_TASK",
            Intent::SnoozeTask => "SNOOZE_TASK",
            Intent::OpenWebsite => "OPEN_WEBSITE",
            Intent::OpenFolder => "OPEN_FOLDER",
            Intent::OpenApplication => "OPEN_APPLICATION",
            Intent::SearchFiles => "SEARCH_FILES",
            Intent::RecentFiles => "RECENT_FILES",
            Intent::AnalyseFolder => "ANALYSE_FOLDER",
            Intent::CreateShortcut => "CREATE_SHORTCUT",
            Intent::ShowCalendar => "SHOW_CALENDAR",
            Intent::FindCalendarEvent => "FIND_CALENDAR_EVENT",
            Intent::CreateReminder => "CREATE_REMINDER",
            Intent::OpenNotes => "OPEN_NOTES",
            Intent::CreateNote => "CREATE_NOTE",
            Intent::OpenMail => "OPEN_MAIL",
            Intent::OpenHome => "OPEN_HOME",
            Intent::OpenFiles => "OPEN_FILES",
            Intent::OpenWallpapers => "OPEN_WALLPAPERS",
            Intent::OpenFocus => "OPEN_FOCUS",
            Intent::OpenSettings => "OPEN_SETTINGS",
            Intent::ListMail => "LIST_MAIL",
            Intent::DaySummary => "DAY_SUMMARY",
            Intent::StartFocus => "START_FOCUS",
            Intent::CancelAction => "CANCEL_ACTION",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Intent::OpenTask => "Open task",
            Intent::SearchTask => "Search tasks",
            Intent::ListTasks => "List tasks",
            Intent::ShowOverdueTasks => "Show overdue tasks",
            Intent::CreateTask => "Create task",
            Intent::CompleteTask => "Complete task",
            Intent::SnoozeTask => "Snooze task",
            Intent::OpenWebsite => "Open saved website",
            Intent::OpenFolder => "Open saved folder",
            Intent::OpenApplication => "Open saved application",
            Intent::SearchFiles => "Search files on this PC",
            Intent::RecentFiles => "Recent files",
            Intent::AnalyseFolder => "Analyse folder",
            Intent::CreateShortcut => "Create desktop shortcut",
            Intent::ShowCalendar => "Show calendar",
            Intent::FindCalendarEvent => "Find calendar event",
            Intent::CreateReminder => "Create reminder",
            Intent::OpenNotes => "Open notes",
            Intent::CreateNote => "Create note",
            Intent::OpenMail => "Open Mail",
            Intent::OpenHome => "Open Home",
            Intent::OpenFiles => "Open Files",
            Intent::OpenWallpapers => "Open Wallpapers",
            Intent::OpenFocus => "Open Focus",
            Intent::OpenSettings => "Open Settings",
            Intent::ListMail => "Check mail",
            Intent::DaySummary => "Daily summary",
            Intent::StartFocus => "Start focus timer",
            Intent::CancelAction => "Cancel",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedCommand {
    pub intent: Intent,
    pub query: String,
    pub raw: String,
    pub confidence: f32,
    pub date_hint: Option<String>,
    pub time_hint: Option<String>,
    pub priority: Option<String>,
    pub snooze_minutes: Option<i64>,
    pub due_filter: Option<String>,
    pub latest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceMatch {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub target: Option<String>,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceAction {
    pub kind: String,
    pub intent: String,
    pub intent_label: String,
    pub transcript: String,
    pub message: String,
    pub spoken: String,
    pub confirm: bool,
    pub payload: Value,
    pub candidates: Vec<VoiceMatch>,
}

pub const CHECK_PROMPTS: [(&str, &str); 10] = [
    ("Open my tasks", "LIST_TASKS"),
    ("Show overdue tasks", "SHOW_OVERDUE_TASKS"),
    ("Show my calendar", "SHOW_CALENDAR"),
    ("Open my notes", "OPEN_NOTES"),
    ("Create a task to buy milk tomorrow", "CREATE_TASK"),
    ("Remind me to call home at 5 pm", "CREATE_REMINDER"),
    ("Find the task about the project outline", "SEARCH_TASK"),
    ("Mark send invoice as complete", "COMPLETE_TASK"),
    ("Create a note about packing list", "CREATE_NOTE"),
    ("Cancel that", "CANCEL_ACTION"),
];

pub fn check_prompt_matches(expected_intent: &str, transcript: &str) -> bool {
    let Some(cmd) = parse_intent(transcript) else {
        return false;
    };
    if cmd.intent.as_str() == expected_intent {
        return true;
    }
    // Allow OPEN_TASK / SEARCH_TASK equivalence for task lookup prompts
    matches!(
        (expected_intent, cmd.intent),
        ("SEARCH_TASK", Intent::OpenTask) | ("OPEN_TASK", Intent::SearchTask)
    )
}

pub fn clean_transcript(raw: &str) -> String {
    let s = raw
        .replace(['\n', '\r', '\t'], " ")
        .trim()
        .trim_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '"' | '\''))
        .trim()
        .to_string();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const STOP_WORDS: &[&str] = &[
    "a", "an", "the", "my", "me", "to", "for", "of", "on", "in", "at", "about", "that", "this",
    "please", "can", "you", "could", "would", "i", "is", "are", "was", "were", "with", "called",
    "named", "titled", "task", "tasks", "note", "notes", "created", "which", "where", "show",
    "find", "open", "bring", "up", "get", "see", "view", "pull", "go",
];

fn content_tokens(s: &str) -> Vec<String> {
    norm(s)
        .split_whitespace()
        .filter(|w| !w.is_empty() && !STOP_WORDS.contains(w))
        .map(String::from)
        .collect()
}

fn all_tokens(s: &str) -> Vec<String> {
    norm(s)
        .split_whitespace()
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

fn levenshtein(a: &str, b: &str) -> usize {
    let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if ac.is_empty() {
        return bc.len();
    }
    if bc.is_empty() {
        return ac.len();
    }
    let mut prev: Vec<usize> = (0..=bc.len()).collect();
    let mut curr = vec![0; bc.len() + 1];
    for (i, ca) in ac.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in bc.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bc.len()]
}

fn token_sim(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    if a.len() >= 3 && b.len() >= 3 && (b.contains(a) || a.contains(b)) {
        return 0.85;
    }
    let max_len = a.chars().count().max(b.chars().count());
    if max_len == 0 {
        return 0.0;
    }
    let d = levenshtein(a, b);
    let sim = 1.0 - (d as f32 / max_len as f32);
    if sim >= 0.65 { sim } else { 0.0 }
}

pub fn score_text_match(query: &str, title: &str, body: &str) -> f32 {
    let qn = norm(query);
    let tn = norm(title);
    if qn.is_empty() || tn.is_empty() {
        return 0.0;
    }
    if tn == qn {
        return 1.0;
    }
    let qt = content_tokens(query);
    let qt = if qt.is_empty() { all_tokens(query) } else { qt };
    if qt.is_empty() {
        return 0.0;
    }
    let tt = all_tokens(title);
    let bt = all_tokens(body);
    let mut sum = 0.0f32;
    let mut hits = 0usize;
    for q in &qt {
        let best_t = tt.iter().map(|t| token_sim(q, t)).fold(0.0f32, f32::max);
        let best_b = bt.iter().map(|t| token_sim(q, t) * 0.65).fold(0.0f32, f32::max);
        let best = best_t.max(best_b);
        if best > 0.0 {
            hits += 1;
        }
        sum += best;
    }
    if hits == 0 {
        return 0.0;
    }
    let mut score = (sum / qt.len() as f32) * 0.88;
    if tn.contains(&qn) {
        score = (score + 0.22).min(0.99);
    } else if hits == qt.len() {
        score = (score + 0.08).min(0.96);
    }
    // Slight penalty for very long titles with extra unrelated words
    let coverage = hits as f32 / tt.len().max(1) as f32;
    (score + coverage * 0.06).min(0.99)
}

pub fn parse_choice(raw: &str) -> Option<usize> {
    let n = norm(raw);
    match n.as_str() {
        "one" | "1" | "first" | "the first" | "first one" | "number one" | "number 1" | "option one" | "option 1" => Some(0),
        "two" | "2" | "second" | "the second" | "second one" | "number two" | "number 2" | "option two" | "option 2" => Some(1),
        "three" | "3" | "third" | "the third" | "third one" | "number three" | "number 3" | "option three" | "option 3" => Some(2),
        _ => None,
    }
}

pub fn check_blocked(raw: &str) -> Option<&'static str> {
    let l = norm(raw);
    let words = format!(" {l} ");
    let blocked_phrases = [
        ("delete file", "Voice commands cannot delete files."),
        ("delete my file", "Voice commands cannot delete files."),
        ("remove file", "Voice commands cannot delete files."),
        ("erase file", "Voice commands cannot delete files."),
        ("delete folder", "Voice commands cannot delete folders."),
        ("remove folder", "Voice commands cannot delete folders."),
        ("delete everything", "Voice commands cannot delete records in bulk."),
        ("delete all ", "Voice commands cannot delete records in bulk."),
        ("send email", "Voice commands cannot send emails."),
        ("send an email", "Voice commands cannot send emails."),
        ("send mail", "Voice commands cannot send emails."),
        ("reply to email", "Voice commands cannot send emails."),
        ("forward email", "Voice commands cannot send emails."),
        ("run script", "Voice commands cannot execute scripts."),
        ("execute script", "Voice commands cannot execute scripts."),
        ("run command", "Voice commands cannot execute shell commands."),
        ("run powershell", "Voice commands cannot execute shell commands."),
        ("powershell ", "Voice commands cannot execute shell commands."),
        ("command prompt", "Voice commands cannot execute shell commands."),
        ("terminal ", "Voice commands cannot execute shell commands."),
        ("format drive", "Voice commands cannot run destructive system actions."),
        ("format disk", "Voice commands cannot run destructive system actions."),
        ("shut down", "Voice commands cannot shut down your PC."),
        ("shutdown", "Voice commands cannot shut down your PC."),
        ("restart pc", "Voice commands cannot restart your PC."),
        ("restart computer", "Voice commands cannot restart your PC."),
    ];
    for (p, msg) in blocked_phrases {
        if words.contains(&format!(" {p}")) || l.starts_with(p) || l.contains(p) {
            return Some(msg);
        }
    }
    None
}

fn looks_like_raw_url(s: &str) -> bool {
    let l = s.to_lowercase();
    l.contains("http://")
        || l.contains("https://")
        || l.contains("javascript:")
        || l.contains("file://")
        || l.contains("ftp://")
        || l.contains("ms-settings:")
        || l.contains("data:")
        || l.contains("www.")
        || l.split_whitespace().any(|w| {
            let w = w.trim_matches(|c: char| matches!(c, '.' | ',' | '!' | '?'));
            w.contains('.') && !w.starts_with('.') && !w.ends_with('.') && {
                let ext = w.rsplit('.').next().unwrap_or("");
                matches!(ext, "com" | "org" | "net" | "io" | "in" | "co" | "uk" | "exe" | "bat" | "ps1" | "cmd" | "vbs" | "sh")
            }
        })
}

fn strip_prefix_any<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    let sl = s.to_lowercase();
    for p in prefixes {
        if sl.starts_with(p) {
            return Some(s[p.len()..].trim());
        }
    }
    None
}

fn strip_polite(s: &str) -> String {
    let mut cur = s.trim();
    loop {
        cur = cur.trim_start_matches(|c: char| matches!(c, ',' | '.' | '!' | '?' | ':' | ';' | '-' | ' '));
        if let Some(rest) = strip_prefix_any(
            cur,
            &[
                "hey hub", "ok hub", "okay hub", "hey assistant", "okay assistant", "hi hub",
                "hey computer", "computer", "please ", "can you ", "could you ", "would you ",
                "i want to ", "i need to ", "just ", "go ahead and ",
            ],
        ) {
            // Only strip bare wake phrases if followed by whitespace/punctuation (or end)
            let next_ok = rest.is_empty()
                || cur.len() == rest.len()
                || cur[cur.len() - rest.len() - 1..].starts_with([' ', ',', '.', '!', '?', ':'])
                || rest.starts_with([',', '.', '!', '?', ':']);
            if next_ok {
                cur = rest;
                continue;
            }
        }
        break;
    }
    cur.trim_start_matches(|c: char| matches!(c, ',' | '.' | '!' | '?' | ':' | ';' | '-' | ' '))
        .trim_end_matches(" please")
        .trim()
        .to_string()
}

fn extract_due_filter(s: &str) -> (String, Option<String>, bool) {
    let l = s.to_lowercase();
    let latest = l.contains("latest") || l.contains("most recent") || l.contains("newest") || l.contains("last ");
    let due_filter = if l.contains("overdue") || l.contains("past due") {
        Some("overdue".into())
    } else if l.contains("this week") || l.contains("due this week") {
        Some("week".into())
    } else if l.contains("due tomorrow") || l.contains("for tomorrow") || l.ends_with(" tomorrow") || l == "tomorrow" {
        Some("tomorrow".into())
    } else if l.contains("due today") || l.contains("for today") || l.ends_with(" today") || l == "today" {
        Some("today".into())
    } else {
        None
    };
    let mut out = s.to_string();
    for p in [
        "that i created for tomorrow", "i created for tomorrow", "due this week", "for this week",
        "this week", "due tomorrow", "for tomorrow", "due today", "for today", "overdue",
        "past due", "most recent", "latest", "newest",
    ] {
        if let Some(pos) = out.to_lowercase().find(p) {
            out.replace_range(pos..pos + p.len(), " ");
        }
    }
    let cleaned = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (cleaned, due_filter, latest)
}

fn extract_priority(s: &str) -> (String, Option<String>) {
    let l = s.to_lowercase();
    for (p, code) in [
        ("high priority", "H"), ("urgent", "H"), ("important", "H"), ("!high", "H"),
        ("low priority", "L"), ("!low", "L"), ("medium priority", "M"), ("!medium", "M"),
    ] {
        if let Some(pos) = l.find(p) {
            let mut out = s.to_string();
            out.replace_range(pos..pos + p.len(), " ");
            return (out.split_whitespace().collect::<Vec<_>>().join(" "), Some(code.into()));
        }
    }
    (s.to_string(), None)
}

fn parse_time_hint(s: &str) -> (String, Option<String>) {
    let words: Vec<&str> = s.split_whitespace().collect();
    for i in 0..words.len() {
        let w = words[i].to_lowercase();
        let next = words.get(i + 1).map(|x| x.to_lowercase()).unwrap_or_default();
        let prev_is_at = i > 0 && matches!(words[i - 1].to_lowercase().as_str(), "at" | "by" | "for");
        let (time_str, consume_next, consume_prev) = if let Some(h) = parse_clock_token(&w, &next) {
            let used_next = matches!(next.as_str(), "am" | "pm" | "a.m." | "p.m." | "o'clock" | "oclock");
            (Some(h), used_next, prev_is_at)
        } else {
            (None, false, false)
        };
        if let Some(hm) = time_str {
            let start = if consume_prev { i - 1 } else { i };
            let end = if consume_next { i + 2 } else { i + 1 };
            let mut kept: Vec<&str> = Vec::new();
            kept.extend_from_slice(&words[..start]);
            if end < words.len() {
                kept.extend_from_slice(&words[end..]);
            }
            return (kept.join(" "), Some(hm));
        }
    }
    (s.to_string(), None)
}

fn parse_clock_token(w: &str, next: &str) -> Option<String> {
    let (body, suffix) = if let Some(b) = w.strip_suffix("pm").or_else(|| w.strip_suffix("p.m.")) {
        (b, Some("pm"))
    } else if let Some(b) = w.strip_suffix("am").or_else(|| w.strip_suffix("a.m.")) {
        (b, Some("am"))
    } else if matches!(next, "pm" | "p.m.") {
        (w, Some("pm"))
    } else if matches!(next, "am" | "a.m.") {
        (w, Some("am"))
    } else if w.contains(':') {
        (w, None)
    } else {
        return None;
    };
    let (h, m) = if let Some((hs, ms)) = body.split_once(':') {
        (hs.parse::<u32>().ok()?, ms.parse::<u32>().ok()?)
    } else {
        (body.parse::<u32>().ok()?, 0u32)
    };
    if m > 59 || h > 23 {
        return None;
    }
    let h = match suffix {
        Some("pm") if (1..=11).contains(&h) => h + 12,
        Some("am") if h == 12 => 0,
        _ => h,
    };
    if h > 23 {
        return None;
    }
    Some(format!("{h:02}:{m:02}"))
}

fn parse_date_hint(s: &str, today: NaiveDate) -> (String, Option<String>) {
    let l = s.to_lowercase();
    let candidates: &[(&str, i64)] = &[
        ("day after tomorrow", 2),
        ("tomorrow", 1),
        ("today", 0),
        ("next week", 7),
        ("tonight", 0),
    ];
    for (phrase, days) in candidates {
        if let Some(pos) = l.find(phrase) {
            let mut out = s.to_string();
            out.replace_range(pos..pos + phrase.len(), " ");
            let d = (today + Duration::days(*days)).format("%Y-%m-%d").to_string();
            return (out.split_whitespace().collect::<Vec<_>>().join(" "), Some(d));
        }
    }
    let weekdays = [
        ("monday", chrono::Weekday::Mon),
        ("tuesday", chrono::Weekday::Tue),
        ("wednesday", chrono::Weekday::Wed),
        ("thursday", chrono::Weekday::Thu),
        ("friday", chrono::Weekday::Fri),
        ("saturday", chrono::Weekday::Sat),
        ("sunday", chrono::Weekday::Sun),
    ];
    for (name, wd) in weekdays {
        for prefix in ["on next ", "next ", "on ", ""] {
            let pat = format!("{prefix}{name}");
            if let Some(pos) = l.find(&pat) {
                let mut diff = (wd.num_days_from_monday() as i64) - (today.weekday().num_days_from_monday() as i64);
                if diff <= 0 || prefix.contains("next") {
                    diff += 7;
                }
                let mut out = s.to_string();
                out.replace_range(pos..pos + pat.len(), " ");
                let d = (today + Duration::days(diff)).format("%Y-%m-%d").to_string();
                return (out.split_whitespace().collect::<Vec<_>>().join(" "), Some(d));
            }
        }
    }
    (s.to_string(), None)
}

fn parse_snooze_minutes(s: &str) -> (String, Option<i64>) {
    let l = s.to_lowercase();
    if l.contains("tomorrow") {
        let out = l.replace("until tomorrow", "").replace("to tomorrow", "").replace("for tomorrow", "").replace("tomorrow", "");
        return (out.split_whitespace().collect::<Vec<_>>().join(" "), Some(24 * 60));
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    for i in 0..words.len() {
        let num = match words[i].to_lowercase().as_str() {
            "a" | "an" | "one" => Some(1i64),
            "two" => Some(2),
            "three" => Some(3),
            "half" => Some(30),
            x => x.parse::<i64>().ok(),
        };
        if let (Some(n), Some(unit)) = (num, words.get(i + 1).map(|u| u.to_lowercase())) {
            let mins = if unit.starts_with("hour") || unit.starts_with("hr") {
                Some(if words[i].eq_ignore_ascii_case("half") { 30 } else { n * 60 })
            } else if unit.starts_with("min") {
                Some(n)
            } else if unit.starts_with("day") {
                Some(n * 24 * 60)
            } else {
                None
            };
            if let Some(m) = mins {
                let start = if i > 0 && matches!(words[i - 1].to_lowercase().as_str(), "by" | "for" | "in") { i - 1 } else { i };
                let mut kept = Vec::new();
                kept.extend_from_slice(&words[..start]);
                if i + 2 < words.len() {
                    kept.extend_from_slice(&words[i + 2..]);
                }
                return (kept.join(" "), Some(m.clamp(5, 7 * 24 * 60)));
            }
        }
    }
    (s.to_string(), None)
}

fn clean_query_tail(s: &str) -> String {
    let mut cur = s.trim();
    for p in [
        "my task about ", "the task about ", "task about ", "my task ", "the task ", "task ",
        "about ", "called ", "named ", "titled ", "for ", "my ", "the ", "a ", "an ",
        "saying ", "that says ", "to ", "on ",
    ] {
        if let Some(rest) = strip_prefix_any(cur, &[p]) {
            if !rest.is_empty() {
                cur = rest;
            }
        }
    }
    cur.trim_end_matches(" as done")
        .trim_end_matches(" as complete")
        .trim_end_matches(" as completed")
        .trim_end_matches(" done")
        .trim_end_matches(" complete")
        .trim_end_matches(" completed")
        .trim()
        .to_string()
}

fn desktop_norm(s: &str) -> String {
    s.trim().to_lowercase()
}

pub fn parse_intent(raw: &str) -> Option<ParsedCommand> {
    parse_intent_on(raw, Local::now().date_naive())
}

pub fn parse_intent_on(raw: &str, today: NaiveDate) -> Option<ParsedCommand> {
    let cleaned = clean_transcript(raw);
    if cleaned.is_empty() {
        return None;
    }
    let s = strip_polite(&cleaned);
    let l = norm(&s);
    let make = |intent: Intent, query: String, confidence: f32| ParsedCommand {
        intent,
        query,
        raw: cleaned.clone(),
        confidence,
        date_hint: None,
        time_hint: None,
        priority: None,
        snooze_minutes: None,
        due_filter: None,
        latest: false,
    };

    // 1. Cancel
    if matches!(
        l.as_str(),
        "cancel" | "cancel that" | "cancel command" | "cancel action" | "stop" | "never mind" | "nevermind" | "abort" | "forget it" | "dismiss" | "no" | "nope"
    ) || l.starts_with("cancel ")
    {
        return Some(make(Intent::CancelAction, String::new(), 0.99));
    }

    // 2. Show overdue tasks
    if (l.contains("overdue") || l.contains("past due"))
        && (l.contains("task") || l.contains("todo") || l.contains("to do") || l.starts_with("show") || l.starts_with("list") || l.starts_with("what"))
    {
        return Some(make(Intent::ShowOverdueTasks, String::new(), 0.96));
    }

    // 3. Create reminder
    if let Some(rest) = strip_prefix_any(&s, &["remind me to ", "remind me about ", "remind me ", "set a reminder to ", "set a reminder for ", "set reminder to ", "set reminder ", "create a reminder to ", "create a reminder for ", "create a reminder ", "create reminder to ", "create reminder ", "add a reminder to ", "add reminder "]) {
        let (r1, pri) = extract_priority(rest);
        let (r2, th) = parse_time_hint(&r1);
        let (r3, dh) = parse_date_hint(&r2, today);
        let q = clean_query_tail(&r3);
        let mut c = make(Intent::CreateReminder, q, 0.94);
        c.date_hint = dh.or_else(|| if th.is_some() { Some(today.format("%Y-%m-%d").to_string()) } else { None });
        c.time_hint = th;
        c.priority = pri;
        return Some(c);
    }

    // 4. Create note
    if let Some(rest) = strip_prefix_any(&s, &["create a note about ", "create a note saying ", "create a note ", "create note ", "new note ", "add a note about ", "add a note saying ", "add a note ", "add note ", "take a note ", "make a note ", "jot down ", "write down "]) {
        let q = clean_query_tail(rest);
        return Some(make(Intent::CreateNote, q, 0.94));
    }

    // 5. Open notes
    if matches!(
        l.as_str(),
        "notes" | "my notes" | "open notes" | "open my notes" | "show notes" | "show my notes" | "go to notes" | "view notes" | "list notes"
    ) {
        return Some(make(Intent::OpenNotes, String::new(), 0.95));
    }

    // 5b. Built-in page navigation (Gmail/Mail, Home, Files, Wallpapers, Focus, Settings)
    if matches!(
        l.as_str(),
        "gmail" | "mail" | "my mail" | "inbox" | "my inbox" | "open gmail" | "open my gmail" | "open mail" | "open my mail" | "open email" | "open my email" | "open inbox" | "open my inbox" | "show mail" | "show my mail" | "show gmail" | "show inbox" | "check mail" | "check my mail" | "check email" | "check my email" | "check gmail" | "check inbox" | "check my inbox" | "go to mail" | "go to gmail" | "go to inbox"
    ) {
        return Some(make(Intent::OpenMail, String::new(), 0.97));
    }
    if matches!(l.as_str(), "home" | "dashboard" | "go home" | "open home" | "open dashboard" | "show home" | "show dashboard") {
        return Some(make(Intent::OpenHome, String::new(), 0.95));
    }
    if matches!(l.as_str(), "files" | "shortcuts" | "open files" | "open my files" | "open shortcuts" | "show files" | "show shortcuts" | "go to files") {
        return Some(make(Intent::OpenFiles, String::new(), 0.95));
    }
    if matches!(l.as_str(), "wallpapers" | "wallpaper" | "open wallpapers" | "show wallpapers" | "change wallpaper" | "go to wallpapers") {
        return Some(make(Intent::OpenWallpapers, String::new(), 0.95));
    }
    if matches!(l.as_str(), "focus" | "focus timer" | "pomodoro" | "open focus" | "open focus timer" | "show focus" | "go to focus") {
        return Some(make(Intent::OpenFocus, String::new(), 0.95));
    }
    if l == "start focus" || l == "start focus timer" || l == "start pomodoro" || l.starts_with("start a focus") {
        return Some(make(Intent::StartFocus, String::new(), 0.95));
    }
    if matches!(
        l.as_str(),
        "whats on my day" | "what s on my day" | "what is on my day" | "my day" | "summary" | "summarize my day" | "summarise my day" | "daily summary" | "brief me" | "whats on today" | "what s on today" | "what is on today" | "what do i have today" | "how does my day look"
    ) {
        return Some(make(Intent::DaySummary, String::new(), 0.94));
    }
    if let Some(rest) = strip_prefix_any(&s, &["check emails from ", "check mail from ", "find email from ", "find mail from ", "emails from ", "mail from ", "read my emails", "check my latest emails", "latest emails", "unread emails", "any new emails", "any unread mail"]) {
        return Some(make(Intent::ListMail, clean_query_tail(rest), 0.93));
    }
    if matches!(l.as_str(), "settings" | "open settings" | "show settings" | "go to settings" | "preferences" | "open preferences") {
        return Some(make(Intent::OpenSettings, String::new(), 0.95));
    }

    // 6. Calendar find event vs show calendar
    if let Some(rest) = strip_prefix_any(&s, &["find calendar event ", "find event ", "search calendar for ", "search calendar ", "find meeting ", "find my meeting ", "when is my ", "when is ", "show event ", "look up meeting "]) {
        let (r1, dh) = parse_date_hint(rest, today);
        let mut c = make(Intent::FindCalendarEvent, clean_query_tail(&r1), 0.9);
        c.date_hint = dh;
        return Some(c);
    }
    if l.contains("calendar")
        || matches!(
            l.as_str(),
            "show my schedule" | "what is on my schedule" | "whats on my schedule" | "what are my meetings" | "show meetings" | "meetings today" | "meetings tomorrow"
        )
    {
        let (_, dh) = parse_date_hint(&s, today);
        let mut c = make(Intent::ShowCalendar, String::new(), 0.94);
        c.date_hint = dh;
        return Some(c);
    }

    // 7. Create task
    if let Some(rest) = strip_prefix_any(&s, &["create a task to ", "create a task ", "create task to ", "create task ", "add a task to ", "add a task ", "add task to ", "add task ", "new task to ", "new task ", "make a task to ", "make a task ", "add to do ", "add todo "]) {
        let (r1, pri) = extract_priority(rest);
        let (r2, th) = parse_time_hint(&r1);
        let (r3, dh) = parse_date_hint(&r2, today);
        let q = clean_query_tail(&r3);
        let mut c = make(Intent::CreateTask, q, 0.95);
        c.date_hint = dh;
        c.time_hint = th;
        c.priority = pri;
        return Some(c);
    }

    // 7b. "task call Mum tomorrow 6pm", "todo buy milk": the short form the help and website show
    if let Some(rest) = strip_prefix_any(&s, &["task to ", "task ", "todo to ", "todo "]) {
        let first = rest.split_whitespace().next().unwrap_or("").to_lowercase();
        if rest.split_whitespace().count() > 1 && !["about", "named", "called", "titled", "list", "with", "is", "for", "due", "manager"].contains(&first.as_str()) {
            let (r1, pri) = extract_priority(rest);
            let (r2, th) = parse_time_hint(&r1);
            let (r3, dh) = parse_date_hint(&r2, today);
            let mut c = make(Intent::CreateTask, clean_query_tail(&r3), 0.9);
            c.date_hint = dh;
            c.time_hint = th;
            c.priority = pri;
            return Some(c);
        }
    }

    // 8. Complete task
    if let Some(rest) = strip_prefix_any(&s, &["complete task ", "complete the task ", "complete my task ", "complete ", "mark task ", "mark ", "finish task ", "finish ", "check off ", "tick off "]) {
        let q = clean_query_tail(rest);
        if !q.is_empty() && (l.starts_with("mark ") || l.starts_with("complete") || l.starts_with("finish") || l.starts_with("check off") || l.starts_with("tick off")) {
            return Some(make(Intent::CompleteTask, q, 0.92));
        }
    }

    // 9. Snooze task
    if let Some(rest) = strip_prefix_any(&s, &["snooze task ", "snooze my task ", "snooze the task ", "snooze ", "postpone ", "delay ", "push back "]) {
        let (r1, mins) = parse_snooze_minutes(rest);
        let q = clean_query_tail(&r1);
        let mut c = make(Intent::SnoozeTask, q, 0.92);
        c.snooze_minutes = Some(mins.unwrap_or(60));
        return Some(c);
    }

    // 10. List tasks / due this week
    if matches!(
        l.as_str(),
        "tasks" | "my tasks" | "list tasks" | "list my tasks" | "show tasks" | "show my tasks" | "open tasks" | "open my tasks" | "go to tasks" | "what are my tasks" | "whats on my task list" | "my to do list" | "show to do" | "show todo"
    ) {
        return Some(make(Intent::ListTasks, String::new(), 0.95));
    }
    if (l.contains("task") || l.contains("tasks"))
        && (l.contains("due this week") || l.contains("due today") || l.contains("due tomorrow") || l.contains("for this week"))
        && (l.starts_with("find") || l.starts_with("show") || l.starts_with("list") || l.starts_with("what"))
    {
        let (r1, df, latest) = extract_due_filter(&s);
        let q = clean_query_tail(&r1);
        let ql = norm(&q);
        let q = if matches!(ql.as_str(), "find" | "show" | "list" | "what" | "whats" | "find tasks" | "show tasks" | "list tasks" | "find my tasks" | "show my tasks" | "list my tasks" | "what are my tasks" | "tasks" | "task") {
            String::new()
        } else {
            strip_prefix_any(&q, &["find tasks ", "show tasks ", "list tasks ", "find my tasks ", "show my tasks ", "find ", "show ", "list "])
                .map(String::from)
                .unwrap_or(q)
        };
        let mut c = make(Intent::ListTasks, q, 0.92);
        c.due_filter = df;
        c.latest = latest;
        return Some(c);
    }

    // 11. Search / Find task
    if let Some(rest) = strip_prefix_any(&s, &["find the task about ", "find my task about ", "find task about ", "find the task ", "find my task ", "find task ", "search for task ", "search task ", "search tasks for ", "search tasks ", "look up task ", "show tasks about ", "show the task ", "show my task "]) {
        let (r1, df, latest) = extract_due_filter(rest);
        let mut c = make(Intent::SearchTask, clean_query_tail(&r1), 0.93);
        c.due_filter = df;
        c.latest = latest;
        return Some(c);
    }

    // 12. Open task
    if let Some(rest) = strip_prefix_any(&s, &["bring up my task about ", "bring up the task about ", "bring up task about ", "bring up my task ", "bring up the task ", "bring up task ", "bring up ", "open my task about ", "open the task about ", "open task about ", "open my task ", "open the task ", "open task ", "pull up my task ", "pull up task ", "pull up "]) {
        let (r1, df, latest) = extract_due_filter(rest);
        let mut c = make(Intent::OpenTask, clean_query_tail(&r1), 0.93);
        c.due_filter = df;
        c.latest = latest;
        return Some(c);
    }

    // 13. Open folder
    if l.contains("folder") || l.contains("directory") {
        if let Some(rest) = strip_prefix_any(&s, &["open my ", "open the ", "open ", "go to my ", "go to ", "show my ", "show "]) {
            let q = rest.replace("folder", "").replace("directory", "").trim().to_string();
            return Some(make(Intent::OpenFolder, q, 0.9));
        }
    }
    if let Some(rest) = strip_prefix_any(&s, &["open my ", "open the ", "open ", "go to my ", "go to ", "show my ", "show "]) {
        let q = rest.trim().to_string();
        if desktop::resolve_folder(&q).is_some() {
            return Some(make(Intent::OpenFolder, q, 0.9));
        }
    }

    // 14. Open website
    if l.contains("website") || l.contains("webpage") || l.contains("web page") || l.contains("site") {
        if let Some(rest) = strip_prefix_any(&s, &["open my ", "open the ", "open ", "go to my ", "go to ", "visit my ", "visit "]) {
            let q = rest
                .replace("website", "")
                .replace("webpage", "")
                .replace("web page", "")
                .replace("site", "")
                .trim()
                .to_string();
            return Some(make(Intent::OpenWebsite, q, 0.9));
        }
    }

    // 15. Launch / Open application or general shortcut (or "open my latest ... project")
    if let Some(rest) = strip_prefix_any(&s, &["launch my ", "launch the ", "launch ", "start my ", "start the ", "start ", "run app "]) {
        return Some(make(Intent::OpenApplication, rest.trim().to_string(), 0.89));
    }
    if let Some(rest) = strip_prefix_any(&s, &["open my ", "open the ", "open ", "go to my ", "go to "]) {
        let rl = norm(rest);
        if rl.contains("latest") || rl.contains("project") {
            let (r1, df, latest) = extract_due_filter(rest);
            let mut c = make(Intent::OpenTask, clean_query_tail(&r1), 0.78);
            c.due_filter = df;
            c.latest = latest;
            return Some(c);
        }
        return Some(make(Intent::OpenApplication, rest.trim().to_string(), 0.82));
    }

    // 15a. Recent files / downloads, folder analysis, desktop shortcuts (deterministic PC actions).
    if let Some(rest) = strip_prefix_any(&s, &[
        "create a desktop shortcut to ", "create a desktop shortcut for ", "create desktop shortcut to ", "create desktop shortcut for ",
        "create a shortcut to ", "create a shortcut for ", "create shortcut to ", "create shortcut for ",
        "make a desktop shortcut to ", "make a desktop shortcut for ", "make a shortcut to ", "make a shortcut for ",
        "add a desktop shortcut to ", "add a desktop shortcut for ", "add a shortcut to ", "add a shortcut for ",
        "put a shortcut to ", "put a shortcut for ", "desktop shortcut to ", "desktop shortcut for ", "shortcut to ", "shortcut for ",
    ]) {
        let q = clean_query_tail(rest);
        let q = q.trim_end_matches(" on my desktop").trim_end_matches(" on the desktop").trim_end_matches(" on desktop").trim().to_string();
        return Some(make(Intent::CreateShortcut, q, 0.93));
    }
    if let Some(rest) = strip_prefix_any(&s, &[
        "analyse ", "analyze ", "how big is ", "how much space is ", "how much space does ", "what is taking space in ", "whats taking space in ",
        "what s taking space in ", "what is using space in ", "folder size of ", "size of ", "check the size of ", "check size of ",
    ]) {
        let q = norm(rest);
        let q = q.trim_start_matches("the ").trim_end_matches(" using").trim_end_matches(" take").trim_end_matches(" taking up").trim();
        let q = q.trim_end_matches(" folder").trim_start_matches("folder ").trim();
        if !q.is_empty() {
            return Some(make(Intent::AnalyseFolder, q.to_string(), 0.92));
        }
    }
    if (l.contains("recent") || l.contains("latest") || l.contains("newest") || l.contains("last ") || l.starts_with("what did i download") || l.starts_with("what have i downloaded"))
        && (l.contains("download") || l.contains("file") || l.contains("document"))
        && !l.contains("task")
    {
        let q = if l.contains("download") { "downloads" } else { "files" };
        return Some(make(Intent::RecentFiles, q.into(), 0.93));
    }

    // 15b. Bounded local file/folder search. This remains deterministic and
    // does not allow the model to request an unbounded whole-disk scan.
    if let Some(rest) = strip_prefix_any(&s, &[
        "search my computer for ", "search files for ", "search files ",
        "find files for ", "find file ", "find documents for ",
        "find document ", "look for files named ",
    ]) {
        return Some(make(Intent::SearchFiles, clean_query_tail(rest), 0.92));
    }

    // 16. Fallback search if the user said "find ..." or "search ..."
    if let Some(rest) = strip_prefix_any(&s, &["find ", "search for ", "search ", "look for "]) {
        let (r1, df, latest) = extract_due_filter(rest);
        let mut c = make(Intent::SearchTask, clean_query_tail(&r1), 0.72);
        c.due_filter = df;
        c.latest = latest;
        return Some(c);
    }

    None
}

fn task_due_matches(data: &Value, filter: &str, today: NaiveDate) -> bool {
    if data["done"].as_bool().unwrap_or(false) {
        return false;
    }
    let Some(due) = data["due"].as_str().and_then(|s| s.get(..10)) else {
        return false;
    };
    let Ok(d) = NaiveDate::parse_from_str(due, "%Y-%m-%d") else {
        return false;
    };
    match filter {
        "overdue" => {
            if data["hasTime"].as_bool().unwrap_or(false) {
                data["due"].as_str().and_then(parse_ts).map(|ts| ts < Utc::now()).unwrap_or(d < today)
            } else {
                d < today
            }
        }
        "today" => d == today,
        "tomorrow" => d == today + Duration::days(1),
        "week" => d >= today && d <= today + Duration::days(7),
        _ => true,
    }
}

fn task_subtitle(data: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(due) = data["due"].as_str().and_then(|s| s.get(..10)) {
        parts.push(format!("Due {due}"));
    }
    if let Some(cat) = data["category"].as_str().filter(|s| !s.is_empty()) {
        parts.push(cat.to_string());
    }
    if data["done"].as_bool().unwrap_or(false) {
        parts.push("Completed".into());
    }
    parts.join(" · ")
}

fn search_tasks(core: &Core, query: &str, due_filter: Option<&str>, latest: bool, include_done: bool) -> R<Vec<VoiceMatch>> {
    let today = Local::now().date_naive();
    let all = items::list(core, "task")?;
    let mut fts_ids = std::collections::HashSet::new();
    if !query.trim().is_empty() {
        if let Ok(hits) = items::search(core, query) {
            for h in hits.into_iter().filter(|h| h.kind == "task") {
                fts_ids.insert(h.id);
            }
        }
    }
    let mut scored: Vec<(f32, String, VoiceMatch)> = Vec::new();
    for it in all {
        if !include_done && it.data["done"].as_bool().unwrap_or(false) {
            continue;
        }
        if let Some(df) = due_filter {
            if !task_due_matches(&it.data, df, today) {
                continue;
            }
        }
        let title = it.data["title"].as_str().unwrap_or("").to_string();
        let notes = format!(
            "{} {}",
            it.data["notes"].as_str().unwrap_or(""),
            it.data["category"].as_str().unwrap_or("")
        );
        let mut sc = if query.trim().is_empty() {
            if due_filter.is_some() || latest { 0.85 } else { 0.5 }
        } else {
            score_text_match(query, &title, &notes)
        };
        if fts_ids.contains(&it.id) {
            sc = (sc + 0.12).min(0.99);
        }
        if sc >= 0.35 {
            scored.push((
                sc,
                it.updated_at.clone(),
                VoiceMatch {
                    id: it.id,
                    kind: "task".into(),
                    title,
                    subtitle: task_subtitle(&it.data),
                    target: None,
                    score: sc,
                },
            ));
        }
    }
    if latest && query.trim().is_empty() {
        scored.sort_by(|a, b| b.1.cmp(&a.1));
    } else {
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then_with(|| b.1.cmp(&a.1)));
    }
    Ok(scored.into_iter().map(|x| x.2).collect())
}

fn search_shortcuts(core: &Core, query: &str, filter_kind: Option<Intent>) -> R<Vec<VoiceMatch>> {
    let all = items::list(core, "shortcut")?;
    let mut scored = Vec::new();
    for it in all {
        let name = it.data["name"].as_str().unwrap_or("").to_string();
        let target = it.data["target"].as_str().unwrap_or("").to_string();
        let group = it.data["group"].as_str().unwrap_or("").to_string();
        let is_url = target.to_lowercase().starts_with("http://") || target.to_lowercase().starts_with("https://");
        let is_dir = !is_url && std::path::Path::new(&target).is_dir();
        if let Some(fk) = filter_kind {
            match fk {
                Intent::OpenWebsite if !is_url => continue,
                Intent::OpenFolder if is_url => continue,
                _ => {}
            }
            if fk == Intent::OpenFolder && !is_dir && !group.to_lowercase().contains("folder") && !name.to_lowercase().contains("folder") {
                // Keep non-URL shortcuts as secondary matches in case path doesn't exist in test env
            }
        }
        let sc = if query.trim().is_empty() {
            0.6
        } else {
            score_text_match(query, &name, &format!("{group} {target}"))
        };
        if sc >= 0.4 {
            scored.push(VoiceMatch {
                id: it.id,
                kind: if is_url { "website" } else if is_dir { "folder" } else { "shortcut" }.into(),
                title: name,
                subtitle: if group.is_empty() { target.clone() } else { format!("{group} · {target}") },
                target: Some(target),
                score: sc,
            });
        }
    }
    scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    Ok(scored)
}

fn search_events(core: &Core, query: &str, date_hint: Option<&str>) -> R<Vec<VoiceMatch>> {
    let rows: Vec<(String, String, String, String)> = core.db(|c| {
        let mut s = c.prepare("SELECT id,data,s,e FROM events WHERE hidden=0 ORDER BY s ASC LIMIT 400")?;
        let v = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    let mut scored = Vec::new();
    for (id, data_s, s_at, _e_at) in rows {
        if let Some(dh) = date_hint {
            if !s_at.starts_with(dh) {
                continue;
            }
        }
        let d: Value = serde_json::from_str(&data_s).unwrap_or(Value::Null);
        let title = d["title"].as_str().unwrap_or("").to_string();
        let notes = format!("{} {}", d["location"].as_str().unwrap_or(""), d["notes"].as_str().unwrap_or(""));
        let sc = if query.trim().is_empty() {
            if date_hint.is_some() { 0.85 } else { 0.6 }
        } else {
            score_text_match(query, &title, &notes)
        };
        if sc >= 0.4 {
            scored.push(VoiceMatch {
                id,
                kind: "event".into(),
                title,
                subtitle: s_at.chars().take(16).collect::<String>().replace('T', " "),
                target: None,
                score: sc,
            });
        }
    }
    scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    Ok(scored)
}

fn is_ambiguous(matches: &[VoiceMatch]) -> bool {
    if matches.len() < 2 {
        return false;
    }
    let top = matches[0].score;
    let second = matches[1].score;
    top < 0.995 && (top - second) <= 0.12
}

fn compose_due_iso(date_hint: Option<&str>, time_hint: Option<&str>) -> (Option<String>, bool) {
    match (date_hint, time_hint) {
        (Some(d), Some(t)) => {
            if let (Ok(nd), Ok(nt)) = (
                NaiveDate::parse_from_str(d, "%Y-%m-%d"),
                NaiveTime::parse_from_str(t, "%H:%M"),
            ) {
                if let Some(l) = Local.from_local_datetime(&nd.and_time(nt)).earliest() {
                    return (Some(l.with_timezone(&Utc).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()), true);
                }
            }
            (Some(d.to_string()), false)
        }
        (Some(d), None) => (Some(d.to_string()), false),
        (None, Some(t)) => {
            let today = Local::now().date_naive();
            if let Ok(nt) = NaiveTime::parse_from_str(t, "%H:%M") {
                if let Some(l) = Local.from_local_datetime(&today.and_time(nt)).earliest() {
                    return (Some(l.with_timezone(&Utc).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()), true);
                }
            }
            (None, false)
        }
        (None, None) => (None, false),
    }
}

fn build_choice_action(cmd: &ParsedCommand, action_kind: &str, matches: Vec<VoiceMatch>, extra: Value) -> VoiceAction {
    let top3: Vec<VoiceMatch> = matches.into_iter().take(3).collect();
    let msg = format!("I found {} matches. Say \"one\", \"two\" or \"three\" to choose.", top3.len());
    VoiceAction {
        kind: "choose".into(),
        intent: cmd.intent.as_str().into(),
        intent_label: cmd.intent.label().into(),
        transcript: cmd.raw.clone(),
        message: msg.clone(),
        spoken: format!("I found {} matching items. Please say one, two or three.", top3.len()),
        confirm: false,
        payload: json!({"actionKind": action_kind, "extra": extra}),
        candidates: top3,
    }
}

pub fn resolve_command(core: &Core, raw: &str) -> R<VoiceAction> {
    let cleaned = clean_transcript(raw);
    if cleaned.is_empty() {
        return Ok(VoiceAction {
            kind: "none".into(),
            intent: String::new(),
            intent_label: "Not understood".into(),
            transcript: String::new(),
            message: "I didn't hear anything. Hold the mic button and try again.".into(),
            spoken: "I didn't hear anything.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        });
    }
    if let Some(reason) = check_blocked(&cleaned) {
        return Ok(VoiceAction {
            kind: "blocked".into(),
            intent: "BLOCKED".into(),
            intent_label: "Not allowed".into(),
            transcript: cleaned,
            message: reason.into(),
            spoken: reason.into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        });
    }
    let Some(cmd) = parse_intent(&cleaned) else {
        return Ok(VoiceAction {
            kind: "none".into(),
            intent: String::new(),
            intent_label: "Not recognised".into(),
            transcript: cleaned.clone(),
            message: format!("I didn't recognise \"{cleaned}\". Try \"Open my tasks\", \"Show overdue tasks\", or \"Create a task to...\"."),
            spoken: "Sorry, I didn't understand that command.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        });
    };

    // Guard against arbitrary spoken URLs not matching a saved shortcut
    if matches!(cmd.intent, Intent::OpenApplication | Intent::OpenFolder)
        && looks_like_raw_url(&cmd.query)
    {
        return Ok(VoiceAction {
            kind: "blocked".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: "Blocked URL".into(),
            transcript: cmd.raw,
        message: "That target is not a permitted local application or folder.".into(),
        spoken: "That target is not permitted.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        });
    }

    match cmd.intent {
        Intent::CancelAction => Ok(VoiceAction {
            kind: "cancel".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Cancelled.".into(),
            spoken: "Cancelled.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        }),
        Intent::ListTasks => {
            let filter = cmd.due_filter.as_deref();
            let list = search_tasks(core, &cmd.query, filter, cmd.latest, false)?;
            let count = list.len();
            let msg = match filter {
                Some("week") => format!("Found {count} task{} due this week.", if count == 1 { "" } else { "s" }),
                Some("today") => format!("Found {count} task{} due today.", if count == 1 { "" } else { "s" }),
                Some("tomorrow") => format!("Found {count} task{} due tomorrow.", if count == 1 { "" } else { "s" }),
                _ => format!("Opening your tasks ({count} open)."),
            };
            Ok(VoiceAction {
                kind: "list_tasks".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                spoken: msg.clone(),
                message: msg,
                confirm: false,
                payload: json!({"filter": filter}),
                candidates: list.into_iter().take(5).collect(),
            })
        }
        Intent::ShowOverdueTasks => {
            let list = search_tasks(core, "", Some("overdue"), false, false)?;
            let count = list.len();
            let msg = if count == 0 {
                "You have no overdue tasks.".into()
            } else {
                format!("You have {count} overdue task{}.", if count == 1 { "" } else { "s" })
            };
            Ok(VoiceAction {
                kind: "show_overdue".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                spoken: msg.clone(),
                message: msg,
                confirm: false,
                payload: json!({"filter": "overdue"}),
                candidates: list.into_iter().take(5).collect(),
            })
        }
        Intent::OpenTask | Intent::SearchTask => {
            let mut matches = search_tasks(core, &cmd.query, cmd.due_filter.as_deref(), cmd.latest, true)?;
            if matches.is_empty() {
                return Ok(VoiceAction {
                    kind: "none".into(),
                    intent: cmd.intent.as_str().into(),
                    intent_label: cmd.intent.label().into(),
                    transcript: cmd.raw,
                    message: format!("No task matched \"{}\".", cmd.query),
                    spoken: "I couldn't find a matching task.".into(),
                    confirm: false,
                    payload: json!({}),
                    candidates: vec![],
                });
            }
            if is_ambiguous(&matches) {
                return Ok(build_choice_action(&cmd, "open_task", matches, json!({})));
            }
            let top = matches.remove(0);
            let msg = format!("Opening task \"{}\".", top.title);
            Ok(VoiceAction {
                kind: "open_task".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                spoken: "Opening your task.".into(),
                message: msg,
                confirm: false,
                payload: json!({"id": top.id, "title": top.title}),
                candidates: vec![top],
            })
        }
        Intent::RecentFiles => {
            let dl = cmd.query == "downloads";
            let candidates: Vec<VoiceMatch> = desktop::recent_items(dl, 8)
                .into_iter()
                .map(|f| VoiceMatch { id: f.id, kind: if f.is_folder { "folder".into() } else { "file".into() }, title: f.name, subtitle: f.modified.map(|m| m.chars().take(16).collect::<String>().replace('T', " ")).unwrap_or_default(), target: Some(f.path), score: 0.9 })
                .collect();
            let what = if dl { "downloads" } else { "recently opened files" };
            let msg = if candidates.is_empty() { format!("I couldn't find any {what}.") } else { format!("Here are your {} newest {what}.", candidates.len()) };
            Ok(VoiceAction { kind: "search_files".into(), intent: cmd.intent.as_str().into(), intent_label: cmd.intent.label().into(), transcript: cmd.raw, spoken: msg.clone(), message: msg, confirm: false, payload: json!({"recent": what}), candidates })
        }
        Intent::AnalyseFolder => {
            let path = desktop::resolve_folder(&cmd.query)
                .and_then(|t| if let desktop::DesktopTarget::Path { path, .. } = t { Some(path) } else { None })
                .or_else(|| {
                    let f = desktop::search_files(&cmd.query, true);
                    let exact: Vec<_> = f.iter().filter(|m| desktop_norm(&m.name) == desktop_norm(&cmd.query)).collect();
                    if exact.len() == 1 { Some(std::path::PathBuf::from(&exact[0].path)) } else if f.len() == 1 { Some(std::path::PathBuf::from(&f[0].path)) } else { None }
                });
            let Some(path) = path else {
                let msg = format!("I couldn't find one folder called \"{}\". Try Downloads, Documents, Desktop, Pictures, Music, Videos or a full folder path.", cmd.query);
                return Ok(VoiceAction { kind: "none".into(), intent: cmd.intent.as_str().into(), intent_label: cmd.intent.label().into(), transcript: cmd.raw, spoken: "I couldn't find that folder.".into(), message: msg, confirm: false, payload: json!({}), candidates: vec![] });
            };
            let st = desktop::analyse_folder(&path, 400_000, std::time::Duration::from_secs(20))?;
            let mut msg = format!(
                "{}: {} in {} files and {} folders{}.",
                st.path, desktop::human_size(st.bytes), st.files, st.folders,
                if st.complete { "" } else { " (stopped early, the folder is very large, so the real total is higher)" }
            );
            let candidates: Vec<VoiceMatch> = st
                .largest_folders
                .iter()
                .map(|i| (i, "folder", "Folder"))
                .chain(st.largest_files.iter().map(|i| (i, "file", "File")))
                .filter(|(i, _, _)| i.bytes > 0)
                .map(|(i, k, label)| VoiceMatch { id: i.path.clone(), kind: k.into(), title: i.name.clone(), subtitle: format!("{label} · {}", desktop::human_size(i.bytes)), target: Some(i.path.clone()), score: 0.9 })
                .collect();
            if !candidates.is_empty() {
                msg.push_str(" Biggest items are below.");
            }
            Ok(VoiceAction { kind: "search_files".into(), intent: cmd.intent.as_str().into(), intent_label: cmd.intent.label().into(), transcript: cmd.raw, spoken: format!("That folder uses {}.", desktop::human_size(st.bytes)), message: msg, confirm: false, payload: serde_json::to_value(&st).unwrap_or_default(), candidates })
        }
        Intent::CreateShortcut => {
            let q = cmd.query.clone();
            let mut options: Vec<(String, String)> = Vec::new();
            if let Some(t) = desktop::resolve_website(&q) {
                options.push((desktop::target_label(&t).to_string(), desktop::target_value(&t)));
            } else if let Some(desktop::DesktopTarget::Path { label, path }) = desktop::resolve_folder(&q) {
                options.push((label, path.to_string_lossy().into_owned()));
            } else if q.to_lowercase().starts_with("http://") || q.to_lowercase().starts_with("https://") {
                options.push((q.clone(), q.clone()));
            } else {
                for (name, path) in desktop::match_apps(&q, &desktop::installed_apps()) {
                    options.push((name, path.to_string_lossy().into_owned()));
                }
                if options.is_empty() {
                    for f in desktop::search_files(&q, false).into_iter().take(5) {
                        options.push((f.name, f.path));
                    }
                }
            }
            let mk = |msg: String, kind: &str, confirm: bool, payload: Value, candidates: Vec<VoiceMatch>| VoiceAction { kind: kind.into(), intent: cmd.intent.as_str().into(), intent_label: cmd.intent.label().into(), transcript: cmd.raw.clone(), spoken: msg.clone(), message: msg, confirm, payload, candidates };
            Ok(match options.len() {
                0 => mk(format!("I couldn't find an app, website, file or folder called \"{q}\"."), "none", false, json!({}), vec![]),
                1 => {
                    let (label, target) = options.remove(0);
                    mk(format!("Create a desktop shortcut to {label}?"), "create_shortcut", true, json!({"target": target, "label": label}), vec![])
                }
                _ => mk(
                    format!("Several items match \"{q}\". Pick the one you want a shortcut to."),
                    "none",
                    false,
                    json!({}),
                    options.into_iter().map(|(label, target)| VoiceMatch { id: target.clone(), kind: "shortcut".into(), title: label, subtitle: target.clone(), target: Some(target), score: 0.7 }).collect(),
                ),
            })
        }
        Intent::SearchFiles => {
            let found = desktop::search_files(&cmd.query, false);
            let candidates: Vec<VoiceMatch> = found
                .into_iter()
                .map(|f| VoiceMatch {
                    id: f.id,
                    kind: if f.is_folder { "folder".into() } else { "file".into() },
                    title: f.name,
                    subtitle: f.path.clone(),
                    target: Some(f.path),
                    score: 0.9,
                })
                .collect();
            let msg = if candidates.is_empty() {
                format!("I couldn't find a file matching \"{}\" in your common user folders.", cmd.query)
            } else {
                format!("I found {} matching file{}.", candidates.len(), if candidates.len() == 1 { "" } else { "s" })
            };
            Ok(VoiceAction {
                kind: "search_files".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                spoken: msg.clone(),
                message: msg,
                confirm: false,
                payload: json!({"query": cmd.query, "bounded": true}),
                candidates,
            })
        }
        Intent::CompleteTask => {
            let mut matches = search_tasks(core, &cmd.query, None, false, false)?;
            if matches.is_empty() {
                return Ok(VoiceAction {
                    kind: "none".into(),
                    intent: cmd.intent.as_str().into(),
                    intent_label: cmd.intent.label().into(),
                    transcript: cmd.raw,
                    message: format!("No open task matched \"{}\".", cmd.query),
                    spoken: "I couldn't find that open task.".into(),
                    confirm: false,
                    payload: json!({}),
                    candidates: vec![],
                });
            }
            if is_ambiguous(&matches) {
                return Ok(build_choice_action(&cmd, "complete_task", matches, json!({})));
            }
            let top = matches.remove(0);
            Ok(VoiceAction {
                kind: "complete_task".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                message: format!("Mark \"{}\" as complete?", top.title),
                spoken: format!("Confirm to mark {} as complete.", top.title),
                confirm: true,
                payload: json!({"id": top.id, "title": top.title}),
                candidates: vec![top],
            })
        }
        Intent::SnoozeTask => {
            let mins = cmd.snooze_minutes.unwrap_or(60);
            let mut matches = search_tasks(core, &cmd.query, None, false, false)?;
            if matches.is_empty() {
                return Ok(VoiceAction {
                    kind: "none".into(),
                    intent: cmd.intent.as_str().into(),
                    intent_label: cmd.intent.label().into(),
                    transcript: cmd.raw,
                    message: format!("No open task matched \"{}\".", cmd.query),
                    spoken: "I couldn't find that open task.".into(),
                    confirm: false,
                    payload: json!({}),
                    candidates: vec![],
                });
            }
            if is_ambiguous(&matches) {
                return Ok(build_choice_action(&cmd, "snooze_task", matches, json!({"minutes": mins})));
            }
            let top = matches.remove(0);
            let label = if mins >= 1440 { format!("{} day(s)", mins / 1440) } else if mins >= 60 { format!("{} hour(s)", mins / 60) } else { format!("{mins} min") };
            Ok(VoiceAction {
                kind: "snooze_task".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                message: format!("Snooze \"{}\" by {label}?", top.title),
                spoken: format!("Confirm to snooze {} by {label}.", top.title),
                confirm: true,
                payload: json!({"id": top.id, "title": top.title, "minutes": mins}),
                candidates: vec![top],
            })
        }
        Intent::CreateTask | Intent::CreateReminder => {
            if cmd.query.trim().is_empty() {
                return Ok(VoiceAction {
                    kind: "none".into(),
                    intent: cmd.intent.as_str().into(),
                    intent_label: cmd.intent.label().into(),
                    transcript: cmd.raw,
                    message: "Please say what the task or reminder should be called.".into(),
                    spoken: "Please say a title for the task.".into(),
                    confirm: false,
                    payload: json!({}),
                    candidates: vec![],
                });
            }
            let (due, has_time) = compose_due_iso(cmd.date_hint.as_deref(), cmd.time_hint.as_deref());
            let title = {
                let mut ch = cmd.query.chars();
                match ch.next() {
                    Some(c) => c.to_uppercase().collect::<String>() + ch.as_str(),
                    None => String::new(),
                }
            };
            let priority = cmd.priority.unwrap_or_else(|| "M".into());
            let msg = if let Some(d) = cmd.date_hint.as_deref() {
                if let Some(t) = cmd.time_hint.as_deref() {
                    format!("Create task \"{title}\" for {d} at {t}?")
                } else {
                    format!("Create task \"{title}\" for {d}?")
                }
            } else {
                format!("Create task \"{title}\"?")
            };
            Ok(VoiceAction {
                kind: if cmd.intent == Intent::CreateReminder { "create_reminder" } else { "create_task" }.into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                message: msg.clone(),
                spoken: msg,
                confirm: true,
                payload: json!({"title": title, "due": due, "hasTime": has_time, "priority": priority, "done": false}),
                candidates: vec![],
            })
        }
        Intent::OpenWebsite | Intent::OpenFolder | Intent::OpenApplication => {
            if cmd.intent == Intent::OpenApplication && desktop::resolve_application(&cmd.query).is_none() {
                let found = desktop::match_apps(&cmd.query, &desktop::installed_apps());
                if found.len() == 1 {
                    let (name, path) = found[0].clone();
                    return Ok(VoiceAction {
                        kind: "open_target".into(),
                        intent: cmd.intent.as_str().into(),
                        intent_label: cmd.intent.label().into(),
                        transcript: cmd.raw,
                        message: format!("Opening {name}."),
                        spoken: format!("Opening {name}."),
                        confirm: false,
                        payload: json!({"target": path.to_string_lossy(), "label": name}),
                        candidates: vec![],
                    });
                }
                if found.len() > 1 {
                    let candidates: Vec<VoiceMatch> = found
                        .into_iter()
                        .map(|(name, path)| VoiceMatch { id: path.to_string_lossy().into_owned(), kind: "app".into(), title: name, subtitle: "Installed app".into(), target: Some(path.to_string_lossy().into_owned()), score: 0.8 })
                        .collect();
                    let msg = format!("I found {} apps matching \"{}\". Which one?", candidates.len(), cmd.query);
                    return Ok(VoiceAction { kind: "search_files".into(), intent: cmd.intent.as_str().into(), intent_label: cmd.intent.label().into(), transcript: cmd.raw, spoken: msg.clone(), message: msg, confirm: false, payload: json!({"query": cmd.query}), candidates });
                }
                // Store apps (WhatsApp, Spotify, Netflix…) have no Start-menu shortcut file; ask Windows for its Start list.
                let starts: Vec<(String, std::path::PathBuf)> = desktop::start_apps().into_iter().map(|(n, id)| (n, std::path::PathBuf::from(format!("startapp:{id}")))).collect();
                let hits = desktop::match_apps(&cmd.query, &starts);
                if hits.len() == 1 {
                    let (name, t) = hits[0].clone();
                    return Ok(VoiceAction { kind: "open_desktop".into(), intent: cmd.intent.as_str().into(), intent_label: cmd.intent.label().into(), transcript: cmd.raw, message: format!("Opening {name}."), spoken: format!("Opening {name}."), confirm: false, payload: json!({"target": t.to_string_lossy(), "targetKind": "application", "label": name}), candidates: vec![] });
                }
                if hits.len() > 1 {
                    let c: Vec<VoiceMatch> = hits.into_iter().map(|(name, t)| VoiceMatch { id: t.to_string_lossy().into_owned(), kind: "app".into(), title: name, subtitle: "Installed app".into(), target: Some(t.to_string_lossy().into_owned()), score: 0.8 }).collect();
                    return Ok(build_choice_action(&cmd, "open_target", c, json!({})));
                }
                if let Some(t @ desktop::DesktopTarget::Url { .. }) = desktop::resolve_website(&cmd.query) {
                    let label = desktop::target_label(&t).to_string();
                    let msg = format!("{} app isn't installed, so I'm opening {label}.", cmd.query.trim());
                    return Ok(VoiceAction { kind: "open_desktop".into(), intent: cmd.intent.as_str().into(), intent_label: cmd.intent.label().into(), transcript: cmd.raw, spoken: format!("Opening {label}."), message: msg, confirm: false, payload: json!({"target": desktop::target_value(&t), "targetKind": "website", "label": label}), candidates: vec![] });
                }
            }
            if cmd.intent == Intent::OpenApplication {
                if let Some(target) = desktop::resolve_application(&cmd.query) {
                    let label = desktop::target_label(&target).to_string();
                    let value = desktop::target_value(&target);
                    return Ok(VoiceAction {
                        kind: "open_desktop".into(),
                        intent: cmd.intent.as_str().into(),
                        intent_label: cmd.intent.label().into(),
                        transcript: cmd.raw,
                        message: format!("Opening {label}."),
                        spoken: format!("Opening {label}."),
                        confirm: false,
                        payload: json!({"target": value, "targetKind": "application", "label": label}),
                        candidates: vec![],
                    });
                }
            }
            if cmd.intent == Intent::OpenWebsite {
                if let Some(target) = desktop::resolve_website(&cmd.query) {
                    let label = desktop::target_label(&target).to_string();
                    let value = desktop::target_value(&target);
                    return Ok(VoiceAction {
                        kind: "open_desktop".into(),
                        intent: cmd.intent.as_str().into(),
                        intent_label: cmd.intent.label().into(),
                        transcript: cmd.raw,
                        message: format!("Opening {label}."),
                        spoken: format!("Opening {label}."),
                        confirm: false,
                        payload: json!({"target": value, "targetKind": "website", "label": label}),
                        candidates: vec![],
                    });
                }
            }
            if cmd.intent == Intent::OpenFolder {
                if let Some(target) = desktop::resolve_folder(&cmd.query) {
                    let label = desktop::target_label(&target).to_string();
                    let value = desktop::target_value(&target);
                    return Ok(VoiceAction {
                        kind: "open_desktop".into(),
                        intent: cmd.intent.as_str().into(),
                        intent_label: cmd.intent.label().into(),
                        transcript: cmd.raw,
                        message: format!("Opening the {label} folder."),
                        spoken: format!("Opening the {label} folder."),
                        confirm: false,
                        payload: json!({"target": value, "targetKind": "folder", "label": label}),
                        candidates: vec![],
                    });
                }
            }
            let filter = if cmd.intent == Intent::OpenApplication { None } else { Some(cmd.intent) };
            let mut matches = search_shortcuts(core, &cmd.query, filter)?;
            if cmd.intent == Intent::OpenApplication {
                // "Open X" must match the shortcut's own name, never a word in its group or path.
                matches.retain(|m| score_text_match(&cmd.query, &m.title, "") >= 0.7);
            }
            if matches.is_empty() && cmd.intent == Intent::OpenFolder {
                let folders: Vec<VoiceMatch> = desktop::search_files(&cmd.query, true)
                    .into_iter()
                    .map(|f| VoiceMatch { id: f.id, kind: "folder".into(), title: f.name, subtitle: f.path.clone(), target: Some(f.path), score: 0.9 })
                    .collect();
                if !folders.is_empty() {
                    if is_ambiguous(&folders) {
                        return Ok(build_choice_action(&cmd, "open_target", folders, json!({"source": "local_search"})));
                    }
                    let top = folders[0].clone();
                    return Ok(VoiceAction {
                        kind: "open_target".into(), intent: cmd.intent.as_str().into(), intent_label: cmd.intent.label().into(),
                        transcript: cmd.raw, message: format!("Opening folder \"{}\".", top.title), spoken: format!("Opening {}.", top.title),
                        confirm: false, payload: json!({"target": top.target, "title": top.title}), candidates: vec![top],
                    });
                }
            }
            // If user said "open my latest travel project" and no shortcut matched, try tasks
            if matches.is_empty() && cmd.intent == Intent::OpenApplication {
                let mut tm = search_tasks(core, &cmd.query, None, false, true)?;
                tm.retain(|m| score_text_match(&cmd.query, &m.title, "") >= 0.7);
                if !tm.is_empty() {
                    if is_ambiguous(&tm) {
                        return Ok(build_choice_action(&cmd, "open_task", tm, json!({})));
                    }
                    let top = tm[0].clone();
                    return Ok(VoiceAction {
                        kind: "open_task".into(),
                        intent: Intent::OpenTask.as_str().into(),
                        intent_label: Intent::OpenTask.label().into(),
                        transcript: cmd.raw,
                        message: format!("Opening task \"{}\".", top.title),
                        spoken: "Opening your task.".into(),
                        confirm: false,
                        payload: json!({"id": top.id, "title": top.title}),
                        candidates: vec![top],
                    });
                }
            }
            if matches.is_empty() {
                return Ok(VoiceAction {
                    kind: "none".into(),
                    intent: cmd.intent.as_str().into(),
                    intent_label: cmd.intent.label().into(),
                    transcript: cmd.raw,
                    message: if cmd.intent == Intent::OpenApplication { format!("I couldn't find an app called \"{}\" on this PC. Check the name, or add it as a shortcut on the Files page.", cmd.query.trim()) } else { format!("No saved shortcut matched \"{}\". Add it on the Files page first.", cmd.query) },
                    spoken: "I couldn't find that shortcut.".into(),
                    confirm: false,
                    payload: json!({}),
                    candidates: vec![],
                });
            }
            if is_ambiguous(&matches) {
                return Ok(build_choice_action(&cmd, "open_target", matches, json!({})));
            }
            let top = matches.remove(0);
            let target = top.target.clone().unwrap_or_default();
            if let Err(e) = extras::classify(&target) {
                return Ok(VoiceAction {
                    kind: "blocked".into(),
                    intent: cmd.intent.as_str().into(),
                    intent_label: "Cannot open target".into(),
                    transcript: cmd.raw,
                    message: e.msg,
                    spoken: "That shortcut target could not be opened.".into(),
                    confirm: false,
                    payload: json!({}),
                    candidates: vec![top],
                });
            }
            Ok(VoiceAction {
                kind: "open_target".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                message: format!("Opening \"{}\".", top.title),
                spoken: format!("Opening {}.", top.title),
                confirm: false,
                payload: json!({"id": top.id, "title": top.title, "target": target}),
                candidates: vec![top],
            })
        }
        Intent::ShowCalendar => {
            let dh = cmd.date_hint.clone();
            let events = search_events(core, "", dh.as_deref())?;
            let count = events.len();
            let msg = if let Some(d) = dh.as_deref() {
                format!("Your calendar shows {count} event{} on {d}.", if count == 1 { "" } else { "s" })
            } else {
                "Opening your calendar.".into()
            };
            Ok(VoiceAction {
                kind: "show_calendar".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                spoken: msg.clone(),
                message: msg,
                confirm: false,
                payload: json!({"date": dh}),
                candidates: events.into_iter().take(5).collect(),
            })
        }
        Intent::FindCalendarEvent => {
            let events = search_events(core, &cmd.query, cmd.date_hint.as_deref())?;
            if events.is_empty() {
                return Ok(VoiceAction {
                    kind: "none".into(),
                    intent: cmd.intent.as_str().into(),
                    intent_label: cmd.intent.label().into(),
                    transcript: cmd.raw,
                    message: format!("No calendar event matched \"{}\".", cmd.query),
                    spoken: "I couldn't find that calendar event.".into(),
                    confirm: false,
                    payload: json!({}),
                    candidates: vec![],
                });
            }
            let count = events.len();
            let msg = format!("Found {count} calendar event{}.", if count == 1 { "" } else { "s" });
            Ok(VoiceAction {
                kind: "find_event".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                spoken: msg.clone(),
                message: msg,
                confirm: false,
                payload: json!({"date": cmd.date_hint, "query": cmd.query}),
                candidates: events.into_iter().take(5).collect(),
            })
        }
        Intent::OpenNotes => Ok(VoiceAction {
            kind: "open_notes".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Opening your notes.".into(),
            spoken: "Opening your notes.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        }),
        Intent::OpenMail => Ok(VoiceAction {
            kind: "open_mail".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Opening Gmail.".into(),
            spoken: "Opening Gmail.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        }),
        Intent::OpenHome => Ok(VoiceAction {
            kind: "open_home".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Opening your dashboard.".into(),
            spoken: "Opening your dashboard.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        }),
        Intent::OpenFiles => Ok(VoiceAction {
            kind: "open_files".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Opening Files and shortcuts.".into(),
            spoken: "Opening your files.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        }),
        Intent::OpenWallpapers => Ok(VoiceAction {
            kind: "open_wallpapers".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Opening Wallpapers.".into(),
            spoken: "Opening wallpapers.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        }),
        Intent::OpenFocus => Ok(VoiceAction {
            kind: "open_focus".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Opening Focus timer.".into(),
            spoken: "Opening focus timer.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        }),
        Intent::OpenSettings => Ok(VoiceAction {
            kind: "open_settings".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Opening Settings.".into(),
            spoken: "Opening settings.".into(),
            confirm: false,
            payload: json!({}),
            candidates: vec![],
        }),
        Intent::StartFocus => Ok(VoiceAction {
            kind: "start_focus".into(),
            intent: cmd.intent.as_str().into(),
            intent_label: cmd.intent.label().into(),
            transcript: cmd.raw,
            message: "Starting your 25-minute focus timer.".into(),
            spoken: "Starting your focus timer.".into(),
            confirm: false,
            payload: json!({"minutes": 25}),
            candidates: vec![],
        }),
        Intent::ListMail => {
            let q = cmd.query.trim().to_lowercase();
            let rows: Vec<(String, String, String, String)> = core
                .db(|c| {
                    let mut s = c.prepare("SELECT account_id, thread_id, sender, subject FROM mail ORDER BY ts DESC LIMIT 40")?;
                    let v = s
                        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                        .collect::<Result<Vec<_>, _>>()?;
                    Ok(v)
                })
                .unwrap_or_default();
            let matches: Vec<VoiceMatch> = rows
                .into_iter()
                .filter(|(_, _, sender, subj)| q.is_empty() || sender.to_lowercase().contains(&q) || subj.to_lowercase().contains(&q))
                .take(5)
                .map(|(aid, tid, sender, subj)| VoiceMatch {
                    id: format!("{aid}:{tid}"),
                    kind: "mail".into(),
                    title: subj,
                    subtitle: sender,
                    target: None,
                    score: 0.9,
                })
                .collect();
            let msg = if matches.is_empty() {
                if q.is_empty() {
                    "No cached emails yet. Open Mail to connect or refresh Gmail.".into()
                } else {
                    format!("No cached emails matched \"{q}\".")
                }
            } else {
                let first = &matches[0];
                format!("Found {} email{}. Latest: \"{}\" from {}.", matches.len(), if matches.len() == 1 { "" } else { "s" }, first.title, first.subtitle)
            };
            Ok(VoiceAction {
                kind: "list_mail".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                spoken: msg.clone(),
                message: msg,
                confirm: false,
                payload: json!({"query": q}),
                candidates: matches,
            })
        }
        Intent::DaySummary => {
            let today = Local::now().format("%Y-%m-%d").to_string();
            let overdue = search_tasks(core, "", Some("overdue"), false, false)?.len();
            let due_today = search_tasks(core, "", Some("today"), false, false)?.len();
            let events = search_events(core, "", Some(&today))?.len();
            let unread: i64 = core
                .db(|c| Ok(c.query_row("SELECT COALESCE(SUM(unread),0) FROM accounts", [], |r| r.get(0))?))
                .unwrap_or(0);
            let msg = format!(
                "Today you have {due_today} task{} due, {overdue} overdue task{}, {events} calendar event{}, and {unread} unread email{}.",
                if due_today == 1 { "" } else { "s" },
                if overdue == 1 { "" } else { "s" },
                if events == 1 { "" } else { "s" },
                if unread == 1 { "" } else { "s" },
            );
            Ok(VoiceAction {
                kind: "day_summary".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                spoken: msg.clone(),
                message: msg,
                confirm: false,
                payload: json!({"overdue": overdue, "today": due_today, "events": events, "unread": unread}),
                candidates: vec![],
            })
        }
        Intent::CreateNote => {
            if cmd.query.trim().is_empty() {
                return Ok(VoiceAction {
                    kind: "none".into(),
                    intent: cmd.intent.as_str().into(),
                    intent_label: cmd.intent.label().into(),
                    transcript: cmd.raw,
                    message: "Please say what the note should say.".into(),
                    spoken: "Please say what you want in the note.".into(),
                    confirm: false,
                    payload: json!({}),
                    candidates: vec![],
                });
            }
            let title = cmd.query.split_whitespace().take(6).collect::<Vec<_>>().join(" ");
            Ok(VoiceAction {
                kind: "create_note".into(),
                intent: cmd.intent.as_str().into(),
                intent_label: cmd.intent.label().into(),
                transcript: cmd.raw,
                message: format!("Create note \"{title}\"?"),
                spoken: "Confirm to create that note.".into(),
                confirm: true,
                payload: json!({"title": title, "body": cmd.query, "checklist": [], "tags": ["voice"], "pinned": false}),
                candidates: vec![],
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
    }

    #[test]
    fn short_task_command_creates_a_task() {
        let day = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let c = parse_intent_on("task call Mum tomorrow 6pm", day).unwrap();
        assert!(matches!(c.intent, Intent::CreateTask));
        assert_eq!(c.query.to_lowercase(), "call mum");
        assert!(c.date_hint.is_some() && c.time_hint.is_some());
        assert!(!matches!(parse_intent_on("task about the installer", day).map(|c| c.intent), Some(Intent::CreateTask)));
    }

    #[test]
    fn exact_and_fuzzy_task_recognition() {
        let (c, _d) = test_core();
        let t1 = items::save(&c, "task", None, json!({"title":"Vault Studio installer","notes":"packaging","priority":"H","done":false})).unwrap();
        let _t2 = items::save(&c, "task", None, json!({"title":"Buffer API integration","notes":"social","priority":"M","done":false})).unwrap();
        let a = resolve_command(&c, "Bring up my task about the Vault Studio installer.").unwrap();
        assert_eq!(a.kind, "open_task");
        assert_eq!(a.payload["id"], t1.id);
        assert!(!a.confirm);
        let b = resolve_command(&c, "Find the task about the bufer api").unwrap();
        assert_eq!(b.kind, "open_task");
        assert_eq!(b.payload["title"], "Buffer API integration");
    }

    #[test]
    fn duplicate_titles_and_ambiguous_selection() {
        let (c, _d) = test_core();
        items::save(&c, "task", None, json!({"title":"Send invoice","notes":"client A","priority":"H","done":false})).unwrap();
        items::save(&c, "task", None, json!({"title":"Send invoice","notes":"client B","priority":"M","done":false})).unwrap();
        let a = resolve_command(&c, "open task send invoice").unwrap();
        assert_eq!(a.kind, "choose");
        assert_eq!(a.candidates.len(), 2);
        assert_eq!(parse_choice("one"), Some(0));
        assert_eq!(parse_choice("two"), Some(1));
        assert_eq!(parse_choice("3"), Some(2));
        assert_eq!(parse_choice("maybe"), None);
    }

    #[test]
    fn saved_websites_apps_and_folders() {
        let (c, _d) = test_core();
        let tmp = std::env::temp_dir().to_string_lossy().to_string();
        items::save(&c, "shortcut", None, json!({"name":"Project Website","target":"https://example.com","group":"Work"})).unwrap();
        items::save(&c, "shortcut", None, json!({"name":"Video Editing","target":tmp,"group":"Media"})).unwrap();
        let w = resolve_command(&c, "Open my project website").unwrap();
        assert_eq!(w.kind, "open_target");
        assert_eq!(w.payload["target"], "https://example.com");
        let f = resolve_command(&c, "Open my video editing folder").unwrap();
        assert_eq!(f.kind, "open_target");
        assert_eq!(f.payload["target"], tmp);
    }

    #[test]
    fn rejects_unsafe_targets_and_destructive_commands() {
        let (c, _d) = test_core();
        for bad in [
            "open https://evil.example/payload",
            "open javascript:alert(1)",
            "delete file budget.xlsx",
            "send email to boss",
            "run powershell script",
            "shutdown computer",
        ] {
            let a = resolve_command(&c, bad).unwrap();
            assert_eq!(a.kind, "blocked", "expected blocked for: {bad}, got {:?}", a);
        }
        let website = resolve_command(&c, "open website www.example.com").unwrap();
        assert_eq!(website.kind, "open_desktop");
        assert_eq!(website.payload["target"], "https://www.example.com/");
    }

    #[test]
    fn direct_desktop_commands_use_registered_targets() {
        let (c, _d) = test_core();
        let app = resolve_command(&c, "Open Calculator").unwrap();
        assert_eq!(app.kind, "open_desktop");
        assert_eq!(app.payload["target"], "app:calc.exe");
        let folder = resolve_command(&c, "Open my Downloads folder").unwrap();
        assert!(matches!(folder.kind.as_str(), "open_desktop" | "none"));
    }

    #[test]
    fn changes_require_confirmation_and_cancel_works() {
        let (c, _d) = test_core();
        items::save(&c, "task", None, json!({"title":"Pay rent","priority":"H","done":false})).unwrap();
        let done = resolve_command(&c, "Mark pay rent as complete").unwrap();
        assert_eq!(done.kind, "complete_task");
        assert!(done.confirm);
        let snz = resolve_command(&c, "Snooze pay rent for 2 hours").unwrap();
        assert_eq!(snz.kind, "snooze_task");
        assert!(snz.confirm);
        assert_eq!(snz.payload["minutes"], 120);
        let ct = resolve_command(&c, "Create a task to buy oats tomorrow at 5 pm").unwrap();
        assert_eq!(ct.kind, "create_task");
        assert!(ct.confirm);
        assert_eq!(ct.payload["hasTime"], true);
        let cn = resolve_command(&c, "Create a note about travel checklist").unwrap();
        assert_eq!(cn.kind, "create_note");
        assert!(cn.confirm);
        let cancel = resolve_command(&c, "Cancel").unwrap();
        assert_eq!(cancel.kind, "cancel");
        assert!(!cancel.confirm);
    }

    #[test]
    fn all_check_prompts_parse_correctly() {
        for (phrase, expected) in CHECK_PROMPTS {
            let parsed = parse_intent_on(phrase, today()).unwrap_or_else(|| panic!("failed to parse: {phrase}"));
            assert!(
                check_prompt_matches(expected, phrase),
                "prompt '{phrase}' expected {expected}, got {}",
                parsed.intent.as_str()
            );
        }
    }

    #[test]
    fn offline_due_filters_and_latest_work() {
        let (c, _d) = test_core();
        let td = Local::now().date_naive();
        let tmr = (td + Duration::days(1)).format("%Y-%m-%d").to_string();
        let yst = (td - Duration::days(1)).format("%Y-%m-%d").to_string();
        items::save(&c, "task", None, json!({"title":"Pack bags","due":tmr,"hasTime":false,"priority":"M","done":false})).unwrap();
        items::save(&c, "task", None, json!({"title":"Old bill","due":yst,"hasTime":false,"priority":"H","done":false})).unwrap();
        let od = resolve_command(&c, "Show overdue tasks").unwrap();
        assert_eq!(od.kind, "show_overdue");
        assert_eq!(od.candidates.len(), 1);
        assert_eq!(od.candidates[0].title, "Old bill");
        let wk = resolve_command(&c, "Find tasks due this week").unwrap();
        assert_eq!(wk.kind, "list_tasks");
        assert_eq!(wk.candidates.len(), 1);
        assert_eq!(wk.candidates[0].title, "Pack bags");
    }

    #[test]
    fn open_gmail_and_page_intents() {
        let (c, _d) = test_core();
        for (phrase, kind) in [
            ("open gmail", "open_mail"),
            ("Hey Hub, open Gmail.", "open_mail"),
            ("Okay hub! Check my inbox", "open_mail"),
            ("open my mail", "open_mail"),
            ("open dashboard", "open_home"),
            ("open shortcuts", "open_files"),
            ("open wallpapers", "open_wallpapers"),
            ("open focus timer", "open_focus"),
            ("start focus timer", "start_focus"),
            ("what's on my day", "day_summary"),
            ("open settings", "open_settings"),
        ] {
            let a = resolve_command(&c, phrase).unwrap();
            assert_eq!(a.kind, kind, "phrase '{phrase}' got '{}'", a.kind);
            assert!(!a.confirm);
        }
    }

    #[test]
    fn no_phone_intents_in_1_4() {
        // Ensure 1.4 leaves phone intents out completely (no stubs)
        let (c, _d) = test_core();
        let r = resolve_command(&c, "Call Alex").unwrap();
        assert_eq!(r.kind, "none");
        let r2 = resolve_command(&c, "Text Alex").unwrap();
        assert_eq!(r2.kind, "none");
    }
}

#[cfg(test)]
mod pc_intent_tests {
    use super::*;
    fn i(t: &str) -> (Intent, String) {
        let c = parse_intent(t).expect(t);
        (c.intent, c.query)
    }
    #[test]
    fn pc_actions_parse() {
        assert_eq!(i("show my recent downloads"), (Intent::RecentFiles, "downloads".into()));
        assert_eq!(i("what did I download"), (Intent::RecentFiles, "downloads".into()));
        assert_eq!(i("recent documents"), (Intent::RecentFiles, "files".into()));
        assert_eq!(i("how big is my downloads folder").0, Intent::AnalyseFolder);
        assert_eq!(i("analyse documents"), (Intent::AnalyseFolder, "documents".into()));
        assert_eq!(i("create a desktop shortcut to Spotify"), (Intent::CreateShortcut, "Spotify".into()));
        assert_eq!(i("make a shortcut for the streamic on my desktop").0, Intent::CreateShortcut);
        assert!(parse_intent("show recent tasks").map(|c| c.intent != Intent::RecentFiles).unwrap_or(true));
    }
}
