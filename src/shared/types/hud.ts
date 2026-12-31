export type WidgetId =
  | "pedals"
  | "gear_rpm"
  | "delta"
  | "tyres"
  | "fuel"
  | "relative"
  | "radar"
  | "brake_alert"
  | "damage_diag";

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
}

export interface HudConfigFile {
  resolution: string;
  widgets: WidgetsMap;
  pressure_unit: PressureUnit;
  pressure_min_kpa: number;
  pressure_max_kpa: number;
  driver_avatar?: string | null;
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
