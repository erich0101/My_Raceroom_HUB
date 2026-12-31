export const R3E_SHARED_MEMORY_NAME = "$R3E";
export const R3E_VERSION_MAJOR_MIN = 2;
export const R3E_SAMPLE_STEP_METERS = 5.0;
export const R3E_TARGET_HZ = 60;

export enum CollectorState {
  DISCONNECTED = "DISCONNECTED",
  WAITING_SESSION = "WAITING_SESSION",
  IN_MENU = "IN_MENU",
  ON_TRACK = "ON_TRACK",
  PAUSED = "PAUSED",
}

export enum R3eSessionType {
  Unavailable = -1,
  Practice = 0,
  Qualify = 1,
  Race = 2,
  Warmup = 3,
}

export enum R3eSessionPhase {
  Unavailable = -1,
  Garage = 1,
  Gridwalk = 2,
  Formation = 3,
  Countdown = 4,
  Green = 5,
  Checkered = 6,
}

export function sessionTypeLabel(sessionType: number): string {
  switch (sessionType) {
    case R3eSessionType.Practice:
      return "Practice";
    case R3eSessionType.Qualify:
      return "Qualify";
    case R3eSessionType.Race:
      return "Race";
    case R3eSessionType.Warmup:
      return "Warmup";
    default:
      return "Unknown";
  }
}
