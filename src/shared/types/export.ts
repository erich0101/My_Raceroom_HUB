import type { LapSummary, NormalizedLapSample, SessionSummary } from "./telemetry";

export interface SegmentComparisonDto {
  segmentId: string;
  segmentType: string;
  startDistM: number;
  endDistM: number;
  elapsedTimeSecA: number;
  elapsedTimeSecB: number;
  deltaTimeSec: number;
  entrySpeedKmhA: number;
  entrySpeedKmhB: number;
  minSpeedKmhA: number;
  minSpeedKmhB: number;
  minSpeedDeltaKmh: number;
  exitSpeedKmhA: number;
  exitSpeedKmhB: number;
  brakeStartDistMA: number;
  brakeStartDistMB: number;
  brakeStartDeltaM: number;
  entryBrakePctAvgA: number;
  entryBrakePctAvgB: number;
  coastingPctA: number;
  coastingPctB: number;
  throttleFullDelayMA: number;
  throttleFullDelayMB: number;
  tyreTempPeakCFlA: number;
  tyreTempPeakCFlB: number;
  tyreTempPeakCFrA: number;
  tyreTempPeakCFrB: number;
  tyreTempPeakCRlA: number;
  tyreTempPeakCRlB: number;
  tyreTempPeakCRrA: number;
  tyreTempPeakCRrB: number;
  gLatPeakA: number;
  gLatPeakB: number;
  gLonMinA: number;
  gLonMinB: number;
}

export interface LapComparisonResponse {
  sessionA: SessionSummary;
  sessionB: SessionSummary;
  lapA: LapSummary;
  lapB: LapSummary;
  samplesA: NormalizedLapSample[];
  samplesB: NormalizedLapSample[];
  deltaTraceSec: number[];
  segments: SegmentComparisonDto[];
}

export interface AiExportBundleDto {
  jsonFileName: string;
  mdFileName: string;
  csvFileName: string;
  jsonSizeBytes: number;
  jsonContent: string;
  markdownContent: string;
  csvContent: string;
  promptWithJson: string;
}

export interface SavedExportPathsDto {
  exportDir: string;
  jsonPath: string;
  mdPath: string;
  csvPath: string;
  jsonSizeBytes: number;
}
