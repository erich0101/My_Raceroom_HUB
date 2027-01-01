//! Asynchronous non-blocking audio worker engine hosting `PriorityAudioQueue`,
//! low-latency WinMM PCM beeps, and offline Latin American Spanish TTS.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use super::piper_driver::{
    count_cached_wavs, detect_tts_backend, list_installed_voices, play_beep, speak_offline,
    InstalledVoiceInfo, TtsBackend,
};
use super::priority_queue::{AudioItem, AudioMode, AudioPriority, PriorityAudioQueue};

const MAX_LOG_ENTRIES: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineerLogEntry {
    pub timestamp: String,
    pub priority: AudioPriority,
    pub category: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioStatusDto {
    pub mode: AudioMode,
    pub beeps_enabled: bool,
    pub backend_label: String,
    pub selected_voice: Option<String>,
    pub cached_phrases_count: usize,
    pub available_voices: Vec<InstalledVoiceInfo>,
    pub recent_messages: Vec<EngineerLogEntry>,
}

struct SharedAudioState {
    mode: AudioMode,
    beeps_enabled: bool,
    backend: TtsBackend,
    brake_pct: f32,
    g_lon: f32,
    queue: PriorityAudioQueue,
    log: VecDeque<EngineerLogEntry>,
}

impl Default for SharedAudioState {
    fn default() -> Self {
        Self {
            mode: AudioMode::Full,
            beeps_enabled: true,
            backend: detect_tts_backend(None),
            brake_pct: 0.0,
            g_lon: 0.0,
            queue: PriorityAudioQueue::new(),
            log: VecDeque::with_capacity(MAX_LOG_ENTRIES),
        }
    }
}

#[derive(Clone)]
pub struct AudioEngineHandle {
    shared: Arc<Mutex<SharedAudioState>>,
}

impl AudioEngineHandle {
    pub fn set_mode(&self, mode: AudioMode) {
        if let Ok(mut st) = self.shared.lock() {
            st.mode = mode;
            if mode == AudioMode::Silent {
                st.queue.clear_all();
            }
        }
    }

    pub fn set_voice(&self, preferred_voice: Option<&str>) {
        let next_backend = detect_tts_backend(preferred_voice);
        if let Ok(mut st) = self.shared.lock() {
            st.backend = next_backend;
        }
    }

    pub fn set_beeps_enabled(&self, enabled: bool) {
        if let Ok(mut st) = self.shared.lock() {
            st.beeps_enabled = enabled;
        }
    }

    pub fn beeps_enabled(&self) -> bool {
        self.shared.lock().map(|s| s.beeps_enabled).unwrap_or(true)
    }

    pub fn mode(&self) -> AudioMode {
        self.shared.lock().map(|s| s.mode).unwrap_or(AudioMode::Full)
    }

    pub fn update_driving_context(&self, brake_pct: f32, g_lon: f32) {
        if let Ok(mut st) = self.shared.lock() {
            st.brake_pct = brake_pct;
            st.g_lon = g_lon;
        }
    }

    pub fn submit_beep(&self, freq_hz: u32, duration_ms: u32, priority: AudioPriority) {
        if let Ok(mut st) = self.shared.lock() {
            if st.mode == AudioMode::Silent || !st.beeps_enabled {
                return;
            }
            st.queue.push(AudioItem::Beep {
                freq_hz,
                duration_ms,
                priority,
            });
        }
    }

    pub fn submit_speech(&self, priority: AudioPriority, category: &str, text: impl Into<String>) {
        let msg = text.into();
        if msg.trim().is_empty() {
            return;
        }
        if let Ok(mut st) = self.shared.lock() {
            st.log.push_front(EngineerLogEntry {
                timestamp: Utc::now().format("%H:%M:%S").to_string(),
                priority,
                category: category.to_string(),
                message: msg.clone(),
            });
            while st.log.len() > MAX_LOG_ENTRIES {
                st.log.pop_back();
            }
            if st.mode == AudioMode::Silent {
                return;
            }
            if st.mode == AudioMode::BeepsCritical && priority != AudioPriority::Critical {
                return;
            }
            st.queue.push(AudioItem::Speech {
                text: msg,
                category: category.to_string(),
                priority,
            });
        }
    }

    pub fn status(&self) -> AudioStatusDto {
        let cached_phrases_count = count_cached_wavs();
        let mut available_voices = list_installed_voices();
        if cached_phrases_count > 0 {
            available_voices.insert(
                0,
                InstalledVoiceInfo {
                    id: "elevenlabs_cache_george".to_string(),
                    label: format!(
                        "George — ElevenLabs Caché ({cached_phrases_count} frases + fallback Piper)"
                    ),
                    locale: "es".to_string(),
                    file_name: "tts_cache".to_string(),
                },
            );
        }
        let (mode, beeps_enabled, backend_label, selected_voice, recent_messages) = self
            .shared
            .lock()
            .map(|s| {
                (
                    s.mode,
                    s.beeps_enabled,
                    s.backend.label().to_string(),
                    s.backend.voice_id().map(ToString::to_string),
                    s.log.iter().cloned().collect(),
                )
            })
            .unwrap_or((
                AudioMode::Full,
                true,
                "Windows SAPI Offline (Español)".to_string(),
                None,
                Vec::new(),
            ));
        AudioStatusDto {
            mode,
            beeps_enabled,
            backend_label,
            selected_voice,
            cached_phrases_count,
            available_voices,
            recent_messages,
        }
    }
}

pub struct AudioEngine {
    stop_flag: Arc<AtomicBool>,
    handle: AudioEngineHandle,
    worker: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn spawn(initial_mode: AudioMode, initial_voice: Option<&str>) -> Self {
        let backend = detect_tts_backend(initial_voice);
        let shared = Arc::new(Mutex::new(SharedAudioState {
            mode: initial_mode,
            backend,
            ..SharedAudioState::default()
        }));
        let stop_flag = Arc::new(AtomicBool::new(false));

        let shared_clone = Arc::clone(&shared);
        let stop_clone = Arc::clone(&stop_flag);

        let worker = thread::Builder::new()
            .name("r3e-audio-engine".to_string())
            .spawn(move || {
                while !stop_clone.load(Ordering::Relaxed) {
                    let next = shared_clone.lock().ok().and_then(|mut st| {
                        let mode = st.mode;
                        let brake_pct = st.brake_pct;
                        let g_lon = st.g_lon;
                        let item = st.queue.pop_next(Instant::now(), mode, brake_pct, g_lon)?;
                        if matches!(item, AudioItem::Beep { .. }) && !st.beeps_enabled {
                            return None;
                        }
                        Some((item, st.backend.clone()))
                    });

                    match next {
                        Some((
                            AudioItem::Beep {
                                freq_hz,
                                duration_ms,
                                ..
                            },
                            _,
                        )) => {
                            play_beep(freq_hz, duration_ms);
                        }
                        Some((AudioItem::Speech { text, .. }, active_backend)) => {
                            speak_offline(&active_backend, &text);
                        }
                        None => {
                            thread::sleep(Duration::from_millis(12));
                        }
                    }
                }
            })
            .expect("Failed to spawn audio engine thread");

        Self {
            stop_flag,
            handle: AudioEngineHandle { shared },
            worker: Some(worker),
        }
    }

    pub fn handle(&self) -> AudioEngineHandle {
        self.handle.clone()
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop();
    }
}
