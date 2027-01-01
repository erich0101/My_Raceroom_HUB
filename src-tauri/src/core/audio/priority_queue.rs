//! Non-blocking 3-tier priority queue and anti-annoyance rules (Section 9.1 & 9.3).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub const INFO_COOLDOWN: Duration = Duration::from_secs(10);
pub const BRAKE_SUPPRESS_PCT: f32 = 10.0;
pub const DECEL_SUPPRESS_G: f32 = -0.80;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AudioPriority {
    Info = 1,
    Warning = 2,
    Critical = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioMode {
    Silent,
    BeepsCritical,
    #[default]
    Full,
}

impl AudioMode {
    pub fn from_config_str(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "silent" | "silencio" | "off" => Self::Silent,
            "beeps_critical" | "beeps" | "critical" => Self::BeepsCritical,
            _ => Self::Full,
        }
    }

    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::Silent => "silent",
            Self::BeepsCritical => "beeps_critical",
            Self::Full => "full",
        }
    }
}

#[derive(Debug, Clone)]
pub enum AudioItem {
    Beep {
        freq_hz: u32,
        duration_ms: u32,
        priority: AudioPriority,
    },
    Speech {
        text: String,
        category: String,
        priority: AudioPriority,
    },
}

impl AudioItem {
    pub fn priority(&self) -> AudioPriority {
        match self {
            Self::Beep { priority, .. } => *priority,
            Self::Speech { priority, .. } => *priority,
        }
    }
}

#[derive(Debug, Default)]
pub struct PriorityAudioQueue {
    critical: VecDeque<AudioItem>,
    warning: VecDeque<AudioItem>,
    info: VecDeque<AudioItem>,
    last_info_played: Option<Instant>,
}

impl PriorityAudioQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, item: AudioItem) {
        match item.priority() {
            AudioPriority::Critical => {
                // Critical alerts supersede pending INFO chatter immediately.
                self.info.clear();
                if self.critical.len() >= 4 {
                    self.critical.pop_front();
                }
                self.critical.push_back(item);
            }
            AudioPriority::Warning => {
                if self.warning.len() >= 4 {
                    self.warning.pop_front();
                }
                self.warning.push_back(item);
            }
            AudioPriority::Info => {
                if self.info.len() >= 3 {
                    self.info.pop_front();
                }
                self.info.push_back(item);
            }
        }
    }

    pub fn clear_all(&mut self) {
        self.critical.clear();
        self.warning.clear();
        self.info.clear();
    }

    /// Pops the next eligible audio item respecting mode, braking suppression, and INFO cooldown.
    pub fn pop_next(
        &mut self,
        now: Instant,
        mode: AudioMode,
        brake_pct: f32,
        g_lon: f32,
    ) -> Option<AudioItem> {
        if mode == AudioMode::Silent {
            self.clear_all();
            return None;
        }

        if let Some(item) = self.critical.pop_front() {
            return Some(item);
        }

        if let Some(item) = self.warning.pop_front() {
            let allowed = match (&item, mode) {
                (AudioItem::Beep { .. }, _) => true,
                (AudioItem::Speech { .. }, AudioMode::Full) => true,
                (AudioItem::Speech { .. }, AudioMode::BeepsCritical) => false,
                (_, AudioMode::Silent) => false,
            };
            if allowed {
                return Some(item);
            }
        }

        if mode != AudioMode::Full {
            self.info.clear();
            return None;
        }

        // Section 9.3: suspend INFO speech during braking zones (>10% brake or <-0.8 G decel)
        if brake_pct > BRAKE_SUPPRESS_PCT || g_lon < DECEL_SUPPRESS_G {
            return None;
        }

        if let Some(last) = self.last_info_played {
            if now.duration_since(last) < INFO_COOLDOWN {
                return None;
            }
        }

        if let Some(item) = self.info.pop_front() {
            if matches!(item, AudioItem::Speech { .. }) {
                self.last_info_played = Some(now);
            }
            return Some(item);
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn critical_preempts_info_and_braking_suppresses_info() {
        let mut q = PriorityAudioQueue::new();
        let t0 = Instant::now();

        q.push(AudioItem::Speech {
            text: "Sector uno mejor".to_string(),
            category: "SECTOR".to_string(),
            priority: AudioPriority::Info,
        });
        // Suppressed while braking hard
        assert!(q.pop_next(t0, AudioMode::Full, 45.0, -0.2).is_none());
        // Suppressed while decelerating > 0.8 G
        assert!(q.pop_next(t0, AudioMode::Full, 0.0, -0.95).is_none());

        // Critical beep still fires immediately while braking
        q.push(AudioItem::Beep {
            freq_hz: 800,
            duration_ms: 60,
            priority: AudioPriority::Critical,
        });
        assert!(matches!(
            q.pop_next(t0, AudioMode::Full, 80.0, -1.2),
            Some(AudioItem::Beep { freq_hz: 800, .. })
        ));
    }

    #[test]
    fn enforces_ten_second_info_cooldown() {
        let mut q = PriorityAudioQueue::new();
        let t0 = Instant::now();
        q.push(AudioItem::Speech {
            text: "Uno".to_string(),
            category: "INFO".to_string(),
            priority: AudioPriority::Info,
        });
        q.push(AudioItem::Speech {
            text: "Dos".to_string(),
            category: "INFO".to_string(),
            priority: AudioPriority::Info,
        });

        assert!(q.pop_next(t0, AudioMode::Full, 0.0, 0.0).is_some());
        assert!(q.pop_next(t0 + Duration::from_secs(5), AudioMode::Full, 0.0, 0.0).is_none());
        assert!(q.pop_next(t0 + Duration::from_secs(10), AudioMode::Full, 0.0, 0.0).is_some());
    }
}
