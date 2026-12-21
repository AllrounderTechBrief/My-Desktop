use crate::core::*;
use crate::voice::{
    classify_mic_error, mix_to_mono, play_wake_chime, resample_linear, rms_level, TARGET_RATE,
};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustpotter::{
    AudioFmt, BandPassConfig, DetectorConfig, FiltersConfig, GainNormalizationConfig, Rustpotter,
    RustpotterConfig, SampleFormat, WakewordRef, WakewordRefBuildFromBuffers, WakewordSave,
};
use serde::Serialize;
use serde_json::json;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WakeStatus {
    pub enabled: bool,
    pub listening: bool,
    pub enrolled: bool,
    pub sapi_available: bool,
    pub engine: String,
    pub sample_count: usize,
    pub wake_phrase: String,
    pub error: Option<String>,
}

pub struct WakeState {
    stop: Arc<AtomicBool>,
    listening: Arc<AtomicBool>,
    samples: Mutex<Vec<Vec<f32>>>,
    error: Mutex<Option<String>>,
    join: Mutex<Option<JoinHandle<()>>>,
}

impl Default for WakeState {
    fn default() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            listening: Arc::new(AtomicBool::new(false)),
            samples: Mutex::new(Vec::new()),
            error: Mutex::new(None),
            join: Mutex::new(None),
        }
    }
}

impl Drop for WakeState {
    fn drop(&mut self) {
        stop_listening(self);
    }
}

pub fn wake_dir(core: &Core) -> PathBuf {
    core.dir.join("wakeword")
}

pub fn wake_file(core: &Core) -> PathBuf {
    wake_dir(core).join("hey_hub.rpw")
}

#[cfg(windows)]
pub fn has_windows_sapi_recognizer() -> bool {
    use std::os::windows::process::CommandExt;
    let out = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Add-Type -AssemblyName System.Speech; ([System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers()).Count",
        ])
        .creation_flags(0x0800_0000)
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .trim()
            .parse::<usize>()
            .map(|n| n > 0)
            .unwrap_or(false),
        _ => false,
    }
}

#[cfg(not(windows))]
pub fn has_windows_sapi_recognizer() -> bool {
    false
}

pub fn encode_wav_pcm16(samples: &[f32], rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    out
}

pub fn trim_silence(samples: &[f32]) -> Vec<f32> {
    let peak = samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    let thresh = (peak * 0.12).max(0.008);
    let first = samples.iter().position(|&s| s.abs() > thresh).unwrap_or(0);
    let last = samples
        .iter()
        .rposition(|&s| s.abs() > thresh)
        .unwrap_or(samples.len().saturating_sub(1));
    if last <= first {
        return samples.to_vec();
    }
    let pad = (TARGET_RATE as usize) / 10;
    let start = first.saturating_sub(pad);
    let end = (last + 1 + pad).min(samples.len());
    samples[start..end].to_vec()
}

pub fn add_enrollment_sample(state: &WakeState, audio: Vec<f32>) -> R<usize> {
    let trimmed = trim_silence(&audio);
    if trimmed.len() < (TARGET_RATE as usize / 4) {
        return fail("Recording was too short or silent. Hold the button and say \"Hey Hub\" clearly.");
    }
    let mut g = state.samples.lock().unwrap();
    g.push(trimmed);
    Ok(g.len())
}

pub fn clear_enrollment(core: &Core, state: &WakeState) -> R<()> {
    stop_listening(state);
    state.samples.lock().unwrap().clear();
    let f = wake_file(core);
    if f.exists() {
        std::fs::remove_file(f)?;
    }
    Ok(())
}

pub fn build_wakeword_from_samples(core: &Core, state: &WakeState, phrase: &str) -> R<()> {
    let samples = state.samples.lock().unwrap().clone();
    if samples.len() < 3 {
        return fail("Please record at least 3 voice samples first.");
    }
    let mut map = HashMap::new();
    for (i, s) in samples.iter().enumerate() {
        map.insert(format!("sample_{i}"), encode_wav_pcm16(s, TARGET_RATE));
    }
    let name = if phrase.trim().is_empty() {
        "Hey Hub".to_string()
    } else {
        phrase.trim().to_string()
    };
    let ww = WakewordRef::new_from_sample_buffers(name, None, None, map, 16)
        .map_err(|e| AppErr::from(format!("Could not build wake word: {e}")))?;
    std::fs::create_dir_all(wake_dir(core))?;
    let path = wake_file(core);
    ww.save_to_file(&path.to_string_lossy())
        .map_err(|e| AppErr::from(format!("Could not save wake word: {e}")))?;
    state.samples.lock().unwrap().clear();
    Ok(())
}

pub fn status(core: &Core, state: &WakeState) -> WakeStatus {
    let sapi = has_windows_sapi_recognizer();
    let has_rpw = wake_file(core).is_file();
    let engine = if has_rpw && !sapi {
        "rustpotter".into()
    } else if sapi {
        "windows_sapi".into()
    } else {
        "none".into()
    };
    WakeStatus {
        enabled: core
            .setting("voiceAlwaysListen")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        listening: state.listening.load(Ordering::Relaxed),
        enrolled: sapi || has_rpw,
        sapi_available: sapi,
        engine,
        sample_count: state.samples.lock().unwrap().len(),
        wake_phrase: core
            .setting_str("voiceWakePhrase")
            .unwrap_or_else(|| "Hey Hub".into()),
        error: state.error.lock().unwrap().clone(),
    }
}

pub fn stop_listening(state: &WakeState) {
    state.stop.store(true, Ordering::SeqCst);
    if let Some(j) = state.join.lock().unwrap().take() {
        let _ = j.join();
    }
    state.listening.store(false, Ordering::Relaxed);
}

#[cfg(windows)]
fn spawn_sapi_wake_child(phrase: &str) -> R<std::process::Child> {
    use std::os::windows::process::CommandExt;
    let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$recs = [System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers()
if ($recs.Count -eq 0) { Write-Output 'NO_RECOGNIZER'; exit 2 }
$culture = [System.Globalization.CultureInfo]::CurrentUICulture
$picked = $recs | Where-Object { $_.Culture.Name -eq $culture.Name } | Select-Object -First 1
if (-not $picked) { $picked = $recs | Where-Object { $_.Culture.TwoLetterISOLanguageName -eq 'en' } | Select-Object -First 1 }
if (-not $picked) { $picked = $recs[0] }
$eng = New-Object System.Speech.Recognition.SpeechRecognitionEngine($picked)
$custom = ($env:MDH_WAKE_PHRASE + '').Trim()
$phrases = @('Hey Hub','Ok Hub','Okay Hub','Hey Assistant','Computer')
if ($custom -and ($phrases -notcontains $custom)) { $phrases = @($custom) + $phrases }
$choices = New-Object System.Speech.Recognition.Choices($phrases)
$gb = New-Object System.Speech.Recognition.GrammarBuilder($choices)
$gb.Culture = $picked.Culture
$eng.LoadGrammar((New-Object System.Speech.Recognition.Grammar($gb)))
$eng.SetInputToDefaultAudioDevice()
$eng.BabbleTimeout = [TimeSpan]::Zero
$eng.InitialSilenceTimeout = [TimeSpan]::Zero
$eng.add_SpeechRecognized({
  param($s, $e)
  if ($e.Result.Confidence -ge 0.65) {
    [Console]::Out.WriteLine("WAKE:$($e.Result.Text):$([math]::Round($e.Result.Confidence,2))")
    [Console]::Out.Flush()
  }
})
$eng.RecognizeAsync([System.Speech.Recognition.RecognizeMode]::Multiple)
[Console]::Out.WriteLine("READY:$($picked.Culture.Name)")
[Console]::Out.Flush()
while ($true) {
  $line = [Console]::In.ReadLine()
  if ($null -eq $line -or $line -eq 'QUIT') { break }
}
$eng.RecognizeAsyncCancel()
$eng.Dispose()
"#;
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .env("MDH_WAKE_PHRASE", phrase)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| AppErr::from(format!("Could not start Windows wake listener: {e}")))
}

pub fn build_rustpotter_config() -> RustpotterConfig {
    RustpotterConfig {
        fmt: AudioFmt {
            sample_rate: TARGET_RATE as usize,
            sample_format: SampleFormat::F32,
            channels: 1,
            ..Default::default()
        },
        detector: DetectorConfig {
            threshold: 0.34,
            avg_threshold: 0.16,
            min_scores: 2,
            ..Default::default()
        },
        filters: FiltersConfig {
            gain_normalizer: GainNormalizationConfig {
                enabled: true,
                min_gain: 0.2,
                max_gain: 2.0,
                ..Default::default()
            },
            band_pass: BandPassConfig {
                enabled: true,
                low_cutoff: 80.,
                high_cutoff: 400.,
            },
        },
    }
}

/// Starts continuous background wake-word + VAD command capture.
/// Uses Windows built-in SpeechRecognitionEngine first (zero training needed),
/// falling back to rustpotter custom `.rpw` wakeword if SAPI isn't installed.
pub fn start_listening<F>(core: Arc<Core>, state: &WakeState, on_utterance: F) -> R<()>
where
    F: Fn(Vec<f32>) + Send + Sync + 'static,
{
    stop_listening(state);
    *state.error.lock().unwrap() = None;

    let sapi_ok = has_windows_sapi_recognizer();
    let wf = wake_file(&core);
    if !sapi_ok && !wf.is_file() {
        return fail("No Windows speech recognizer found. Record 3 wake samples in Settings > Voice first.");
    }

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

    let stop = state.stop.clone();
    let stop_t = stop.clone();
    stop.store(false, Ordering::SeqCst);
    let listening_flag = state.listening.clone();
    let sample_format = config.sample_format();
    let stream_cfg: cpal::StreamConfig = config.into();
    let src_rate = stream_cfg.sample_rate.0;
    let channels = stream_cfg.channels as usize;
    let phrase = core
        .setting_str("voiceWakePhrase")
        .unwrap_or_else(|| "Hey Hub".into());

    let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(96);
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let core_err = core.clone();

    let join = std::thread::spawn(move || {
        // Optional Windows SAPI watcher thread
        let sapi_trigger = Arc::new(AtomicBool::new(false));
        #[cfg(windows)]
        let mut sapi_child_opt: Option<std::process::Child> = None;
        #[cfg(windows)]
        if sapi_ok {
            match spawn_sapi_wake_child(&phrase) {
                Ok(mut child) => {
                    if let Some(stdout) = child.stdout.take() {
                        let trig = sapi_trigger.clone();
                        std::thread::spawn(move || {
                            let reader = BufReader::new(stdout);
                            for line in reader.lines().map_while(Result::ok) {
                                if line.starts_with("WAKE:") {
                                    trig.store(true, Ordering::SeqCst);
                                }
                            }
                        });
                    }
                    sapi_child_opt = Some(child);
                }
                Err(e) => {
                    core_err.emit("voice-wake-error", json!({"message": e.msg}));
                }
            }
        }

        // Optional Rustpotter fallback detector
        let mut rp_opt: Option<(Rustpotter, usize)> = if !sapi_ok && wf.is_file() {
            let cfg = build_rustpotter_config();
            Rustpotter::new(&cfg).ok().and_then(|mut d| {
                if d.add_wakeword_from_file("hey_hub", &wf.to_string_lossy()).is_ok() {
                    let fl = d.get_samples_per_frame();
                    Some((d, fl))
                } else {
                    None
                }
            })
        } else {
            None
        };

        let push = move |raw: Vec<f32>| {
            let mono = mix_to_mono(&raw, channels);
            if !mono.is_empty() {
                let _ = tx.try_send(mono);
            }
        };
        let err_fn = {
            let c = core_err.clone();
            move |err: cpal::StreamError| {
                let (_, msg) = classify_mic_error(&err.to_string());
                c.emit("voice-wake-error", json!({"message": msg}));
            }
        };

        let stream_res = match sample_format {
            cpal::SampleFormat::F32 => {
                let mut push = push.clone();
                device.build_input_stream(&stream_cfg, move |d: &[f32], _| push(d.to_vec()), err_fn, None)
            }
            cpal::SampleFormat::I16 => {
                let mut push = push.clone();
                device.build_input_stream(
                    &stream_cfg,
                    move |d: &[i16], _| push(d.iter().map(|&v| v as f32 / i16::MAX as f32).collect()),
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let mut push = push.clone();
                device.build_input_stream(
                    &stream_cfg,
                    move |d: &[u16], _| push(d.iter().map(|&v| (v as f32 - 32768.0) / 32768.0).collect()),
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
                #[cfg(windows)]
                if let Some(mut c) = sapi_child_opt {
                    let _ = c.kill();
                }
                return;
            }
        };
        if let Err(e) = stream.play() {
            let (_, msg) = classify_mic_error(&e.to_string());
            let _ = ready_tx.send(Err(msg));
            #[cfg(windows)]
            if let Some(mut c) = sapi_child_opt {
                let _ = c.kill();
            }
            return;
        }
        listening_flag.store(true, Ordering::Relaxed);
        let _ = ready_tx.send(Ok(()));

        // Rolling 1.2s mono ring buffer at src_rate so continuous "Hey Hub, open Gmail" isn't clipped
        let pre_cap = (src_rate as usize * 12) / 10;
        let mut pre_ring: VecDeque<f32> = VecDeque::with_capacity(pre_cap + 4096);
        let mut rp_ring: Vec<f32> = Vec::new();
        let mut capturing = false;
        let mut cmd_mono: Vec<f32> = Vec::new();
        let mut heard_speech = false;
        let mut silent_samples: usize = 0;
        let mut noise_floor = 0.008f32;
        let mut lvl_tick = 0u32;

        while !stop_t.load(Ordering::Relaxed) {
            match rx.recv_timeout(std::time::Duration::from_millis(60)) {
                Ok(mono_chunk) => {
                    let lvl = rms_level(&mono_chunk);
                    if capturing {
                        cmd_mono.extend_from_slice(&mono_chunk);
                        lvl_tick = lvl_tick.wrapping_add(1);
                        if lvl_tick.is_multiple_of(2) {
                            core.emit("voice-level", json!({"level": (lvl * 6.0).min(1.0)}));
                        }
                        if !heard_speech {
                            let thresh = (noise_floor * 2.3).max(0.014);
                            if lvl > thresh && cmd_mono.len() > (src_rate as usize / 6) {
                                heard_speech = true;
                                silent_samples = 0;
                            }
                        } else {
                            let thresh = (noise_floor * 1.9).max(0.011);
                            if lvl > thresh {
                                silent_samples = 0;
                            } else {
                                silent_samples += mono_chunk.len();
                            }
                        }
                        let done_silence =
                            heard_speech && silent_samples >= (src_rate as usize * 75 / 100);
                        let done_timeout = !heard_speech && cmd_mono.len() >= (src_rate as usize * 5);
                        let done_max = cmd_mono.len() >= (src_rate as usize * 10);
                        if done_silence || done_timeout || done_max {
                            let raw_utt = std::mem::take(&mut cmd_mono);
                            capturing = false;
                            heard_speech = false;
                            silent_samples = 0;
                            sapi_trigger.store(false, Ordering::SeqCst);
                            if let Some((ref mut det, _)) = rp_opt {
                                det.reset();
                            }
                            let utt_16k = resample_linear(&raw_utt, src_rate, TARGET_RATE);
                            if utt_16k.len() >= (TARGET_RATE as usize / 3) {
                                on_utterance(utt_16k);
                            } else {
                                core.emit("voice-wake-idle", json!({}));
                            }
                        }
                    } else {
                        noise_floor = noise_floor * 0.96 + lvl * 0.04;
                        for &s in &mono_chunk {
                            if pre_ring.len() >= pre_cap {
                                pre_ring.pop_front();
                            }
                            pre_ring.push_back(s);
                        }
                        let mut triggered = sapi_trigger.swap(false, Ordering::SeqCst);
                        if !triggered {
                            if let Some((ref mut det, frame_len)) = rp_opt {
                                let c16 = resample_linear(&mono_chunk, src_rate, TARGET_RATE);
                                rp_ring.extend_from_slice(&c16);
                                while rp_ring.len() >= frame_len {
                                    let frame: Vec<f32> = rp_ring.drain(..frame_len).collect();
                                    if det.process_samples(frame).is_some() {
                                        triggered = true;
                                        rp_ring.clear();
                                        break;
                                    }
                                }
                            }
                        }
                        if triggered {
                            play_wake_chime();
                            core.emit("voice-wake-detected", json!({"phrase": phrase}));
                            capturing = true;
                            cmd_mono.clear();
                            // Keep last ~0.45s from pre_ring in case user said "Hey Hub, open Gmail" without pausing
                            let tail = (src_rate as usize * 45) / 100;
                            let skip = pre_ring.len().saturating_sub(tail);
                            cmd_mono.extend(pre_ring.iter().skip(skip).copied());
                            heard_speech = false;
                            silent_samples = 0;
                        }
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if !capturing && sapi_trigger.swap(false, Ordering::SeqCst) {
                        play_wake_chime();
                        core.emit("voice-wake-detected", json!({"phrase": phrase}));
                        capturing = true;
                        cmd_mono.clear();
                        heard_speech = false;
                        silent_samples = 0;
                    }
                }
                Err(_) => break,
            }
        }
        listening_flag.store(false, Ordering::Relaxed);
        drop(stream);
        #[cfg(windows)]
        if let Some(mut child) = sapi_child_opt {
            let _ = child.kill();
            let _ = child.wait();
        }
    });

    match ready_rx.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(Ok(())) => {
            *state.join.lock().unwrap() = Some(join);
            Ok(())
        }
        Ok(Err(msg)) => {
            let _ = join.join();
            *state.error.lock().unwrap() = Some(msg.clone());
            fail(msg)
        }
        Err(_) => {
            stop.store(true, Ordering::SeqCst);
            fail("Microphone did not start in time.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_encoding_and_silence_trim_work() {
        let mut s = vec![0.0f32; 4000];
        s.extend(vec![0.4f32; 8000]);
        s.extend(vec![0.0f32; 4000]);
        let trimmed = trim_silence(&s);
        assert!(trimmed.len() < s.len());
        assert!(trimmed.len() >= 8000);
        let wav = encode_wav_pcm16(&trimmed, TARGET_RATE);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(wav.len(), 44 + trimmed.len() * 2);
    }

    #[test]
    fn rustpotter_config_enables_gain_normalizer() {
        let cfg = build_rustpotter_config();
        assert!(cfg.filters.gain_normalizer.enabled);
        assert!(cfg.detector.threshold < 0.40);
    }
}
