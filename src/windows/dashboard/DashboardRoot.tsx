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
      return "bg-emerald-500/15 text-emerald-300 border-emerald-500/50";
    case CollectorState.PAUSED:
      return "bg-amber-500/15 text-amber-300 border-amber-500/50";
    case CollectorState.IN_MENU:
    case CollectorState.WAITING_SESSION:
      return "bg-sky-500/15 text-sky-300 border-sky-500/50";
    default:
      return "bg-[#1f2229] text-neutral-300 border-[#3a3f4a]";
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
    <div className="rr-shell">
      {/* Unified RaceRoom 2026 Top Broadcast Bar */}
      <header className="rr-topbar sticky top-0 z-30">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 px-5 py-2.5">
          <div className="flex items-center gap-3">
            <div className="flex h-8 -skew-x-[14deg] items-center justify-center bg-[#e1251b] px-2.5 shadow-[0_0_16px_rgba(225,37,27,0.35)]">
              <span className="skew-x-[14deg] text-sm font-black italic tracking-tight text-white">
                R3E
              </span>
            </div>
            <div>
              <h1 className="text-[15px] font-extrabold italic uppercase tracking-[0.07em] text-white leading-tight">
                RaceRoom Telemetry Hub
              </h1>
              <p className="text-[10px] font-semibold uppercase tracking-[0.08em] text-[#9298a5]">
                {status?.mappingName ?? "$R3E"} · HUD {hudState?.resolution ?? "—"} ·{" "}
                {activeSetupId ? `Setup #${activeSetupId}` : "Sin setup activo"}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <span
              className={`inline-flex -skew-x-[12deg] items-center border px-2.5 py-1 text-[10px] font-extrabold italic uppercase tracking-wider ${stateBadgeClass(
                status?.state ?? CollectorState.DISCONNECTED
              )}`}
            >
              <span className="skew-x-[12deg]">
                {status?.state ?? CollectorState.DISCONNECTED}
              </span>
            </span>
            <button
              type="button"
              onClick={() => void invoke("toggle_hud_edit_mode")}
              className={`rr-btn ${hudState?.editMode ? "rr-btn-active" : ""}`}
            >
              {hudState?.editMode ? "Bloquear HUD" : "Editar HUD"}
            </button>
            <button
              type="button"
              onClick={() => void invoke("toggle_hud_visibility")}
              className="rr-btn"
            >
              {hudState?.masterVisible ? "Ocultar HUD" : "Mostrar HUD"}
            </button>
            <button
              type="button"
              disabled={busy || !status}
              onClick={handleToggleMock}
              className="rr-btn rr-btn-primary"
            >
              {status?.mockRunning ? "Detener Mock" : "Iniciar Mock 60 Hz"}
            </button>
          </div>
        </div>

        {/* Navigation Strip with RaceRoom Red Active Underline */}
        <nav className="border-t border-[#2a2e36]/80 bg-[#121417]/90">
          <div className="mx-auto flex max-w-7xl flex-wrap px-5">
            {TABS.map((t) => (
              <button
                key={t.id}
                type="button"
                onClick={() => setTab(t.id)}
                className={`rr-tab ${tab === t.id ? "rr-tab-active" : ""}`}
              >
                {t.label}
              </button>
            ))}
          </div>
        </nav>
      </header>

      <main className="mx-auto max-w-7xl space-y-4 p-5">
        {uiError && (
          <div className="rounded-[2px] border border-rose-500/50 bg-rose-950/50 px-3 py-2 text-xs text-rose-200">
            {uiError}
          </div>
        )}

        {tab === "live" && (
          <div className="space-y-4">
            <section className="grid grid-cols-2 gap-3 md:grid-cols-4">
              <div className="rr-card border-l-2 border-l-[#e1251b] p-3.5">
                <div className="rr-label">Frames leídos</div>
                <div className="mt-1 text-2xl font-extrabold italic tabular-nums text-white">
                  {status?.framesRead ?? 0}
                </div>
              </div>
              <div className="rr-card border-l-2 border-l-amber-400 p-3.5">
                <div className="rr-label">Frames rechazados</div>
                <div className="mt-1 text-2xl font-extrabold italic tabular-nums text-amber-300">
                  {status?.framesRejected ?? 0}
                </div>
              </div>
              <div className="rr-card border-l-2 border-l-sky-400 p-3.5">
                <div className="rr-label">Buffer vuelta activa</div>
                <div className="mt-1 text-2xl font-extrabold italic tabular-nums text-white">
                  {status?.activeLapBufferLen ?? 0}
                </div>
              </div>
              <div className="rr-card border-l-2 border-l-emerald-400 p-3.5">
                <div className="rr-label">Vueltas guardadas</div>
                <div className="mt-1 text-2xl font-extrabold italic tabular-nums text-emerald-300">
                  {status?.completedLapsPersisted ?? 0}
                </div>
              </div>
            </section>

            <section className="rr-card overflow-hidden">
              <div className="rr-card-header">
                <h2 className="rr-section-title">Snapshot en Vivo · Hot Path RAM</h2>
                {snap && (
                  <span className="rounded-[2px] border border-[#3a3f4a] bg-[#0e1013] px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider text-neutral-300">
                    {sessionTypeLabel(snap.sessionType)}
                  </span>
                )}
              </div>
              <div className="p-4">
              {snap ? (
                <div className="grid grid-cols-2 gap-4 text-xs md:grid-cols-4">
                  <div>
                    <div className="rr-label">Circuito</div>
                    <div className="mt-0.5 font-bold text-white">{snap.trackName || "—"}</div>
                    <div className="text-[#9298a5]">{snap.trackLengthM.toFixed(1)} m</div>
                  </div>
                  <div>
                    <div className="rr-label">Vehículo</div>
                    <div className="mt-0.5 font-bold text-white">{snap.carName || "—"}</div>
                    <div className="text-[#9298a5]">{snap.playerName || "Piloto"}</div>
                  </div>
                  <div>
                    <div className="rr-label">Velocidad / Marcha</div>
                    <div className="mt-0.5 font-bold text-white tabular-nums">
                      {snap.speedKmh.toFixed(1)} km/h · G{snap.gear}
                    </div>
                    <div className="text-[#9298a5] tabular-nums">{Math.round(snap.rpm)} RPM</div>
                  </div>
                  <div>
                    <div className="rr-label">Vuelta / Delta</div>
                    <div className="mt-0.5 font-bold text-white tabular-nums">
                      #{snap.completedLaps + 1} · {formatLapTime(snap.lapTimeCurrentSec)}
                    </div>
                    <div className="text-[#9298a5] tabular-nums">
                      {snap.liveDeltaSec !== null
                        ? `${snap.liveDeltaSec >= 0 ? "+" : ""}${snap.liveDeltaSec.toFixed(2)}s`
                        : "--.--"}{" "}
                      · {snap.currentLapValid ? "Válida" : "Inválida"}
                    </div>
                  </div>
                  <div>
                    <div className="rr-label">Pedales / Dirección</div>
                    <div className="mt-0.5 font-bold text-white tabular-nums">
                      THR {snap.throttlePct.toFixed(0)}% · BRK {snap.brakePct.toFixed(0)}%
                    </div>
                    <div className="text-[#9298a5] tabular-nums">{Math.round(snap.steerAngleDeg)}° volante</div>
                  </div>
                  <div>
                    <div className="rr-label">Ayudas (TC / ABS)</div>
                    <div className="mt-0.5 font-bold text-white tabular-nums">
                      TC {snap.tcSetting} {snap.tcActive ? "(ACT)" : ""} · ABS {snap.absSetting}{" "}
                      {snap.absActive ? "(ACT)" : ""}
                    </div>
                  </div>
                  <div>
                    <div className="rr-label">Temp. Neumáticos (°C)</div>
                    <div className="mt-0.5 font-bold text-white tabular-nums">
                      {snap.tyreTempAvgC.map((t) => t.toFixed(0)).join(" / ")}
                    </div>
                  </div>
                  <div>
                    <div className="rr-label">Fuerzas G</div>
                    <div className="mt-0.5 font-bold text-white tabular-nums">
                      LAT {snap.gLat.toFixed(2)} · LON {snap.gLon.toFixed(2)}
                    </div>
                  </div>
                  <div className="col-span-2 md:col-span-4 border-t border-[#2a2e36] pt-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <span className="rr-label mr-2">Combustible / Autonomía</span>
                        <span className="font-extrabold tabular-nums text-emerald-300">
                          {snap.fuelStrategy.fuelLeftL.toFixed(1)} L
                        </span>
                        <span className="mx-1.5 text-[#3a3f4a]">·</span>
                        <span className="font-bold tabular-nums text-white">
                          {snap.fuelStrategy.lapsRemainingExact !== null
                            ? `${snap.fuelStrategy.lapsRemainingExact.toFixed(1)} v (${snap.fuelStrategy.lapsRemaining ?? 0} compl.)`
                            : "-- v"}
                        </span>
                        <span className="mx-1.5 text-[#3a3f4a]">·</span>
                        <span className="font-bold tabular-nums text-sky-300">
                          {formatDurationShort(snap.fuelStrategy.timeRemainingSec)}
                        </span>
                      </div>
                      <span className="inline-flex -skew-x-[12deg] border border-[#3a3f4a] bg-[#0e1013] px-2 py-0.5 text-[10px] font-extrabold text-neutral-200">
                        <span className="skew-x-[12deg]">
                          {fuelSourceLabel(snap.fuelStrategy.estimateSource)}
                        </span>
                      </span>
                    </div>
                  </div>
                </div>
              ) : (
                <p className="text-xs text-[#9298a5]">
                  Sin conexión a memoria compartida. Inicia RaceRoom o pulsa &quot;Iniciar Mock 60 Hz&quot;.
                </p>
              )}
              {status?.lastError && (
                <p className="mt-2 text-xs text-amber-300">Último evento: {status.lastError}</p>
              )}
              </div>
            </section>

            <FuelCalculatorCard
              liveSnapshot={snap}
              completedLapsPersisted={status?.completedLapsPersisted ?? 0}
            />

            <DamageDiagnosticCard diag={snap?.damageDiag ?? null} />

            <section className="grid gap-4 lg:grid-cols-2">
              <div className="rr-card overflow-hidden">
                <div className="rr-card-header">
                  <h2 className="rr-section-title">Sesiones SQLite ({sessions.length})</h2>
                </div>
                <div className="max-h-72 overflow-y-auto p-3">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-[#2a2e36] text-[10px] uppercase tracking-wider text-[#9298a5]">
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
                          className={`cursor-pointer border-b border-[#2a2e36]/60 ${
                            selectedSessionId === s.id
                              ? "bg-[#e1251b]/15 shadow-[inset_2px_0_0_#e1251b]"
                              : "hover:bg-white/[0.03]"
                          }`}
                        >
                          <td className="py-1.5 font-bold tabular-nums">#{s.id}</td>
                          <td className="py-1.5">{s.trackName}</td>
                          <td className="py-1.5 text-[#9298a5]">
                            {s.setupId ? `#${s.setupId}` : "—"}
                          </td>
                          <td className="py-1.5 text-right tabular-nums font-bold">{s.lapCount}</td>
                        </tr>
                      ))}
                      {sessions.length === 0 && (
                        <tr>
                          <td colSpan={4} className="py-4 text-center text-[#9298a5]">
                            Sin sesiones registradas todavía.
                          </td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </div>

              <div className="rr-card overflow-hidden">
                <div className="rr-card-header">
                  <h2 className="rr-section-title">
                    Vueltas de Sesión {selectedSessionId ? `#${selectedSessionId}` : ""}
                  </h2>
                </div>
                <div className="max-h-72 overflow-y-auto p-3">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-[#2a2e36] text-[10px] uppercase tracking-wider text-[#9298a5]">
                      <tr>
                        <th className="py-1.5">#</th>
                        <th className="py-1.5">Tiempo</th>
                        <th className="py-1.5">Estado</th>
                        <th className="py-1.5 text-right">Muestras 5m</th>
                      </tr>
                    </thead>
                    <tbody>
                      {laps.map((l) => (
                        <tr key={l.id} className="border-b border-[#2a2e36]/60 hover:bg-white/[0.03]">
                          <td className="py-1.5 font-bold tabular-nums">{l.lapNumber}</td>
                          <td className="py-1.5 font-mono tabular-nums">{formatLapTime(l.lapTimeSec)}</td>
                          <td className="py-1.5">
                            <span className={l.isValid ? "text-emerald-300 font-semibold" : "text-rose-300 font-semibold"}>
                              {l.isValid ? "Válida" : "Inválida"}
                            </span>
                          </td>
                          <td className="py-1.5 text-right tabular-nums">{l.sampleCount}</td>
                        </tr>
                      ))}
                      {laps.length === 0 && (
                        <tr>
                          <td colSpan={4} className="py-4 text-center text-[#9298a5]">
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
      </main>
    </div>
  );
}
