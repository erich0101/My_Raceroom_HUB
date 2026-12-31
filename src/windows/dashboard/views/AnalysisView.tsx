import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { LapComparisonResponse } from "../../../shared/types/export";
import type { LapSummary, SessionSummary } from "../../../shared/types/telemetry";
import { LapTraceChart } from "../components/LapTraceChart";

interface AnalysisViewProps {
  sessions: SessionSummary[];
}

function formatLapTime(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "--:--.---";
  const mins = Math.floor(sec / 60);
  const rem = sec - mins * 60;
  return `${mins}:${rem.toFixed(3).padStart(6, "0")}`;
}

export function AnalysisView({ sessions }: AnalysisViewProps) {
  const [sessionAId, setSessionAId] = useState<number | null>(null);
  const [sessionBId, setSessionBId] = useState<number | null>(null);
  const [lapsA, setLapsA] = useState<LapSummary[]>([]);
  const [lapsB, setLapsB] = useState<LapSummary[]>([]);
  const [lapAId, setLapAId] = useState<number | null>(null);
  const [lapBId, setLapBId] = useState<number | null>(null);
  const [includeInvalid, setIncludeInvalid] = useState(false);
  const [comparison, setComparison] = useState<LapComparisonResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (sessionAId === null && sessions.length > 0) setSessionAId(sessions[0].id);
    if (sessionBId === null && sessions.length > 0) setSessionBId(sessions[0].id);
  }, [sessions, sessionAId, sessionBId]);

  useEffect(() => {
    if (sessionAId === null) return;
    void invoke<LapSummary[]>("list_session_laps_cmd", { sessionId: sessionAId })
      .then((list) => {
        setLapsA(list);
        const clean = list.filter((l) => l.isValid && !l.isOutlap && !l.isInlap);
        const pool = includeInvalid ? list : clean;
        if (pool.length > 0) setLapAId(pool[0].id);
      })
      .catch((e) => setError(String(e)));
  }, [sessionAId, includeInvalid]);

  useEffect(() => {
    if (sessionBId === null) return;
    void invoke<LapSummary[]>("list_session_laps_cmd", { sessionId: sessionBId })
      .then((list) => {
        setLapsB(list);
        const clean = list.filter((l) => l.isValid && !l.isOutlap && !l.isInlap);
        const pool = includeInvalid ? list : clean;
        if (pool.length > 1) setLapBId(pool[1].id);
        else if (pool.length > 0) setLapBId(pool[0].id);
      })
      .catch((e) => setError(String(e)));
  }, [sessionBId, includeInvalid]);

  useEffect(() => {
    if (lapAId === null || lapBId === null) {
      setComparison(null);
      return;
    }
    void invoke<LapComparisonResponse>("get_lap_comparison_cmd", {
      lapAId,
      lapBId,
    })
      .then((res) => {
        setComparison(res);
        setError(null);
      })
      .catch((e) => setError(String(e)));
  }, [lapAId, lapBId]);

  const filterLaps = (list: LapSummary[]) =>
    includeInvalid ? list : list.filter((l) => l.isValid && !l.isOutlap && !l.isInlap);

  const visibleA = filterLaps(lapsA);
  const visibleB = filterLaps(lapsB);
  const excludedA = lapsA.length - lapsA.filter((l) => l.isValid && !l.isOutlap && !l.isInlap).length;
  const excludedB = lapsB.length - lapsB.filter((l) => l.isValid && !l.isOutlap && !l.isInlap).length;

  return (
    <div className="space-y-4">
      <div className="rounded border border-slate-800 bg-slate-900/70 p-4">
        <div className="grid gap-3 text-xs md:grid-cols-2">
          <div className="space-y-1.5">
            <div className="font-semibold text-sky-300">
              Vuelta A (Base) {excludedA > 0 && !includeInvalid ? `· ${excludedA} excluidas` : ""}
            </div>
            <div className="grid grid-cols-2 gap-2">
              <select
                value={sessionAId ?? ""}
                onChange={(e) => setSessionAId(Number(e.target.value))}
                className="rounded border border-slate-700 bg-slate-950 px-2 py-1"
              >
                {sessions.map((s) => (
                  <option key={s.id} value={s.id}>
                    S#{s.id} {s.trackName}
                  </option>
                ))}
              </select>
              <select
                value={lapAId ?? ""}
                onChange={(e) => setLapAId(Number(e.target.value))}
                className="rounded border border-slate-700 bg-slate-950 px-2 py-1"
              >
                {visibleA.map((l) => (
                  <option key={l.id} value={l.id}>
                    V{l.lapNumber} · {formatLapTime(l.lapTimeSec)} {!l.isValid ? "(Inv)" : ""}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="space-y-1.5">
            <div className="font-semibold text-orange-300">
              Vuelta B (Objetivo) {excludedB > 0 && !includeInvalid ? `· ${excludedB} excluidas` : ""}
            </div>
            <div className="grid grid-cols-2 gap-2">
              <select
                value={sessionBId ?? ""}
                onChange={(e) => setSessionBId(Number(e.target.value))}
                className="rounded border border-slate-700 bg-slate-950 px-2 py-1"
              >
                {sessions.map((s) => (
                  <option key={s.id} value={s.id}>
                    S#{s.id} {s.trackName}
                  </option>
                ))}
              </select>
              <select
                value={lapBId ?? ""}
                onChange={(e) => setLapBId(Number(e.target.value))}
                className="rounded border border-slate-700 bg-slate-950 px-2 py-1"
              >
                {visibleB.map((l) => (
                  <option key={l.id} value={l.id}>
                    V{l.lapNumber} · {formatLapTime(l.lapTimeSec)} {!l.isValid ? "(Inv)" : ""}
                  </option>
                ))}
              </select>
            </div>
          </div>
        </div>

        <label className="mt-3 inline-flex items-center gap-2 text-xs text-slate-400">
          <input
            type="checkbox"
            checked={includeInvalid}
            onChange={(e) => setIncludeInvalid(e.target.checked)}
          />
          Incluir vueltas inválidas, outlaps e inlaps (por defecto excluidas)
        </label>
      </div>

      {error && (
        <div className="rounded border border-rose-500/40 bg-rose-950/50 px-3 py-2 text-xs text-rose-200">
          {error}
        </div>
      )}

      {comparison ? (
        <>
          <div className="rounded border border-slate-800 bg-slate-900/70 p-4">
            <LapTraceChart
              samplesA={comparison.samplesA}
              samplesB={comparison.samplesB}
              deltaTraceSec={comparison.deltaTraceSec}
              labelA={`S#${comparison.sessionA.id} V${comparison.lapA.lapNumber} (${formatLapTime(
                comparison.lapA.lapTimeSec
              )})`}
              labelB={`S#${comparison.sessionB.id} V${comparison.lapB.lapNumber} (${formatLapTime(
                comparison.lapB.lapTimeSec
              )})`}
              trackLengthM={comparison.sessionA.trackLengthM}
            />
          </div>

          <div className="rounded border border-slate-800 bg-slate-900/70 p-4">
            <h3 className="mb-2 text-sm font-medium text-slate-200">
              Análisis por Segmentos Geométricos ({comparison.segments.length})
            </h3>
            <div className="max-h-72 overflow-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-slate-800 text-slate-400">
                  <tr>
                    <th className="py-1.5 pr-2">Segmento</th>
                    <th className="py-1.5 pr-2">Rango (m)</th>
                    <th className="py-1.5 pr-2 text-right">Δ Tiempo</th>
                    <th className="py-1.5 pr-2 text-right">Vmin A/B</th>
                    <th className="py-1.5 pr-2 text-right">Frenada Δm</th>
                    <th className="py-1.5 pr-2 text-right">Coasting A/B</th>
                    <th className="py-1.5 text-right">Full THR delay</th>
                  </tr>
                </thead>
                <tbody>
                  {comparison.segments.map((seg) => (
                    <tr key={seg.segmentId} className="border-b border-slate-800/60 tabular-nums">
                      <td className="py-1.5 pr-2 font-mono text-[11px]">{seg.segmentId}</td>
                      <td className="py-1.5 pr-2 text-slate-400">
                        {Math.round(seg.startDistM)}–{Math.round(seg.endDistM)}
                      </td>
                      <td
                        className={`py-1.5 pr-2 text-right font-medium ${
                          seg.deltaTimeSec <= 0 ? "text-emerald-300" : "text-rose-300"
                        }`}
                      >
                        {seg.deltaTimeSec >= 0 ? "+" : ""}
                        {seg.deltaTimeSec.toFixed(3)}s
                      </td>
                      <td className="py-1.5 pr-2 text-right">
                        {seg.minSpeedKmhA.toFixed(1)} / {seg.minSpeedKmhB.toFixed(1)}
                      </td>
                      <td className="py-1.5 pr-2 text-right">
                        {seg.brakeStartDeltaM >= 0 ? "+" : ""}
                        {seg.brakeStartDeltaM.toFixed(1)}m
                      </td>
                      <td className="py-1.5 pr-2 text-right">
                        {seg.coastingPctA.toFixed(1)}% / {seg.coastingPctB.toFixed(1)}%
                      </td>
                      <td className="py-1.5 text-right">
                        {seg.throttleFullDelayMA.toFixed(0)}m / {seg.throttleFullDelayMB.toFixed(0)}m
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </>
      ) : (
        <div className="rounded border border-slate-800 bg-slate-900/70 p-6 text-center text-xs text-slate-400">
          Selecciona dos vueltas válidas (puedes capturar vueltas usando el Mock 60 Hz en la pestaña Monitor en Vivo).
        </div>
      )}
    </div>
  );
}
