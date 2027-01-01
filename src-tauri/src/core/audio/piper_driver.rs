//! Offline Latin American Spanish TTS driver and low-latency PCM beep generator.
//!
//! Prefers local Piper TTS (`assets/piper/piper.exe` + `*.onnx` model) when installed,
//! and falls back seamlessly to Windows' built-in offline `System.Speech.Synthesis`
//! preferring Spanish Latin American voices (`es-MX`, `es-AR`, `es-US`, `es-CO`, `es-CL`, `es-ES`).

use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledVoiceInfo {
    pub id: String,
    pub label: String,
    pub locale: String,
    pub file_name: String,
}

#[derive(Debug, Clone)]
pub enum TtsBackend {
    Piper {
        exe_path: PathBuf,
        model_path: PathBuf,
        voice_id: String,
        use_cache: bool,
    },
    WindowsSapi {
        use_cache: bool,
    },
}

impl TtsBackend {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Piper { use_cache: true, .. } => "George (ElevenLabs Caché + fallback Piper)",
            Self::Piper { use_cache: false, .. } => "Piper TTS Offline",
            Self::WindowsSapi { use_cache: true } => "George (ElevenLabs Caché + fallback SAPI)",
            Self::WindowsSapi { use_cache: false } => "Windows SAPI Offline (Español)",
        }
    }

    pub fn voice_id(&self) -> Option<&str> {
        match self {
            Self::Piper { voice_id, .. } => Some(voice_id.as_str()),
            Self::WindowsSapi { use_cache: true } => Some("elevenlabs_cache_george"),
            Self::WindowsSapi { use_cache: false } => None,
        }
    }
}

fn piper_candidate_dirs() -> Vec<PathBuf> {
    let appdata_piper = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("R3ETelemetry").join("piper"))
        .unwrap_or_default();
    vec![
        appdata_piper,
        PathBuf::from("assets/piper"),
        PathBuf::from("src-tauri/assets/piper"),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("assets/piper")))
            .unwrap_or_default(),
    ]
}

fn format_voice_label(stem: &str) -> (String, String) {
    match stem {
        "es_MX-ald-medium" => (
            "Ald — Español Latino (México · Media)".to_string(),
            "es-MX".to_string(),
        ),
        "es_MX-ald-x_low" => (
            "Ald — Español Latino (México · Ultra rápida)".to_string(),
            "es-MX".to_string(),
        ),
        "es_ES-davefx-medium" => (
            "DaveFX — Español Masculino (Media)".to_string(),
            "es-ES".to_string(),
        ),
        "es_ES-carlfm-medium" => (
            "CarlFM — Español Masculino (Media)".to_string(),
            "es-ES".to_string(),
        ),
        _ => {
            let locale = if stem.starts_with("es_MX") {
                "es-MX"
            } else if stem.starts_with("es_AR") {
                "es-AR"
            } else if stem.starts_with("es_ES") {
                "es-ES"
            } else {
                "es"
            };
            (stem.replace('_', " "), locale.to_string())
        }
    }
}

fn voice_sort_rank(id: &str) -> (u8, u8, &str) {
    let locale_rank = if id.starts_with("es_MX") {
        0
    } else if id.starts_with("es_AR") || id.starts_with("es_CO") || id.starts_with("es_CL") {
        1
    } else {
        2
    };
    let quality_rank = if id.contains("medium") || id.contains("high") {
        0
    } else {
        1
    };
    (locale_rank, quality_rank, id)
}

/// Lists all installed local Piper `.onnx` voices sorted with Latin American voices first.
pub fn list_installed_voices() -> Vec<InstalledVoiceInfo> {
    let mut found: Vec<InstalledVoiceInfo> = Vec::new();
    for dir in piper_candidate_dirs() {
        if dir.as_os_str().is_empty() || !dir.is_dir() || !dir.join("piper.exe").is_file() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) != Some("onnx") {
                    continue;
                }
                let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if found.iter().any(|v| v.id == stem) {
                    continue;
                }
                let file_name = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                let (label, locale) = format_voice_label(stem);
                found.push(InstalledVoiceInfo {
                    id: stem.to_string(),
                    label,
                    locale,
                    file_name,
                });
            }
        }
    }
    found.sort_by(|a, b| voice_sort_rank(&a.id).cmp(&voice_sort_rank(&b.id)));
    found
}

/// Detects an installed local Piper TTS binary + `.onnx` model (honoring `preferred_voice` if set),
/// otherwise returns Windows SAPI.
pub fn detect_tts_backend(preferred_voice: Option<&str>) -> TtsBackend {
    let dirs = piper_candidate_dirs();
    let pref_trimmed = preferred_voice.map(str::trim).filter(|s| !s.is_empty());

    // Special virtual voice: George ElevenLabs local WAV cache (with best Piper voice as fallback)
    if pref_trimmed == Some("elevenlabs_cache_george")
        || (pref_trimmed.is_none() && count_cached_wavs() > 0)
    {
        let voices = list_installed_voices();
        if let Some(best) = voices.first() {
            for dir in &dirs {
                let exe = dir.join("piper.exe");
                let model = dir.join(&best.file_name);
                if exe.is_file() && model.is_file() {
                    return TtsBackend::Piper {
                        exe_path: exe,
                        model_path: model,
                        voice_id: "elevenlabs_cache_george".to_string(),
                        use_cache: true,
                    };
                }
            }
        }
    }

    // First pass: look for explicit preferred Piper voice (disable George cache so voice stays 100% consistent)
    if let Some(pref) = pref_trimmed {
        let target_name = if pref.ends_with(".onnx") {
            pref.to_string()
        } else {
            format!("{pref}.onnx")
        };
        for dir in &dirs {
            let exe = dir.join("piper.exe");
            let model = dir.join(&target_name);
            if exe.is_file() && model.is_file() {
                let voice_id = model
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(pref)
                    .to_string();
                return TtsBackend::Piper {
                    exe_path: exe,
                    model_path: model,
                    voice_id,
                    use_cache: false,
                };
            }
        }
    }

    // Second pass: best default installed voice (LATAM first, medium/high first)
    let voices = list_installed_voices();
    if let Some(best) = voices.first() {
        for dir in &dirs {
            let exe = dir.join("piper.exe");
            let model = dir.join(&best.file_name);
            if exe.is_file() && model.is_file() {
                return TtsBackend::Piper {
                    exe_path: exe,
                    model_path: model,
                    voice_id: best.id.clone(),
                    use_cache: false,
                };
            }
        }
    }

    TtsBackend::WindowsSapi {
        use_cache: pref_trimmed == Some("elevenlabs_cache_george")
            || (pref_trimmed.is_none() && count_cached_wavs() > 0),
    }
}

/// Generates a crisp 16-bit mono PCM sine wave WAV in memory (smooth 4 ms fade-in/out).
pub fn synthesize_sine_wav(freq_hz: u32, duration_ms: u32, sample_rate: u32, gain: f32) -> Vec<u8> {
    let num_samples = ((sample_rate as u64 * duration_ms as u64) / 1000).max(64) as usize;
    let fade_samples = ((sample_rate as f32 * 0.004) as usize).min(num_samples / 3);
    let data_bytes = (num_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);

    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36u32 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let mut env = 1.0f32;
        if fade_samples > 0 {
            if i < fade_samples {
                env = i as f32 / fade_samples as f32;
            } else if i >= num_samples - fade_samples {
                env = (num_samples - i) as f32 / fade_samples as f32;
            }
        }
        let sample = (std::f32::consts::TAU * freq_hz as f32 * t).sin() * gain * env;
        let pcm = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    wav
}

#[cfg(target_os = "windows")]
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(psz_sound: *const u16, hmod: isize, fdw_sound: u32) -> i32;
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn Beep(dw_freq: u32, dw_duration: u32) -> i32;
}

/// Plays a short low-latency tone (`800 Hz`, `60 ms` by default) using WinMM in-memory WAV.
pub fn play_beep(freq_hz: u32, duration_ms: u32) {
    #[cfg(target_os = "windows")]
    {
        const SND_ASYNC: u32 = 0x0001;
        const SND_MEMORY: u32 = 0x0004;
        const SND_NODEFAULT: u32 = 0x0002;
        let wav = synthesize_sine_wav(freq_hz, duration_ms, 44_100, 0.35);
        // Play synchronously in the dedicated audio worker thread so the buffer stays valid.
        let ok = unsafe { PlaySoundW(wav.as_ptr() as *const u16, 0, SND_MEMORY | SND_NODEFAULT) };
        if ok == 0 {
            let _ = SND_ASYNC;
            unsafe {
                Beep(freq_hz.clamp(200, 4000), duration_ms.clamp(20, 400));
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (freq_hz, duration_ms);
    }
}

/// Computes a stable FNV-1a 64-bit hex cache key for a spoken phrase.
pub fn phrase_cache_key(text: &str) -> String {
    let normalized = text.trim().to_lowercase();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in normalized.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub fn tts_cache_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("R3ETelemetry").join("tts_cache"))
        .unwrap_or_else(|| PathBuf::from("tts_cache"))
}

fn tts_cache_candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        tts_cache_dir(),
        PathBuf::from("assets/tts_cache"),
        PathBuf::from("src-tauri/assets/tts_cache"),
        PathBuf::from("../assets/tts_cache"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("assets/tts_cache"));
            if let Some(grandparent) = parent.parent() {
                dirs.push(grandparent.join("assets/tts_cache"));
            }
        }
    }
    dirs
}

fn find_cached_wav(key: &str) -> Option<PathBuf> {
    let file_name = format!("{key}.wav");
    for dir in tts_cache_candidate_dirs() {
        let candidate = dir.join(&file_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Counts unique pre-generated local WAV files across `%APPDATA%\R3ETelemetry\tts_cache\`
/// and repository-bundled `assets/tts_cache/`.
pub fn count_cached_wavs() -> usize {
    let mut seen = std::collections::HashSet::new();
    for dir in tts_cache_candidate_dirs() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|x| x.to_str()) == Some("wav") {
                if let Some(name) = p.file_name().and_then(|x| x.to_str()) {
                    seen.insert(name.to_string());
                }
            }
        }
    }
    seen.len()
}

/// Speaks a phrase synchronously on the dedicated audio worker thread (never on the 60 Hz loop).
/// Checks the local pre-generated WAV cache (`tts_cache/<hash>.wav`) when the George cache voice is active.
pub fn speak_offline(backend: &TtsBackend, text: &str) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }

    // 1. Check local/bundled pre-generated WAV cache ONLY when the George cache voice is selected.
    // Never fall back to a different voice (Piper/SAPI) when George is explicitly active.
    let should_use_cache = matches!(
        backend,
        TtsBackend::Piper { use_cache: true, .. } | TtsBackend::WindowsSapi { use_cache: true }
    );
    if should_use_cache {
        if let Some(cached_wav) = find_cached_wav(&phrase_cache_key(trimmed)) {
            #[cfg(target_os = "windows")]
            if let Ok(bytes) = std::fs::read(&cached_wav) {
                const SND_MEMORY: u32 = 0x0004;
                const SND_NODEFAULT: u32 = 0x0002;
                unsafe {
                    PlaySoundW(bytes.as_ptr() as *const u16, 0, SND_MEMORY | SND_NODEFAULT);
                }
            }
        }
        return;
    }

    match backend {
        TtsBackend::Piper {
            exe_path,
            model_path,
            ..
        } => {
            let out_wav = std::env::temp_dir().join("r3e_engineer_tts.wav");
            let mut cmd = Command::new(exe_path);
            if let Some(parent) = exe_path.parent() {
                cmd.current_dir(parent);
            }
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let status = cmd
                .args([
                    "--model",
                    &model_path.to_string_lossy(),
                    "--output_file",
                    &out_wav.to_string_lossy(),
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .and_then(|mut child| {
                    use std::io::Write;
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(trimmed.as_bytes());
                    }
                    child.wait()
                });

            #[cfg(target_os = "windows")]
            if status.map(|s| s.success()).unwrap_or(false) && out_wav.is_file() {
                if let Ok(bytes) = std::fs::read(&out_wav) {
                    const SND_MEMORY: u32 = 0x0004;
                    const SND_NODEFAULT: u32 = 0x0002;
                    unsafe {
                        PlaySoundW(bytes.as_ptr() as *const u16, 0, SND_MEMORY | SND_NODEFAULT);
                    }
                    return;
                }
            }
            speak_windows_sapi(trimmed);
        }
        TtsBackend::WindowsSapi { .. } => speak_windows_sapi(trimmed),
    }
}

fn speak_windows_sapi(text: &str) {
    #[cfg(target_os = "windows")]
    {
        // Escape single quotes safely for PowerShell single-quoted literal.
        let safe = text.replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Speech; \
             $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $s.Rate = 1; \
             $v = $s.GetInstalledVoices() | Where-Object {{ $_.Enabled }} | \
               Sort-Object @{{ Expression = {{ \
                 $c = $_.VoiceInfo.Culture.Name; \
                 $g = if ($_.VoiceInfo.Gender -eq 'Male') {{ 0 }} else {{ 10 }}; \
                 if ($c -eq 'es-MX') {{ $g + 0 }} \
                 elseif ($c -eq 'es-AR') {{ $g + 1 }} \
                 elseif ($c -eq 'es-CO' -or $c -eq 'es-CL' -or $c -eq 'es-US') {{ $g + 2 }} \
                 elseif ($c -like 'es-*') {{ $g + 3 }} \
                 else {{ $g + 20 }} \
               }} }} | Select-Object -First 1; \
             if ($v) {{ $s.SelectVoice($v.VoiceInfo.Name) }}; \
             $s.Speak('{safe}');"
        );
        let _ = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = text;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesizes_valid_pcm_wav_header() {
        let wav = synthesize_sine_wav(800, 60, 44_100, 0.35);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        assert!(wav.len() > 44 + 4000);
    }

    #[test]
    fn phrase_cache_key_is_deterministic_and_trimmed() {
        let a = phrase_cache_key("  Bandera amarilla en pista, precaución.  ");
        let b = phrase_cache_key("bandera amarilla en pista, precaución.");
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
    }
}
