import type { CollectorState } from "../constants/memory_flags";
import type { DeltaReferenceMode } from "./hud";

export type FuelEstimateSource =
  | "NONE"
  | "SIM_ESTIMATE"
  | "HISTORICAL_DB"
  | "LIVE_MEASURED";

export type FuelLoadAlert = "UNKNOWN" | "SHORT" | "OPTIMAL" | "OVERLOADED";

export interface FuelStrategySnapshot {
  fuelLeftL: number;
  fuelCapacityL: number;
  consecutiveCleanLaps: number;
  estimateSource: FuelEstimateSource;
  avgFuelPerLapL: number | null;
  lapsRemaining: number | null;
  lapsRemainingExact: number | null;
  timeRemainingSec: number | null;
  refLapTimeSec: number | null;
  suggestedRefuelL: number | null;
  raceTargetLabel: string | null;
  raceTargetLaps: number | null;
  raceFuelRequiredL: number | null;
  fuelDeltaVsTargetL: number | null;
  fuelExtraWeightKg: number;
  loadAlert: FuelLoadAlert;
}

export interface ComboFuelStatsSummary {
  trackId: number;
  trackName: string;
  layoutId: number;
  trackLengthM: number;
  carId: number;
  carName: string;
  cleanLapCount: number;
  avgFuelPerLapL: number | null;
  maxFuelPerLapL: number | null;
  avgLapTimeSec: number | null;
  bestLapTimeSec: number | null;
}

export interface RelativeDriverEntry {
  place: number;
  carNumber: number;
  driverName: string;
  classId: number;
  timeDeltaSec: number;
  lapsDiff: number;
  inPitlane: boolean;
  isSelf: boolean;
  rating: number | null;
  reputation: number | null;
  lastLapSec: number | null;
  bestLapSec: number | null;
  sectorStates: [number, number, number];
  tyreSubtype: number;
}

export type BrakeAlertLevel =
  | "IDLE"
  | "PREPARE"
  | "BRAKE_NOW"
  | "OVERSPEED_CRITICAL";

export type GripLossCause =
  | "OPTIMAL"
  | "OFF_TRACK"
  | "KERB"
  | "DIRTY_TREAD"
  | "WHEEL_LOCK"
  | "WHEEL_SPIN"
  | "CORNER_OVERSPEED"
  | "LOW_PRESSURE"
  | "HIGH_PRESSURE"
  | "THERMAL_OR_WEAR";

export type PressureState = "OPTIMAL" | "LOW" | "HIGH";

export interface WheelGripDiagnostic {
  gripPct: number;
  cause: GripLossCause;
  badge: string;
  pressureState: PressureState;
  slipRatio: number;
  dirtPct: number;
}

export interface BrakingAlertSnapshot {
  level: BrakeAlertLevel;
  effectiveGripPct: number;
  wheelGripPct: [number, number, number, number];
  wheels: [
    WheelGripDiagnostic,
    WheelGripDiagnostic,
    WheelGripDiagnostic,
    WheelGripDiagnostic,
  ];
  primaryCauseLabel: string | null;
  offTrackWheels: number;
  zonesLearned: number;
  cornerLabel: string | null;
  distToBrakeM: number | null;
  earlyShiftM: number;
  speedDeltaKmh: number;
  targetApexKmh: number | null;
  urgencyNorm: number;
}

export interface RadarContact {
  slotId: number;
  rightM: number;
  forwardM: number;
  distanceM: number;
  relativeYawRad: number;
  carWidthM: number;
  carLengthM: number;
  classId: number;
}

export type DamageSeverity = "OPTIMAL" | "LIGHT" | "MODERATE" | "SEVERE";

export type AeroDamageZone =
  | "NONE"
  | "FRONT_AERO"
  | "REAR_AERO"
  | "BALANCED_OR_DRAG";

export type AeroHandlingTendency =
  | "NEUTRAL"
  | "HIGH_SPEED_UNDERSTEER"
  | "HIGH_SPEED_OVERSTEER"
  | "STRAIGHT_DRAG_LOSS";

export interface ComponentDamageStatus {
  available: boolean;
  integrityPct: number;
  damagePct: number;
  severity: DamageSeverity;
}

export interface CornerSuspensionDiagnostic {
  damageScorePct: number;
  severity: DamageSeverity;
  hasFlatspot: boolean;
  rideHeightDeltaMm: number;
  camberDeltaDeg: number;
  badge: string;
}

export interface AeroControlDiagnostic {
  zone: AeroDamageZone;
  zoneLabel: string;
  tendency: AeroHandlingTendency;
  tendencyLabel: string;
  currentDownforceN: number | null;
  frontLoadSharePct: number | null;
  aeroBalanceShiftPct: number;
  downforceLossPct: number;
  frontLossPct: number;
  rearLossPct: number;
  estTopSpeedLossKmh: number;
  estFastCornerLossKmh: number;
  estHighSpeedBrakeExtendM: number;
}

export interface DamageImpactEvent {
  lapNumber: number;
  lapDistanceM: number;
  directionLabel: string;
  aeroDeltaPct: number;
  suspensionDeltaPct: number;
  summary: string;
}

export interface DamageDiagnosticSnapshot {
  overallSeverity: DamageSeverity;
  totalMaxDamagePct: number;
  repairRecommended: boolean;
  primarySummary: string;
  aero: ComponentDamageStatus;
  suspension: ComponentDamageStatus;
  engine: ComponentDamageStatus;
  transmission: ComponentDamageStatus;
  aeroControl: AeroControlDiagnostic;
  corners: [
    CornerSuspensionDiagnostic,
    CornerSuspensionDiagnostic,
    CornerSuspensionDiagnostic,
    CornerSuspensionDiagnostic,
  ];
  mostDamagedCorner: string | null;
  steeringPullDeg: number;
  recentImpacts: DamageImpactEvent[];
}

export interface LiveTelemetrySnapshot {
  trackName: string;
  layoutName: string;
  trackLengthM: number;
  carName: string;
  playerName: string;
  inReplay: boolean;
  flagBlack: boolean;
  flagYellow: boolean;
  flagBlue: boolean;
  flagWhite: boolean;
  flagCheckered: boolean;
  flagBlackAndWhite: boolean;
  flagGreen: boolean;
  sessionType: number;
  sessionPhase: number;
  sessionTimeRemainingSec: number;
  numberOfLaps: number;
  position: number;
  incidentPoints: number;
  completedLaps: number;
  lapDistanceM: number;
  lapTimeCurrentSec: number;
  lapTimeBestSec: number;
  lapTimePreviousSec: number;
  sessionBestLapSec: number | null;
  currentLapValid: boolean;
  inPitlane: boolean;
  speedKmh: number;
  rpm: number;
  maxRpm: number;
  upshiftRpm: number;
  gear: number;
  throttlePct: number;
  brakePct: number;
  clutchPct: number;
  steerNorm: number;
  steerWheelRangeDeg: number;
  steerAngleDeg: number;
  tcActive: boolean;
  absActive: boolean;
  tcSetting: number;
  absSetting: number;
  gLat: number;
  gLon: number;
  fuelLeftL: number;
  fuelCapacityL: number;
  fuelStrategy: FuelStrategySnapshot;
  relativeEntries: RelativeDriverEntry[];
  radarContacts: RadarContact[];
  selfCarWidthM: number;
  selfCarLengthM: number;
  tyreTempZonesC: [
    [number, number, number],
    [number, number, number],
    [number, number, number],
    [number, number, number],
  ];
  tyreTempAvgC: [number, number, number, number];
  tyreWearPct: [number, number, number, number];
  tyrePressureKpa: [number, number, number, number];
  brakeTempC: [number, number, number, number];
  liveDeltaSec: number | null;
  deltaReferenceMode: DeltaReferenceMode;
  deltaReferenceLabel: string | null;
  brakingAlert: BrakingAlertSnapshot;
  damageDiag: DamageDiagnosticSnapshot;
}

export interface TelemetryFrameEvent {
  state: CollectorState;
  framesRead: number;
  framesRejected: number;
  completedLapsPersisted: number;
  activeLapBufferLen: number;
  snapshot: LiveTelemetrySnapshot | null;
  timestampMs: number;
}

export interface CollectorStatus {
  state: CollectorState;
  mappingName: string;
  mockRunning: boolean;
  activeSessionId: number | null;
  framesRead: number;
  framesRejected: number;
  lastError: string | null;
  completedLapsPersisted: number;
  activeLapBufferLen: number;
  dbPath: string;
  snapshot: LiveTelemetrySnapshot | null;
}

export interface SessionSummary {
  id: number;
  sim: string;
  trackId: number;
  trackName: string;
  layoutId: number;
  trackLengthM: number;
  carId: number;
  carName: string;
  sessionType: string;
  ambientTempC: number | null;
  trackTempC: number | null;
  setupId: number | null;
  startedAt: string;
  endedAt: string | null;
  lapCount: number;
}

export interface LapSummary {
  id: number;
  sessionId: number;
  lapNumber: number;
  lapTimeSec: number;
  sector1Sec: number | null;
  sector2Sec: number | null;
  sector3Sec: number | null;
  isValid: boolean;
  isOutlap: boolean;
  isInlap: boolean;
  fuelStartL: number | null;
  fuelUsedL: number | null;
  maxSpeedKmh: number | null;
  minSpeedKmh: number | null;
  avgSpeedKmh: number | null;
  sampleCount: number;
  createdAt: string;
}

export interface NormalizedLapSample {
  lapId: number;
  distM: number;
  timeFromLapStartSec: number;
  speedKmh: number;
  throttlePct: number;
  brakePct: number;
  clutchPct: number;
  steerNorm: number;
  gear: number;
  rpm: number;
  gLat: number;
  gLon: number;
  tyreTempFlC: number;
  tyreTempFrC: number;
  tyreTempRlC: number;
  tyreTempRrC: number;
  tyreWearFlPct: number;
  tyreWearFrPct: number;
  tyreWearRlPct: number;
  tyreWearRrPct: number;
  brakeTempFlC: number;
  brakeTempFrC: number;
  brakeTempRlC: number;
  brakeTempRrC: number;
}
