use crate::core::*;
use crate::desktop;
use crate::items;
use crate::voice_intent;
use crate::voice_models;
use chrono::{Duration, Utc};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub const TARGET_RATE: u32 = 16_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicStatus {
    pub available: bool,
    pub name: Option<String>,
    pub error_kind: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub model_id: String,
    pub prompt: String,
    pub expected_intent: String,
    pub transcript: String,
    pub detected_intent: String,
    pub understood: bool,
}

struct CaptureHandle {
    stop: Arc<AtomicBool>,
    mono: Arc<Mutex<Vec<f32>>>,
    src_rate: u32,
    error: Arc<Mutex<Option<String>>>,
    join: Option<JoinHandle<()>>,
}

struct CachedModel {
    id: String,
    ctx: WhisperContext,
}

pub struct VoiceState {
    capture: Mutex<Option<CaptureHandle>>,
    last_audio: Mutex<Vec<f32>>,
    model: Mutex<Option<CachedModel>>,
    cancelled: AtomicBool,
}

impl Default for VoiceState {
    fn default() -> Self {
        Self {
            capture: Mutex::new(None),
            last_audio: Mutex::new(Vec::new()),
            model: Mutex::new(None),
            cancelled: AtomicBool::new(false),
        }
    }
}

pub fn classify_mic_error(err: &str) -> (&'static str, String) {
    let l = err.to_lowercase();
    if l.contains("access is denied")
        || l.contains("permission")
        || l.contains("unauthorized")
        || l.contains("0x80070005")
        || l.contains("privacy")
        || l.contains("denied")
    {
        (
            "permission_denied",
            "Microphone access is turned off in Windows. Open Microphone privacy settings and allow desktop apps to access your microphone.".into(),
        )
    } else if l.contains("no device")
        || l.contains("no input")
        || l.contains("not found")
        || l.contains("0x80070490")
        || l.contains("no default")
    {
        (
            "no_microphone",
            "No microphone was found on this PC. Plug in a microphone and check Windows Sound settings.".into(),
        )
    } else {
        ("device_error", format!("Could not start the microphone: {err}"))
    }
}

pub fn mic_status() -> MicStatus {
    let host = cpal::default_host();
    let Some(device) = host.default_input_device() else {
        let (k, m) = classify_mic_error("no input device found");
        return MicStatus {
            available: false,
            name: None,
            error_kind: Some(k.into()),
            message: m,
        };
    };
    let name = device.name().ok();
    match device.default_input_config() {
        Ok(_) => MicStatus {
            available: true,
            name,
            error_kind: None,
            message: "Microphone is ready.".into(),
        },
        Err(e) => {
            let (k, m) = classify_mic_error(&e.to_string());
            MicStatus {
                available: false,
                name,
                error_kind: Some(k.into()),
                message: m,
            }
        }
    }
}

pub fn mix_to_mono(input: &[f32], channels: usize) -> Vec<f32> {
    if input.is_empty() || channels == 0 {
        return Vec::new();
    }
    if channels == 1 {
        return input.to_vec();
    }
    let frames = input.len() / channels;
    let mut mono = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut sum = 0.0f32;
        for ch in 0..channels {
            sum += input[f * channels + ch];
        }
        mono.push(sum / channels as f32);
    }
    mono
}

pub fn resample_linear(mono: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if mono.is_empty() || src_rate == 0 || src_rate == dst_rate {
        return mono.to_vec();
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let out_len = ((mono.len() as f64) / ratio).round() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = mono.get(idx).copied().unwrap_or(0.0);
        let b = mono.get(idx + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

pub fn downmix_resample(input: &[f32], channels: usize, src_rate: u32, dst_rate: u32) -> Vec<f32> {
    let mono = mix_to_mono(input, channels);
    resample_linear(&mono, src_rate, dst_rate)
}

pub fn rms_level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples.iter().map(|s| s * s).sum();
    (sum / samples.len() as f32).sqrt().min(1.0)
}

/// Boosts quiet laptop microphone captures safely without amplifying pure silence.
pub fn normalize_audio(samples: &[f32]) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let peak = samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    let rms = rms_level(samples);
    if rms < 0.002 || peak < 0.005 {
        return samples.to_vec();
    }
    let gain = if peak < 0.45 {
        (0.68 / peak).min(18.0)
    } else {
        1.0
    };
    if (gain - 1.0).abs() < 0.05 {
        return samples.to_vec();
    }
    samples.iter().map(|&s| (s * gain).clamp(-0.98, 0.98)).collect()
}

pub fn play_wake_chime() {
    #[cfg(windows)]
    std::thread::spawn(|| {
        unsafe {
            #[link(name = "kernel32")]
            extern "system" {
                fn Beep(dw_freq: u32, dw_duration: u32) -> i32;
            }
            Beep(659, 60);
            Beep(987, 85);
        }
    });
}

pub fn start_recording(state: &VoiceState, core: Arc<Core>) -> R<()> {
    start_recording_inner(state, core, false)
}

pub fn start_recording_vad(state: &VoiceState, core: Arc<Core>) -> R<()> {
    start_recording_inner(state, core, true)
}

fn start_recording_inner(state: &VoiceState, core: Arc<Core>, auto_vad: bool) -> R<()> {
    let _ = stop_recording_raw(state);
    state.cancelled.store(false, Ordering::SeqCst);

    let host = cpal::default_host();
    let Some(device) = host.default_input_device() else {
        let (_, msg) = classify_mic_error("no input device found");
        return fail(msg);
    };
    let config = match device.default_input_config() {
        Ok(c) => c,
        Err(e) => {
            let (_, msg) = classify_mic_error(&e.to_string());
            return fail(msg);
        }
    };

    let stop = Arc::new(AtomicBool::new(false));
    let mono = Arc::new(Mutex::new(Vec::<f32>::with_capacity(48_000 * 12)));
    let error = Arc::new(Mutex::new(None::<String>));

    let stop_t = stop.clone();
    let mono_t = mono.clone();
    let error_t = error.clone();
    let sample_format = config.sample_format();
    let stream_cfg: cpal::StreamConfig = config.into();
    let src_rate = stream_cfg.sample_rate.0;
    let channels = stream_cfg.channels as usize;

    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

    let join = std::thread::spawn(move || {
        let s_cb = mono_t.clone();
        let e_cb = error_t.clone();
        let core_cb = core.clone();
        let stop_cb = stop_t.clone();
        let mut chunk_count = 0u32;
        let mut noise_floor = 0.008f32;
        let mut heard_speech = false;
        let mut silent_frames = 0usize;
        let mut vad_done = false;

        let push = move |raw: Vec<f32>| {
            let m = mix_to_mono(&raw, channels);
            if m.is_empty() {
                return;
            }
            let lvl = rms_level(&m);
            let total_len = {
                let mut buf = s_cb.lock().unwrap();
                if buf.len() < src_rate as usize * 30 {
                    buf.extend_from_slice(&m);
                }
                buf.len()
            };
            chunk_count = chunk_count.wrapping_add(1);
            if chunk_count.is_multiple_of(2) {
                core_cb.emit("voice-level", json!({"level": (lvl * 6.0).min(1.0)}));
            }
            if auto_vad && !vad_done {
                if !heard_speech {
                    noise_floor = noise_floor * 0.92 + lvl * 0.08;
                    let thresh = (noise_floor * 2.4).max(0.014);
                    if lvl > thresh && total_len > (src_rate as usize / 8) {
                        heard_speech = true;
                        silent_frames = 0;
                    } else if total_len >= (src_rate as usize * 6) {
                        vad_done = true;
                        stop_cb.store(true, Ordering::SeqCst);
                        core_cb.emit("voice-vad-ready", json!({}));
                    }
                } else {
                    let thresh = (noise_floor * 2.0).max(0.011);
                    if lvl > thresh {
                        silent_frames = 0;
                    } else {
                        silent_frames += m.len();
                    }
                    let end_silence = silent_frames >= (src_rate as usize * 80 / 100);
                    let end_max = total_len >= (src_rate as usize * 12);
                    if end_silence || end_max {
                        vad_done = true;
                        stop_cb.store(true, Ordering::SeqCst);
                        core_cb.emit("voice-vad-ready", json!({}));
                    }
                }
            }
        };

        let err_fn = {
            let e_cb = e_cb.clone();
            move |err: cpal::StreamError| {
                let (_, msg) = classify_mic_error(&err.to_string());
                if let Ok(mut g) = e_cb.lock() {
                    *g = Some(msg);
                }
            }
        };

        let stream_res = match sample_format {
            cpal::SampleFormat::F32 => {
                let mut push = push.clone();
                device.build_input_stream(&stream_cfg, move |data: &[f32], _| push(data.to_vec()), err_fn, None)
            }
            cpal::SampleFormat::I16 => {
                let mut push = push.clone();
                device.build_input_stream(
                    &stream_cfg,
                    move |data: &[i16], _| {
                        let f: Vec<f32> = data.iter().map(|&v| v as f32 / i16::MAX as f32).collect();
                        push(f);
                    },
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let mut push = push.clone();
                device.build_input_stream(
                    &stream_cfg,
                    move |data: &[u16], _| {
                        let f: Vec<f32> = data.iter().map(|&v| (v as f32 - 32768.0) / 32768.0).collect();
                        push(f);
                    },
                    err_fn,
                    None,
                )
            }
            _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
        };

        let stream = match stream_res {
            Ok(s) => s,
            Err(e) => {
                let (_, msg) = classify_mic_error(&e.to_string());
                let _ = ready_tx.send(Err(msg));
                return;
            }
        };
        if let Err(e) = stream.play() {
            let (_, msg) = classify_mic_error(&e.to_string());
            let _ = ready_tx.send(Err(msg));
            return;
        }
        let _ = ready_tx.send(Ok(()));

        while !stop_t.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        drop(stream);
    });

    match ready_rx.recv_timeout(std::time::Duration::from_secs(4)) {
        Ok(Ok(())) => {
            *state.capture.lock().unwrap() = Some(CaptureHandle {
                stop,
                mono,
                src_rate,
                error,
                join: Some(join),
            });
            Ok(())
        }
        Ok(Err(msg)) => {
            let _ = join.join();
            fail(msg)
        }
        Err(_) => {
            stop.store(true, Ordering::SeqCst);
            fail("Microphone did not start in time. Check your Windows Microphone settings.")
        }
    }
}

fn stop_recording_raw(state: &VoiceState) -> R<Vec<f32>> {
    let mut cap = state.capture.lock().unwrap().take();
    let Some(ref mut h) = cap else {
        return Ok(Vec::new());
    };
    h.stop.store(true, Ordering::SeqCst);
    if let Some(j) = h.join.take() {
        let _ = j.join();
    }
    if let Some(err) = h.error.lock().unwrap().take() {
        return fail(err);
    }
    let raw_mono = std::mem::take(&mut *h.mono.lock().unwrap());
    Ok(resample_linear(&raw_mono, h.src_rate, TARGET_RATE))
}

pub fn stop_and_capture(state: &VoiceState) -> R<Vec<f32>> {
    let audio = stop_recording_raw(state)?;
    *state.last_audio.lock().unwrap() = audio.clone();
    Ok(audio)
}

pub fn cancel(state: &VoiceState) {
    state.cancelled.store(true, Ordering::SeqCst);
    let _ = stop_recording_raw(state);
    state.last_audio.lock().unwrap().clear();
}

pub fn is_cancelled(state: &VoiceState) -> bool {
    state.cancelled.load(Ordering::SeqCst)
}

pub fn unload_model(state: &VoiceState) {
    *state.model.lock().unwrap() = None;
}

pub fn transcribe_with_model(
    state: &VoiceState,
    core: &Core,
    model_id: &str,
    language: &str,
    audio: &[f32],
) -> R<String> {
    if audio.len() < (TARGET_RATE as usize / 5) {
        return Ok(String::new());
    }
    let norm_audio = normalize_audio(audio);
    let path = voice_models::verified_path(core, model_id)?;

    let mut guard = state.model.lock().unwrap();
    let need_load = guard.as_ref().map(|m| m.id != model_id).unwrap_or(true);
    if need_load {
        let ctx = WhisperContext::new_with_params(&path, WhisperContextParameters::default())
            .map_err(|e| AppErr::from(format!("Could not load speech model: {e}")))?;
        *guard = Some(CachedModel {
            id: model_id.into(),
            ctx,
        });
    }
    let ctx = &guard.as_ref().unwrap().ctx;
    let mut wstate = ctx
        .create_state()
        .map_err(|e| AppErr::from(format!("Could not prepare speech recogniser: {e}")))?;

    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 6))
        .unwrap_or(2) as i32;
    params.set_n_threads(threads);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_no_context(true);
    params.set_initial_prompt("Hey Hub, open Gmail, open mail, show overdue tasks, calendar, notes, files, focus timer, settings, weather, create task, remind me.");
    if !language.is_empty() && language != "auto" {
        params.set_language(Some(language));
    }

    wstate
        .full(params, &norm_audio)
        .map_err(|e| AppErr::from(format!("Transcription failed: {e}")))?;

    let n = wstate.full_n_segments();
    let mut out = String::new();
    for i in 0..n {
        if let Some(seg) = wstate.get_segment(i) {
            if let Ok(t) = seg.to_str_lossy() {
                out.push_str(&t);
                out.push(' ');
            }
        }
    }
    let cleaned = voice_intent::clean_transcript(&out);
    let low = cleaned.to_lowercase();
    if matches!(
        low.as_str(),
        "[blank_audio]" | "(silence)" | "[silence]" | "thank you for watching" | "you" | "blank audio" | "thanks for watching"
    ) {
        return Ok(String::new());
    }
    Ok(cleaned)
}

pub fn check_last_audio(
    state: &VoiceState,
    core: &Core,
    prompt_index: usize,
    model_ids: &[String],
) -> R<Vec<CheckResult>> {
    let Some((prompt, expected)) = voice_intent::CHECK_PROMPTS.get(prompt_index) else {
        return fail("Invalid voice check prompt index");
    };
    let audio = state.last_audio.lock().unwrap().clone();
    if audio.is_empty() {
        return fail("No recording found. Hold the record button, say the phrase, and release.");
    }
    let lang = core.setting_str("voiceLanguage").unwrap_or_else(|| "en".into());
    let mut results = Vec::new();
    for mid in model_ids {
        let transcript = transcribe_with_model(state, core, mid, &lang, &audio)?;
        let detected = voice_intent::parse_intent(&transcript)
            .map(|c| c.intent.as_str().to_string())
            .unwrap_or_default();
        let understood = voice_intent::check_prompt_matches(expected, &transcript);
        results.push(CheckResult {
            model_id: mid.clone(),
            prompt: (*prompt).into(),
            expected_intent: (*expected).into(),
            transcript,
            detected_intent: detected,
            understood,
        });
    }
    state.last_audio.lock().unwrap().clear();
    Ok(results)
}

/// Applies confirmed voice write actions to SQLite and returns undo metadata.
pub fn execute_confirmed(core: &Core, action_kind: &str, payload: &Value) -> R<Value> {
    match action_kind {
        "create_shortcut" => {
            let target = payload["target"].as_str().ok_or_else(|| AppErr::from("Missing shortcut target"))?;
            let label = payload["label"].as_str().unwrap_or("Shortcut");
            let path = desktop::create_desktop_shortcut(target, label)?;
            let p = path.to_string_lossy().into_owned();
            Ok(json!({"ok": true, "message": format!("Shortcut to {label} added to your desktop."), "spoken": "Shortcut created.", "undo": {"kind": "delete_shortcut", "path": p}}))
        }
        "create_task" | "create_reminder" => {
            let it = items::save(core, "task", None, payload.clone())?;
            Ok(json!({
                "ok": true,
                "message": format!("Task \"{}\" created.", it.data["title"].as_str().unwrap_or("")),
                "spoken": "Task created.",
                "undo": {"kind": "delete_item", "id": it.id},
                "item": it
            }))
        }
        "create_note" => {
            let it = items::save(core, "note", None, payload.clone())?;
            Ok(json!({
                "ok": true,
                "message": format!("Note \"{}\" saved.", it.data["title"].as_str().unwrap_or("")),
                "spoken": "Note created.",
                "undo": {"kind": "delete_item", "id": it.id},
                "item": it
            }))
        }
        "complete_task" => {
            let id = payload["id"]
                .as_str()
                .ok_or_else(|| AppErr::from("Missing task ID"))?;
            let it = items::complete(core, id, true)?;
            Ok(json!({
                "ok": true,
                "message": format!("Marked \"{}\" complete.", it.data["title"].as_str().unwrap_or("")),
                "spoken": "Task marked complete.",
                "undo": {"kind": "uncomplete_task", "id": it.id},
                "item": it
            }))
        }
        "snooze_task" => {
            let id = payload["id"]
                .as_str()
                .ok_or_else(|| AppErr::from("Missing task ID"))?;
            let mins = payload["minutes"].as_i64().unwrap_or(60).clamp(5, 7 * 24 * 60);
            let old_item = core
                .db(|c| items::get(c, id))?
                .ok_or_else(|| AppErr::from("Task not found"))?;
            let prev_snooze = old_item.data.get("snoozeUntil").cloned().unwrap_or(Value::Null);
            let mut data = old_item.data.clone();
            let until = (Utc::now() + Duration::minutes(mins))
                .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                .to_string();
            data["snoozeUntil"] = json!(until);
            let it = items::save(core, "task", Some(id.into()), data)?;
            Ok(json!({
                "ok": true,
                "message": format!("Snoozed \"{}\".", it.data["title"].as_str().unwrap_or("")),
                "spoken": "Task snoozed.",
                "undo": {"kind": "restore_snooze", "id": it.id, "prev": prev_snooze},
                "item": it
            }))
        }
        _ => fail("Unsupported voice action"),
    }
}

/// Executes only non-destructive desktop actions that have already been
/// resolved by the deterministic parser or validated assistant tool registry.
pub fn execute_action(_core: &Core, action_kind: &str, payload: &Value) -> R<Value> {
    match action_kind {
        "open_desktop" => {
            let target = payload["target"].as_str().ok_or_else(|| AppErr::from("Missing desktop target"))?;
            let opened = desktop::open_target(target)?;
            let label = payload["label"].as_str().unwrap_or("target");
            Ok(json!({"ok": true, "message": format!("Opened {label}."), "spoken": format!("Opened {label}."), "target": opened}))
        }
        _ => fail("Unsupported desktop action"),
    }
}

pub fn undo_action(core: &Core, undo: &Value) -> R<String> {
    match undo["kind"].as_str().unwrap_or("") {
        "delete_item" => {
            let id = undo["id"]
                .as_str()
                .ok_or_else(|| AppErr::from("Missing item ID"))?;
            items::delete(core, id)?;
            Ok("Undone: removed item.".into())
        }
        "uncomplete_task" => {
            let id = undo["id"]
                .as_str()
                .ok_or_else(|| AppErr::from("Missing task ID"))?;
            items::complete(core, id, false)?;
            Ok("Undone: task reopened.".into())
        }
        "restore_snooze" => {
            let id = undo["id"]
                .as_str()
                .ok_or_else(|| AppErr::from("Missing task ID"))?;
            let old = core
                .db(|c| items::get(c, id))?
                .ok_or_else(|| AppErr::from("Task not found"))?;
            let mut data = old.data;
            data["snoozeUntil"] = undo["prev"].clone();
            items::save(core, "task", Some(id.into()), data)?;
            Ok("Undone: snooze cleared.".into())
        }
        "delete_shortcut" => {
            desktop::remove_created_shortcut(undo["path"].as_str().unwrap_or(""))?;
            Ok("Undone: shortcut removed from your desktop.".into())
        }
        _ => fail("Nothing to undo."),
    }
}

#[cfg(windows)]
pub fn open_mic_settings() -> R<()> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe")
        .arg("ms-settings:privacy-microphone")
        .creation_flags(0x0800_0000)
        .spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn open_mic_settings() -> R<()> {
    fail("Windows only")
}

#[cfg(windows)]
pub fn speak(text: &str) {
    let t = text.trim().to_string();
    if t.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let script = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak($env:MDH_SPEAK_TEXT)";
        let _ = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("MDH_SPEAK_TEXT", t)
            .creation_flags(0x0800_0000)
            .status();
    });
}

#[cfg(not(windows))]
pub fn speak(_text: &str) {}

#[cfg(test)]
pub fn parse_wav_pcm16(bytes: &[u8]) -> R<Vec<f32>> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return fail("Invalid WAV file");
    }
    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut rate = TARGET_RATE;
    let mut bits = 16u16;
    let mut data_slice: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
        pos += 8;
        if pos + size > bytes.len() {
            break;
        }
        if id == b"fmt " && size >= 16 {
            channels = u16::from_le_bytes([bytes[pos + 2], bytes[pos + 3]]);
            rate = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]);
            bits = u16::from_le_bytes([bytes[pos + 14], bytes[pos + 15]]);
        } else if id == b"data" {
            data_slice = Some(&bytes[pos..pos + size]);
        }
        pos += size + (size & 1);
    }
    if bits != 16 {
        return fail("Only 16-bit PCM WAV is supported");
    }
    let data = data_slice.ok_or_else(|| AppErr::from("WAV has no audio data"))?;
    let f32s: Vec<f32> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / i16::MAX as f32)
        .collect();
    Ok(downmix_resample(&f32s, channels as usize, rate, TARGET_RATE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    #[test]
    fn mic_error_classification_plain_messages() {
        let (k1, m1) = classify_mic_error("Access is denied. (0x80070005)");
        assert_eq!(k1, "permission_denied");
        assert!(m1.to_lowercase().contains("privacy"));
        let (k2, m2) = classify_mic_error("No input device found");
        assert_eq!(k2, "no_microphone");
        assert!(m2.to_lowercase().contains("no microphone"));
    }

    #[test]
    fn downmix_and_resample_16k() {
        let stereo_32k: Vec<f32> = vec![0.5; 64];
        let out = downmix_resample(&stereo_32k, 2, 32_000, 16_000);
        assert_eq!(out.len(), 16);
        assert!((out[0] - 0.5).abs() < 0.01);
    }

    #[test]
    fn normalize_boosts_quiet_speech_but_keeps_silence() {
        let quiet = vec![0.02f32; 800];
        let boosted = normalize_audio(&quiet);
        assert!(boosted[0] > 0.3);
        let silence = vec![0.0005f32; 800];
        let kept = normalize_audio(&silence);
        assert!((kept[0] - 0.0005).abs() < 0.0001);
    }

    #[test]
    fn confirmed_actions_and_undo_roundtrip() {
        let (c, _d) = test_core();
        let created = execute_confirmed(&c, "create_task", &json!({"title":"Buy tea","done":false,"priority":"M"})).unwrap();
        assert_eq!(created["ok"], true);
        assert_eq!(items::list(&c, "task").unwrap().len(), 1);
        let id = created["item"]["id"].as_str().unwrap().to_string();

        let done = execute_confirmed(&c, "complete_task", &json!({"id":id})).unwrap();
        assert_eq!(done["item"]["data"]["done"], true);
        undo_action(&c, &done["undo"]).unwrap();
        assert_eq!(items::list(&c, "task").unwrap()[0].data["done"], false);

        let snz = execute_confirmed(&c, "snooze_task", &json!({"id":id,"minutes":60})).unwrap();
        assert!(snz["item"]["data"]["snoozeUntil"].is_string());
        undo_action(&c, &snz["undo"]).unwrap();
        assert!(items::list(&c, "task").unwrap()[0].data["snoozeUntil"].is_null());

        undo_action(&c, &created["undo"]).unwrap();
        assert!(items::list(&c, "task").unwrap().is_empty());
    }

    #[test]
    fn wav_parser_rejects_invalid_and_parses_valid() {
        assert!(parse_wav_pcm16(b"not a wav").is_err());
        let mut wav = Vec::new();
        let pcm_len = 32u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + pcm_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&32000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&pcm_len.to_le_bytes());
        for _ in 0..16 {
            wav.extend_from_slice(&16383i16.to_le_bytes());
        }
        let samples = parse_wav_pcm16(&wav).unwrap();
        assert_eq!(samples.len(), 16);
        assert!((samples[0] - 0.5).abs() < 0.01);
    }
}
