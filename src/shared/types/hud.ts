export type WidgetId =
  | "pedals"
  | "gear_rpm"
  | "delta"
  | "tyres"
  | "fuel"
  | "relative"
  | "radar"
  | "brake_alert"
  | "damage_diag"
  | "replay_card";

export type DeltaReferenceMode = "session_best" | "historical_best" | "loaded_file";

export type PressureUnit = "psi" | "bar";

export interface WidgetLayout {
  x: number;
  y: number;
  scale: number;
  visible: boolean;
}

export interface WidgetsMap {
  pedals: WidgetLayout;
  gear_rpm: WidgetLayout;
  delta: WidgetLayout;
  tyres: WidgetLayout;
  fuel: WidgetLayout;
  relative: WidgetLayout;
  radar: WidgetLayout;
  brake_alert: WidgetLayout;
  damage_diag: WidgetLayout;
  replay_card?: WidgetLayout;
}

export type AudioMode = "silent" | "beeps_critical" | "full";

export interface EngineerLogEntry {
  timestamp: string;
  priority: "INFO" | "WARNING" | "CRITICAL";
  category: string;
  message: string;
}

export interface InstalledVoiceInfo {
  id: string;
  label: string;
  locale: string;
  fileName: string;
}

export interface AudioStatusDto {
  mode: AudioMode;
  beepsEnabled: boolean;
  backendLabel: string;
  selectedVoice: string | null;
  cachedPhrasesCount: number;
  availableVoices: InstalledVoiceInfo[];
  recentMessages: EngineerLogEntry[];
}

export interface HudConfigFile {
  resolution: string;
  widgets: WidgetsMap;
  pressure_unit: PressureUnit;
  pressure_min_kpa: number;
  pressure_max_kpa: number;
  driver_avatar?: string | null;
  audio_mode?: AudioMode;
  beeps_enabled?: boolean;
  selected_voice?: string | null;
  profiles: Record<string, WidgetsMap>;
}

export interface HudStateDto {
  editMode: boolean;
  masterVisible: boolean;
  resolution: string;
  monitorWidth: number;
  monitorHeight: number;
  config: HudConfigFile;
  deltaReferenceMode: DeltaReferenceMode;
  deltaReferenceLabel: string | null;
  hotkeyWarning: string | null;
}

export interface PedalHistoryPoint {
  tsMs: number;
  throttlePct: number;
  brakePct: number;
  clutchPct: number;
  steerAngleDeg: number;
}
