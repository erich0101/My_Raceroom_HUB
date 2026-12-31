import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AiExportBundleDto, SavedExportPathsDto } from "../../../shared/types/export";
import type { SetupRecord } from "../../../shared/types/setup";
import type { LapSummary, SessionSummary } from "../../../shared/types/telemetry";

interface ExporterViewProps {
  sessions: SessionSummary[];
}

function downloadText(filename: string, content: string, mime: string) {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

export function ExporterView({ sessions }: ExporterViewProps) {
  const [setups, setSetups] = useState<SetupRecord[]>([]);
  const [sessionAId, setSessionAId] = useState<number | null>(null);
  const [sessionBId, setSessionBId] = useState<number | null>(null);
  const [lapsA, setLapsA] = useState<LapSummary[]>([]);
  const [lapsB, setLapsB] = useState<LapSummary[]>([]);
  const [lapAId, setLapAId] = useState<number | null>(null);
  const [lapBId, setLapBId] = useState<number | null>(null);
  const [setupAId, setSetupAId] = useState<number | null>(null);
  const [setupBId, setSetupBId] = useState<number | null>(null);
  const [outputDir, setOutputDir] = useState("");
  const [bundle, setBundle] = useState<AiExportBundleDto | null>(null);
  const [savedPaths, setSavedPaths] = useState<SavedExportPathsDto | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void invoke<SetupRecord[]>("list_setups_cmd", { carId: null, trackId: null }).then(setSetups);
    void invoke<string>("get_default_export_dir_cmd").then(setOutputDir);
  }, []);

  useEffect(() => {
    if (sessionAId === null && sessions.length > 0) setSessionAId(sessions[0].id);
    if (sessionBId === null && sessions.length > 0) setSessionBId(sessions[0].id);
  }, [sessions, sessionAId, sessionBId]);

  useEffect(() => {
    if (sessionAId === null) return;
    void invoke<LapSummary[]>("list_session_laps_cmd", { sessionId: sessionAId }).then((list) => {
      setLapsA(list);
      const clean = list.filter((l) => l.isValid && !l.isOutlap && !l.isInlap);
      if (clean.length > 0) setLapAId(clean[0].id);
      else if (list.length > 0) setLapAId(list[0].id);
    });
  }, [sessionAId]);

  useEffect(() => {
    if (sessionBId === null) return;
    void invoke<LapSummary[]>("list_session_laps_cmd", { sessionId: sessionBId }).then((list) => {
      setLapsB(list);
      const clean = list.filter((l) => l.isValid && !l.isOutlap && !l.isInlap);
      if (clean.length > 1) setLapBId(clean[1].id);
      else if (clean.length > 0) setLapBId(clean[0].id);
      else if (list.length > 0) setLapBId(list[0].id);
    });
  }, [sessionBId]);

  const handleGenerate = async () => {
    if (lapAId === null || lapBId === null) return;
    setError(null);
    setNotice(null);
    try {
      const res = await invoke<AiExportBundleDto>("generate_ai_export_cmd", {
        lapAId,
        lapBId,
        setupAId,
        setupBId,
      });
      setBundle(res);
      setSavedPaths(null);
      setNotice(
        `Exportación generada (${(res.jsonSizeBytes / 1024).toFixed(1)} KB JSON · sin null/NaN/Infinity).`
      );
    } catch (e) {
      setError(String(e));
    }
  };

  const handleSaveDisk = async () => {
    if (lapAId === null || lapBId === null) return;
    setError(null);
    try {
      const res = await invoke<SavedExportPathsDto>("save_ai_export_files_cmd", {
        lapAId,
        lapBId,
        setupAId,
        setupBId,
        outputDir: outputDir.trim() || null,
      });
      setSavedPaths(res);
      setNotice(`Archivos guardados en ${res.exportDir}`);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleCopyPrompt = async () => {
    if (!bundle) return;
    try {
      await navigator.clipboard.writeText(bundle.promptWithJson);
      setNotice("Prompt + Resumen JSON copiado al portapapeles.");
    } catch (e) {
      setError(`No se pudo copiar al portapapeles: ${String(e)}`);
    }
  };

  const sizeKb = bundle ? bundle.jsonSizeBytes / 1024 : 0;
  const sizeOk = bundle ? bundle.jsonSizeBytes >= 40_960 && bundle.jsonSizeBytes <= 122_880 : false;

  return (
    <div className="space-y-4">
      <div className="space-y-3 rounded border border-slate-800 bg-slate-900/70 p-4 text-xs">
        <h2 className="text-sm font-medium text-slate-200">
          Exportador de Dos Niveles para Agentes de IA (Sección 8)
        </h2>

        <div className="grid gap-3 md:grid-cols-2">
          <div className="space-y-2 rounded border border-slate-800 bg-slate-950/60 p-3">
            <div className="font-semibold text-sky-300">Línea de Base (A)</div>
            <select
              value={sessionAId ?? ""}
              onChange={(e) => setSessionAId(Number(e.target.value))}
              className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1"
            >
              {sessions.map((s) => (
                <option key={s.id} value={s.id}>
                  S#{s.id} {s.trackName} ({s.lapCount} v)
                </option>
              ))}
            </select>
            <select
              value={lapAId ?? ""}
              onChange={(e) => setLapAId(Number(e.target.value))}
              className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1"
            >
              {lapsA.map((l) => (
                <option key={l.id} value={l.id}>
                  V{l.lapNumber} · {l.lapTimeSec.toFixed(3)}s {l.isValid ? "" : "(Inv)"}
                </option>
              ))}
            </select>
            <select
              value={setupAId ?? ""}
              onChange={(e) => setSetupAId(e.target.value ? Number(e.target.value) : null)}
              className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1"
            >
              <option value="">Setup vinculado a sesión (auto)</option>
              {setups.map((s) => (
                <option key={s.id} value={s.id}>
                  #{s.id} {s.tag}
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-2 rounded border border-slate-800 bg-slate-950/60 p-3">
            <div className="font-semibold text-orange-300">Tanda Modificada (B)</div>
            <select
              value={sessionBId ?? ""}
              onChange={(e) => setSessionBId(Number(e.target.value))}
              className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1"
            >
              {sessions.map((s) => (
                <option key={s.id} value={s.id}>
                  S#{s.id} {s.trackName} ({s.lapCount} v)
                </option>
              ))}
            </select>
            <select
              value={lapBId ?? ""}
              onChange={(e) => setLapBId(Number(e.target.value))}
              className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1"
            >
              {lapsB.map((l) => (
                <option key={l.id} value={l.id}>
                  V{l.lapNumber} · {l.lapTimeSec.toFixed(3)}s {l.isValid ? "" : "(Inv)"}
                </option>
              ))}
            </select>
            <select
              value={setupBId ?? ""}
              onChange={(e) => setSetupBId(e.target.value ? Number(e.target.value) : null)}
              className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1"
            >
              <option value="">Setup vinculado a sesión (auto)</option>
              {setups.map((s) => (
                <option key={s.id} value={s.id}>
                  #{s.id} {s.tag}
                </option>
              ))}
            </select>
          </div>
        </div>

        <label className="block space-y-1">
          <span className="text-slate-400">Carpeta de salida</span>
          <input
            value={outputDir}
            onChange={(e) => setOutputDir(e.target.value)}
            className="w-full rounded border border-slate-700 bg-slate-950 px-2 py-1"
          />
        </label>

        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            disabled={lapAId === null || lapBId === null}
            onClick={() => void handleGenerate()}
            className="rounded bg-emerald-600 px-3 py-1.5 font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
          >
            Generar Previsualización (.JSON / .MD / .CSV)
          </button>
          <button
            type="button"
            disabled={!bundle}
            onClick={() => void handleCopyPrompt()}
            className="rounded bg-sky-600 px-3 py-1.5 font-medium text-white hover:bg-sky-500 disabled:opacity-50"
          >
            Copiar Prompt + Resumen
          </button>
          <button
            type="button"
            disabled={lapAId === null || lapBId === null}
            onClick={() => void handleSaveDisk()}
            className="rounded border border-slate-600 bg-slate-800 px-3 py-1.5 font-medium text-slate-100 hover:bg-slate-700 disabled:opacity-50"
          >
            Guardar .JSON + .MD + .CSV en Disco
          </button>
        </div>
      </div>

      {error && (
        <div className="rounded border border-rose-500/40 bg-rose-950/50 px-3 py-2 text-xs text-rose-200">
          {error}
        </div>
      )}
      {notice && (
        <div className="rounded border border-emerald-500/40 bg-emerald-950/50 px-3 py-2 text-xs text-emerald-200">
          {notice}
        </div>
      )}
      {savedPaths && (
        <div className="rounded border border-slate-800 bg-slate-900/70 p-3 text-[11px] text-slate-300 space-y-1">
          <div><strong>JSON:</strong> {savedPaths.jsonPath}</div>
          <div><strong>MD:</strong> {savedPaths.mdPath}</div>
          <div><strong>CSV (10m):</strong> {savedPaths.csvPath}</div>
        </div>
      )}

      {bundle && (
        <div className="space-y-3 rounded border border-slate-800 bg-slate-900/70 p-4 text-xs">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span
                className={`rounded border px-2 py-0.5 font-medium ${
                  sizeOk
                    ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-300"
                    : "border-amber-500/40 bg-amber-500/15 text-amber-200"
                }`}
              >
                JSON: {sizeKb.toFixed(1)} KB {sizeOk ? "(OK: 40–120 KB)" : ""}
              </span>
              <span className="rounded border border-sky-500/40 bg-sky-500/15 px-2 py-0.5 text-sky-300">
                Sin null / NaN / Infinity
              </span>
            </div>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => downloadText(bundle.jsonFileName, bundle.jsonContent, "application/json")}
                className="rounded border border-slate-700 bg-slate-800 px-2 py-1 hover:bg-slate-700"
              >
                Descargar JSON
              </button>
              <button
                type="button"
                onClick={() => downloadText(bundle.mdFileName, bundle.markdownContent, "text/markdown")}
                className="rounded border border-slate-700 bg-slate-800 px-2 py-1 hover:bg-slate-700"
              >
                Descargar MD
              </button>
              <button
                type="button"
                onClick={() => downloadText(bundle.csvFileName, bundle.csvContent, "text/csv")}
                className="rounded border border-slate-700 bg-slate-800 px-2 py-1 hover:bg-slate-700"
              >
                Descargar CSV (10m)
              </button>
            </div>
          </div>

          <pre className="max-h-72 overflow-auto rounded border border-slate-800 bg-slate-950 p-3 font-mono text-[10px] leading-relaxed text-slate-300">
            {bundle.promptWithJson.slice(0, 6000)}
            {bundle.promptWithJson.length > 6000 ? "\n... (truncado en vista previa)" : ""}
          </pre>
        </div>
      )}
    </div>
  );
}
