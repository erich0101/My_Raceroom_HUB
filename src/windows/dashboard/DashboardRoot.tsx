import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { CollectorState, sessionTypeLabel } from "../../shared/constants/memory_flags";
import type { HudStateDto } from "../../shared/types/hud";
import type { CollectorStatus, LapSummary, SessionSummary } from "../../shared/types/telemetry";
import { DamageDiagnosticCard } from "./components/DamageDiagnosticCard";
import { FuelCalculatorCard } from "./components/FuelCalculatorCard";
import { AnalysisView } from "./views/AnalysisView";
import { ExporterView } from "./views/ExporterView";
import { SettingsView } from "./views/SettingsView";
import { SetupManagerView } from "./views/SetupManagerView";

type TabId = "live" | "setups" | "analysis" | "exporter" | "settings";

const TABS: Array<{ id: TabId; label: string }> = [
  { id: "live", label: "Monitor en Vivo" },
  { id: "setups", label: "Setups & Diff" },
  { id: "analysis", label: "Comparador de Trazas" },
  { id: "exporter", label: "Exportador IA" },
  { id: "settings", label: "Ajustes" },
];

function formatLapTime(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "--:--.---";
  const mins = Math.floor(sec / 60);
  const rem = sec - mins * 60;
  return `${mins}:${rem.toFixed(3).padStart(6, "0")}`;
}

function formatDurationShort(sec: number | null): string {
  if (sec === null || !Number.isFinite(sec) || sec <= 0) return "--m --s";
  const totalSec = Math.round(sec);
  if (totalSec >= 3600) {
    const hrs = Math.floor(totalSec / 3600);
    const mins = Math.floor((totalSec % 3600) / 60);
    return `${hrs}h ${String(mins).padStart(2, "0")}m`;
  }
  const mins = Math.floor(totalSec / 60);
  const rem = totalSec % 60;
  return `${mins}m ${String(rem).padStart(2, "0")}s`;
}

function fuelSourceLabel(source: string): string {
  switch (source) {
    case "LIVE_MEASURED":
      return "VIVO";
    case "HISTORICAL_DB":
      return "HIST";
    case "SIM_ESTIMATE":
      return "EST";
    default:
      return "CALC";
  }
}

function stateBadgeClass(state: CollectorState): string {
  switch (state) {
    case CollectorState.ON_TRACK:
      return "bg-emerald-500/20 text-emerald-300 border-emerald-500/40";
    case CollectorState.PAUSED:
      return "bg-amber-500/20 text-amber-300 border-amber-500/40";
    case CollectorState.IN_MENU:
    case CollectorState.WAITING_SESSION:
      return "bg-sky-500/20 text-sky-300 border-sky-500/40";
    default:
      return "bg-slate-800 text-slate-300 border-slate-700";
  }
}

export function DashboardRoot() {
  const [tab, setTab] = useState<TabId>("live");
  const [status, setStatus] = useState<CollectorStatus | null>(null);
  const [hudState, setHudState] = useState<HudStateDto | null>(null);
  const [activeSetupId, setActiveSetupId] = useState<number | null>(null);
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [selectedSessionId, setSelectedSessionId] = useState<number | null>(null);
  const [laps, setLaps] = useState<LapSummary[]>([]);
  const [uiError, setUiError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const refreshStatus = useCallback(async () => {
    try {
      const next = await invoke<CollectorStatus>("get_collector_status");
      setStatus(next);
      setUiError(null);
    } catch (err) {
      setUiError(String(err));
    }
  }, []);

  const refreshHud = useCallback(async () => {
    try {
      const next = await invoke<HudStateDto>("get_hud_state");
      setHudState(next);
    } catch (err) {
      setUiError(String(err));
    }
  }, []);

  const refreshSessions = useCallback(async () => {
    try {
      const list = await invoke<SessionSummary[]>("list_sessions_cmd");
      setSessions(list);
      if (selectedSessionId === null && list.length > 0) {
        setSelectedSessionId(list[0].id);
      }
    } catch (err) {
      setUiError(String(err));
    }
  }, [selectedSessionId]);

  const refreshLaps = useCallback(async (sessionId: number | null) => {
    if (sessionId === null) {
      setLaps([]);
      return;
    }
    try {
      const list = await invoke<LapSummary[]>("list_session_laps_cmd", { sessionId });
      setLaps(list);
    } catch (err) {
      setUiError(String(err));
    }
  }, []);

  useEffect(() => {
    void refreshStatus();
    void refreshHud();
    void refreshSessions();
    void invoke<number | null>("get_active_setup_cmd").then(setActiveSetupId);

    let unlisten: (() => void) | null = null;
    void listen<HudStateDto>("hud:state", (ev) => {
      setHudState(ev.payload);
    }).then((fn) => {
      unlisten = fn;
    });

    const fast = window.setInterval(() => void refreshStatus(), 250);
    const slow = window.setInterval(() => void refreshSessions(), 2000);
    return () => {
      window.clearInterval(fast);
      window.clearInterval(slow);
      if (unlisten) unlisten();
    };
  }, [refreshStatus, refreshHud, refreshSessions]);

  useEffect(() => {
    void refreshLaps(selectedSessionId);
    const timer = window.setInterval(() => void refreshLaps(selectedSessionId), 2000);
    return () => window.clearInterval(timer);
  }, [selectedSessionId, refreshLaps]);

  const handleToggleMock = async () => {
    if (!status) return;
    setBusy(true);
    try {
      if (status.mockRunning) {
        await invoke("stop_mock_telemetry");
      } else {
        await invoke("start_mock_telemetry");
      }
      await refreshStatus();
      await refreshSessions();
    } catch (err) {
      setUiError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const snap = status?.snapshot ?? null;

  return (
    <div className="min-h-screen bg-slate-950 p-5 text-slate-100">
      <div className="mx-auto max-w-7xl space-y-4">
        <header className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
          <div>
            <h1 className="text-lg font-semibold tracking-tight">
              R3E Telemetry &amp; AI Setup Analyst
            </h1>
            <p className="text-[11px] text-slate-400">
              {status?.mappingName ?? "$R3E"} · HUD {hudState?.resolution ?? "—"} ·{" "}
              {activeSetupId ? `Setup activo #${activeSetupId}` : "Sin setup activo"}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <span
              className={`rounded border px-2 py-1 font-medium ${stateBadgeClass(
                status?.state ?? CollectorState.DISCONNECTED
              )}`}
            >
              {status?.state ?? CollectorState.DISCONNECTED}
            </span>
            <button
              type="button"
              onClick={() => void invoke("toggle_hud_edit_mode")}
              className="rounded border border-slate-700 bg-slate-800 px-2.5 py-1 hover:bg-slate-700"
            >
              {hudState?.editMode ? "Bloquear HUD" : "Editar HUD"}
            </button>
            <button
              type="button"
              onClick={() => void invoke("toggle_hud_visibility")}
              className="rounded border border-slate-700 bg-slate-800 px-2.5 py-1 hover:bg-slate-700"
            >
              {hudState?.masterVisible ? "Ocultar HUD" : "Mostrar HUD"}
            </button>
            <button
              type="button"
              disabled={busy || !status}
              onClick={handleToggleMock}
              className="rounded bg-emerald-600 px-3 py-1 font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
            >
              {status?.mockRunning ? "Detener Mock 60 Hz" : "Iniciar Mock 60 Hz"}
            </button>
          </div>
        </header>

        {/* Navigation Tabs */}
        <nav className="flex flex-wrap gap-1 border-b border-slate-800 pb-2 text-xs">
          {TABS.map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id)}
              className={`rounded px-3 py-1.5 font-medium transition-colors ${
                tab === t.id
                  ? "bg-slate-800 text-emerald-300 border border-slate-700"
                  : "text-slate-400 hover:bg-slate-900 hover:text-slate-200 border border-transparent"
              }`}
            >
              {t.label}
            </button>
          ))}
        </nav>

        {uiError && (
          <div className="rounded border border-rose-500/40 bg-rose-950/50 px-3 py-2 text-xs text-rose-200">
            {uiError}
          </div>
        )}

        {tab === "live" && (
          <div className="space-y-4">
            <section className="grid grid-cols-2 gap-3 md:grid-cols-4">
              <div className="rounded border border-slate-800 bg-slate-900/70 p-3">
                <div className="text-[11px] uppercase tracking-wider text-slate-400">
                  Frames leídos
                </div>
                <div className="mt-1 text-2xl font-semibold">{status?.framesRead ?? 0}</div>
              </div>
              <div className="rounded border border-slate-800 bg-slate-900/70 p-3">
                <div className="text-[11px] uppercase tracking-wider text-slate-400">
                  Frames rechazados
                </div>
                <div className="mt-1 text-2xl font-semibold text-amber-300">
                  {status?.framesRejected ?? 0}
                </div>
              </div>
              <div className="rounded border border-slate-800 bg-slate-900/70 p-3">
                <div className="text-[11px] uppercase tracking-wider text-slate-400">
                  Buffer vuelta activa
                </div>
                <div className="mt-1 text-2xl font-semibold">
                  {status?.activeLapBufferLen ?? 0}
                </div>
              </div>
              <div className="rounded border border-slate-800 bg-slate-900/70 p-3">
                <div className="text-[11px] uppercase tracking-wider text-slate-400">
                  Vueltas guardadas
                </div>
                <div className="mt-1 text-2xl font-semibold text-emerald-300">
                  {status?.completedLapsPersisted ?? 0}
                </div>
              </div>
            </section>

            <section className="rounded border border-slate-800 bg-slate-900/70 p-4">
              <h2 className="mb-3 text-sm font-medium text-slate-200">
                Snapshot en vivo (Hot Path RAM)
              </h2>
              {snap ? (
                <div className="grid grid-cols-2 gap-3 text-xs md:grid-cols-4">
                  <div>
                    <div className="text-slate-400">Circuito</div>
                    <div className="font-medium">{snap.trackName || "—"}</div>
                    <div className="text-slate-500">{snap.trackLengthM.toFixed(1)} m</div>
                  </div>
                  <div>
                    <div className="text-slate-400">Vehículo</div>
                    <div className="font-medium">{snap.carName || "—"}</div>
                    <div className="text-slate-500">{sessionTypeLabel(snap.sessionType)}</div>
                  </div>
                  <div>
                    <div className="text-slate-400">Velocidad / Marcha</div>
                    <div className="font-medium">
                      {snap.speedKmh.toFixed(1)} km/h · G{snap.gear}
                    </div>
                    <div className="text-slate-500">{Math.round(snap.rpm)} RPM</div>
                  </div>
                  <div>
                    <div className="text-slate-400">Vuelta / Delta</div>
                    <div className="font-medium">
                      #{snap.completedLaps + 1} · {formatLapTime(snap.lapTimeCurrentSec)}
                    </div>
                    <div className="text-slate-500">
                      {snap.liveDeltaSec !== null
                        ? `${snap.liveDeltaSec >= 0 ? "+" : ""}${snap.liveDeltaSec.toFixed(2)}s`
                        : "--.--"}{" "}
                      · {snap.currentLapValid ? "Válida" : "Inválida"}
                    </div>
                  </div>
                  <div>
                    <div className="text-slate-400">Pedales / Dirección</div>
                    <div className="font-medium">
                      THR {snap.throttlePct.toFixed(0)}% · BRK {snap.brakePct.toFixed(0)}%
                    </div>
                    <div className="text-slate-500">{Math.round(snap.steerAngleDeg)}° volante</div>
                  </div>
                  <div>
                    <div className="text-slate-400">Ayudas (TC / ABS)</div>
                    <div className="font-medium">
                      TC {snap.tcSetting} {snap.tcActive ? "(ACT)" : ""} · ABS {snap.absSetting}{" "}
                      {snap.absActive ? "(ACT)" : ""}
                    </div>
                  </div>
                  <div>
                    <div className="text-slate-400">Temp. Neumáticos (°C)</div>
                    <div className="font-medium">
                      {snap.tyreTempAvgC.map((t) => t.toFixed(0)).join(" / ")}
                    </div>
                  </div>
                  <div>
                    <div className="text-slate-400">Fuerzas G</div>
                    <div className="font-medium">
                      LAT {snap.gLat.toFixed(2)} · LON {snap.gLon.toFixed(2)}
                    </div>
                  </div>
                  <div className="col-span-2 md:col-span-4 border-t border-slate-800/80 pt-2">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <span className="text-slate-400">Combustible / Autonomía: </span>
                        <span className="font-semibold tabular-nums text-emerald-300">
                          {snap.fuelStrategy.fuelLeftL.toFixed(1)} L
                        </span>
                        <span className="mx-1.5 text-slate-600">·</span>
                        <span className="font-semibold tabular-nums text-slate-100">
                          {snap.fuelStrategy.lapsRemainingExact !== null
                            ? `${snap.fuelStrategy.lapsRemainingExact.toFixed(1)} v (${snap.fuelStrategy.lapsRemaining ?? 0} compl.)`
                            : "-- v"}
                        </span>
                        <span className="mx-1.5 text-slate-600">·</span>
                        <span className="font-semibold tabular-nums text-cyan-300">
                          {formatDurationShort(snap.fuelStrategy.timeRemainingSec)}
                        </span>
                      </div>
                      <span className="rounded border border-slate-700 bg-slate-800 px-1.5 py-0.5 text-[10px] font-semibold text-slate-200">
                        {fuelSourceLabel(snap.fuelStrategy.estimateSource)}
                      </span>
                    </div>
                  </div>
                </div>
              ) : (
                <p className="text-xs text-slate-400">
                  Sin conexión a memoria compartida. Inicia RaceRoom o pulsa &quot;Iniciar Mock 60 Hz&quot;.
                </p>
              )}
              {status?.lastError && (
                <p className="mt-2 text-xs text-amber-300">Último evento: {status.lastError}</p>
              )}
            </section>

            <FuelCalculatorCard
              liveSnapshot={snap}
              completedLapsPersisted={status?.completedLapsPersisted ?? 0}
            />

            <DamageDiagnosticCard diag={snap?.damageDiag ?? null} />

            <section className="grid gap-4 lg:grid-cols-2">
              <div className="rounded border border-slate-800 bg-slate-900/70 p-4">
                <h2 className="mb-3 text-sm font-medium text-slate-200">
                  Sesiones SQLite ({sessions.length})
                </h2>
                <div className="max-h-72 overflow-y-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-slate-800 text-slate-400">
                      <tr>
                        <th className="py-1.5">ID</th>
                        <th className="py-1.5">Circuito</th>
                        <th className="py-1.5">Setup</th>
                        <th className="py-1.5 text-right">Vueltas</th>
                      </tr>
                    </thead>
                    <tbody>
                      {sessions.map((s) => (
                        <tr
                          key={s.id}
                          onClick={() => setSelectedSessionId(s.id)}
                          className={`cursor-pointer border-b border-slate-800/60 ${
                            selectedSessionId === s.id
                              ? "bg-slate-800/80"
                              : "hover:bg-slate-800/40"
                          }`}
                        >
                          <td className="py-1.5">#{s.id}</td>
                          <td className="py-1.5">{s.trackName}</td>
                          <td className="py-1.5 text-slate-400">
                            {s.setupId ? `#${s.setupId}` : "—"}
                          </td>
                          <td className="py-1.5 text-right">{s.lapCount}</td>
                        </tr>
                      ))}
                      {sessions.length === 0 && (
                        <tr>
                          <td colSpan={4} className="py-4 text-center text-slate-500">
                            Sin sesiones registradas todavía.
                          </td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </div>

              <div className="rounded border border-slate-800 bg-slate-900/70 p-4">
                <h2 className="mb-3 text-sm font-medium text-slate-200">
                  Vueltas de sesión {selectedSessionId ? `#${selectedSessionId}` : ""}
                </h2>
                <div className="max-h-72 overflow-y-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-slate-800 text-slate-400">
                      <tr>
                        <th className="py-1.5">#</th>
                        <th className="py-1.5">Tiempo</th>
                        <th className="py-1.5">Estado</th>
                        <th className="py-1.5 text-right">Muestras 5m</th>
                      </tr>
                    </thead>
                    <tbody>
                      {laps.map((l) => (
                        <tr key={l.id} className="border-b border-slate-800/60">
                          <td className="py-1.5">{l.lapNumber}</td>
                          <td className="py-1.5">{formatLapTime(l.lapTimeSec)}</td>
                          <td className="py-1.5">
                            <span className={l.isValid ? "text-emerald-300" : "text-rose-300"}>
                              {l.isValid ? "Válida" : "Inválida"}
                            </span>
                          </td>
                          <td className="py-1.5 text-right">{l.sampleCount}</td>
                        </tr>
                      ))}
                      {laps.length === 0 && (
                        <tr>
                          <td colSpan={4} className="py-4 text-center text-slate-500">
                            Selecciona una sesión o completa una vuelta.
                          </td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </div>
            </section>
          </div>
        )}

        {tab === "setups" && (
          <SetupManagerView
            sessions={sessions}
            activeSetupId={activeSetupId}
            onActiveSetupChange={setActiveSetupId}
            onSessionsChanged={() => void refreshSessions()}
          />
        )}

        {tab === "analysis" && <AnalysisView sessions={sessions} />}

        {tab === "exporter" && <ExporterView sessions={sessions} />}

        {tab === "settings" && (
          <SettingsView
            hudState={hudState}
            dbPath={status?.dbPath ?? ""}
            onHudStateChange={setHudState}
          />
        )}
      </div>
    </div>
  );
}
