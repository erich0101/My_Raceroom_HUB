//! Persistent per-resolution HUD layout manager (`%APPDATA%/R3ETelemetry/config.json`)
//! implementing the Section 6.2 contract with support for 16:9, 21:9, and 32:9 monitors.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_PRESSURE_MIN_KPA: f32 = 176.0; // ~25.5 PSI / 1.76 bar
pub const DEFAULT_PRESSURE_MAX_KPA: f32 = 195.0; // ~28.3 PSI / 1.95 bar

fn default_audio_mode() -> String {
    "full".to_string()
}

fn default_beeps_enabled() -> bool {
    true
}

fn default_pressure_unit() -> String {
    "psi".to_string()
}

fn default_pressure_min_kpa() -> f32 {
    DEFAULT_PRESSURE_MIN_KPA
}

fn default_pressure_max_kpa() -> f32 {
    DEFAULT_PRESSURE_MAX_KPA
}

fn default_brake_alert_layout() -> WidgetLayout {
    WidgetLayout {
        x: 1132.0,
        y: 360.0,
        scale: 1.0,
        visible: true,
    }
}

fn default_damage_diag_layout() -> WidgetLayout {
    WidgetLayout {
        x: 40.0,
        y: 830.0,
        scale: 0.95,
        visible: true,
    }
}

fn default_replay_card_layout() -> WidgetLayout {
    WidgetLayout {
        x: 640.0,
        y: 820.0,
        scale: 1.0,
        visible: true,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetLayout {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetsMap {
    pub pedals: WidgetLayout,
    pub gear_rpm: WidgetLayout,
    pub delta: WidgetLayout,
    pub tyres: WidgetLayout,
    pub fuel: WidgetLayout,
    pub relative: WidgetLayout,
    pub radar: WidgetLayout,
    #[serde(default = "default_brake_alert_layout")]
    pub brake_alert: WidgetLayout,
    #[serde(default = "default_damage_diag_layout")]
    pub damage_diag: WidgetLayout,
    #[serde(default = "default_replay_card_layout")]
    pub replay_card: WidgetLayout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HudConfigFile {
    pub resolution: String,
    pub widgets: WidgetsMap,
    #[serde(default = "default_pressure_unit")]
    pub pressure_unit: String,
    #[serde(default = "default_pressure_min_kpa")]
    pub pressure_min_kpa: f32,
    #[serde(default = "default_pressure_max_kpa")]
    pub pressure_max_kpa: f32,
    #[serde(default)]
    pub driver_avatar: Option<String>,
    #[serde(default = "default_audio_mode")]
    pub audio_mode: String,
    #[serde(default = "default_beeps_enabled")]
    pub beeps_enabled: bool,
    #[serde(default)]
    pub selected_voice: Option<String>,
    #[serde(default)]
    pub profiles: BTreeMap<String, WidgetsMap>,
}

pub fn default_hud_config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("R3ETelemetry").join("config.json")
}

pub fn resolution_key(width: u32, height: u32) -> String {
    format!("{width}x{height}")
}

fn clamp_widget(w: WidgetLayout, screen_w: f32, screen_h: f32) -> WidgetLayout {
    let max_x = (screen_w - 80.0).max(0.0);
    let max_y = (screen_h - 60.0).max(0.0);
    WidgetLayout {
        x: w.x.clamp(0.0, max_x).round(),
        y: w.y.clamp(0.0, max_y).round(),
        scale: w.scale.clamp(0.6, 1.8),
        visible: w.visible,
    }
}

/// Returns the normative Section 6.2 layout for `2560x1440`, or proportionally scaled
/// and screen-bounded coordinates for any other resolution (16:9, 21:9, 32:9).
pub fn default_widgets_for_resolution(width: u32, height: u32) -> WidgetsMap {
    let base = WidgetsMap {
        pedals: WidgetLayout {
            x: 1150.0,
            y: 1220.0,
            scale: 1.0,
            visible: true,
        },
        gear_rpm: WidgetLayout {
            x: 1230.0,
            y: 1100.0,
            scale: 1.1,
            visible: true,
        },
        delta: WidgetLayout {
            x: 1180.0,
            y: 250.0,
            scale: 1.0,
            visible: true,
        },
        tyres: WidgetLayout {
            x: 180.0,
            y: 1150.0,
            scale: 0.95,
            visible: true,
        },
        fuel: WidgetLayout {
            x: 420.0,
            y: 1280.0,
            scale: 0.9,
            visible: true,
        },
        relative: WidgetLayout {
            x: 2180.0,
            y: 750.0,
            scale: 1.0,
            visible: true,
        },
        radar: WidgetLayout {
            x: 1200.0,
            y: 680.0,
            scale: 1.0,
            visible: true,
        },
        brake_alert: default_brake_alert_layout(),
        damage_diag: default_damage_diag_layout(),
        replay_card: default_replay_card_layout(),
    };

    if width == 2560 && height == 1440 {
        return base;
    }

    let sw = width.max(640) as f32;
    let sh = height.max(480) as f32;
    let rx = sw / 2560.0;
    let ry = sh / 1440.0;

    let scale_widget = |w: WidgetLayout| {
        clamp_widget(
            WidgetLayout {
                x: w.x * rx,
                y: w.y * ry,
                scale: w.scale,
                visible: w.visible,
            },
            sw,
            sh,
        )
    };

    WidgetsMap {
        pedals: scale_widget(base.pedals),
        gear_rpm: scale_widget(base.gear_rpm),
        delta: scale_widget(base.delta),
        tyres: scale_widget(base.tyres),
        fuel: scale_widget(base.fuel),
        relative: scale_widget(base.relative),
        radar: scale_widget(base.radar),
        brake_alert: scale_widget(base.brake_alert),
        damage_diag: scale_widget(base.damage_diag),
        replay_card: scale_widget(base.replay_card),
    }
}

pub fn load_or_create_for_resolution(
    path: &Path,
    width: u32,
    height: u32,
) -> Result<HudConfigFile, String> {
    let key = resolution_key(width, height);

    if path.exists() {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read HUD config '{}': {e}", path.display()))?;
        let mut parsed: HudConfigFile = serde_json::from_str(&raw)
            .map_err(|e| format!("Failed to parse HUD config '{}': {e}", path.display()))?;

        // Cache existing active layout under its resolution key
        parsed
            .profiles
            .entry(parsed.resolution.clone())
            .or_insert_with(|| parsed.widgets.clone());

        let mut widgets = parsed
            .profiles
            .get(&key)
            .cloned()
            .unwrap_or_else(|| default_widgets_for_resolution(width, height));

        // Guarantee newly added widgets are always visible inside the active screen bounds.
        let sw = width.max(640) as f32;
        let sh = height.max(480) as f32;
        widgets.replay_card = clamp_widget(widgets.replay_card, sw, sh);
        widgets.brake_alert = clamp_widget(widgets.brake_alert, sw, sh);
        widgets.damage_diag = clamp_widget(widgets.damage_diag, sw, sh);

        parsed.resolution = key.clone();
        parsed.widgets = widgets.clone();
        parsed.profiles.insert(key, widgets);
        return Ok(parsed);
    }

    let widgets = default_widgets_for_resolution(width, height);
    let mut profiles = BTreeMap::new();
    profiles.insert(key.clone(), widgets.clone());
    let cfg = HudConfigFile {
        resolution: key,
        widgets,
        pressure_unit: default_pressure_unit(),
        pressure_min_kpa: DEFAULT_PRESSURE_MIN_KPA,
        pressure_max_kpa: DEFAULT_PRESSURE_MAX_KPA,
        driver_avatar: None,
        audio_mode: default_audio_mode(),
        beeps_enabled: default_beeps_enabled(),
        selected_voice: None,
        profiles,
    };
    save_hud_config(path, &cfg)?;
    Ok(cfg)
}

/// Writes `config.json` atomically using a `.tmp` sibling file + rename.
pub fn save_hud_config(path: &Path, cfg: &HudConfigFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create HUD config dir: {e}"))?;
        }
    }

    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize HUD config: {e}"))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("Failed to write temp HUD config '{}': {e}", tmp_path.display()))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("Failed to replace HUD config '{}': {e}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config_path(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("r3e_hud_cfg_{tag}_{}_{nanos}.json", std::process::id()))
    }

    #[test]
    fn default_2560x1440_matches_section_6_2_coordinates() {
        let w = default_widgets_for_resolution(2560, 1440);
        assert_eq!(w.pedals.x, 1150.0);
        assert_eq!(w.pedals.y, 1220.0);
        assert_eq!(w.gear_rpm.x, 1230.0);
        assert_eq!(w.gear_rpm.y, 1100.0);
        assert!((w.gear_rpm.scale - 1.1).abs() < 1e-4);
        assert_eq!(w.delta.x, 1180.0);
        assert_eq!(w.delta.y, 250.0);
        assert_eq!(w.tyres.x, 180.0);
        assert_eq!(w.tyres.y, 1150.0);
        assert_eq!(w.fuel.x, 420.0);
        assert_eq!(w.relative.x, 2180.0);
        assert_eq!(w.radar.x, 1200.0);
    }

    #[test]
    fn scales_and_bounds_common_ultrawide_resolutions() {
        for (width, height) in [(1920, 1080), (3440, 1440), (5120, 1440)] {
            let w = default_widgets_for_resolution(width, height);
            for layout in [
                &w.pedals,
                &w.gear_rpm,
                &w.delta,
                &w.tyres,
                &w.fuel,
                &w.relative,
                &w.radar,
                &w.brake_alert,
                &w.damage_diag,
            ] {
                assert!(layout.x >= 0.0 && layout.x <= width as f32);
                assert!(layout.y >= 0.0 && layout.y <= height as f32);
                assert!(layout.scale >= 0.6 && layout.scale <= 1.8);
            }
        }
    }

    #[test]
    fn save_and_load_preserves_multi_resolution_profiles() {
        let path = temp_config_path("profiles");
        let mut cfg = load_or_create_for_resolution(&path, 2560, 1440).unwrap();
        cfg.widgets.delta.x = 999.0;
        cfg.profiles.insert("2560x1440".to_string(), cfg.widgets.clone());
        cfg.pressure_unit = "bar".to_string();
        save_hud_config(&path, &cfg).unwrap();

        // Switch to 1920x1080
        let cfg_1080 = load_or_create_for_resolution(&path, 1920, 1080).unwrap();
        assert_eq!(cfg_1080.resolution, "1920x1080");
        assert_eq!(cfg_1080.pressure_unit, "bar");
        assert!(cfg_1080.profiles.contains_key("2560x1440"));
        assert_eq!(cfg_1080.profiles["2560x1440"].delta.x, 999.0);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn legacy_config_json_without_brake_alert_deserializes_with_default() {
        let legacy = r#"{
            "resolution": "2560x1440",
            "widgets": {
                "pedals": { "x": 1150, "y": 1220, "scale": 1.0, "visible": true },
                "gear_rpm": { "x": 1230, "y": 1100, "scale": 1.1, "visible": true },
                "delta": { "x": 1180, "y": 250, "scale": 1.0, "visible": true },
                "tyres": { "x": 180, "y": 1150, "scale": 0.95, "visible": true },
                "fuel": { "x": 420, "y": 1280, "scale": 0.9, "visible": true },
                "relative": { "x": 2180, "y": 750, "scale": 1.0, "visible": true },
                "radar": { "x": 1200, "y": 680, "scale": 1.0, "visible": true }
            }
        }"#;
        let parsed: HudConfigFile = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.widgets.brake_alert.x, 1132.0);
        assert_eq!(parsed.widgets.brake_alert.y, 360.0);
        assert!(parsed.widgets.brake_alert.visible);
        assert_eq!(parsed.widgets.damage_diag.x, 40.0);
        assert_eq!(parsed.widgets.damage_diag.y, 830.0);
        assert!(parsed.widgets.damage_diag.visible);
    }
}
