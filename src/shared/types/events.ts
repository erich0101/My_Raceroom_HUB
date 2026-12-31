export type TauriEventName = "telemetry:status" | "telemetry:lap-persisted";

export interface LapPersistedEvent {
  sessionId: number;
  lapId: number;
  lapNumber: number;
  isValid: boolean;
  sampleCount: number;
}
