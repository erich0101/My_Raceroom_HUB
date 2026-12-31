import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { DeltaReferenceMode, HudStateDto, PressureUnit } from "../../../shared/types/hud";

interface SettingsViewProps {
  hudState: HudStateDto | null;
  dbPath: string;
  onHudStateChange: (next: HudStateDto) => void;
}

const KPA_TO_PSI = 0.1450377;
const KPA_TO_BAR = 0.01;

function kpaToDisplay(kpa: number, unit: PressureUnit): string {
  return unit === "bar" ? (kpa * KPA_TO_BAR).toFixed(2) : (kpa * KPA_TO_PSI).toFixed(1);
}

function displayToKpa(val: number, unit: PressureUnit): number {
  return unit === "bar" ? val / KPA_TO_BAR : val / KPA_TO_PSI;
}

export function SettingsView({ hudState, dbPath, onHudStateChange }: SettingsViewProps) {
  const unit: PressureUnit = hudState?.config.pressure_unit === "bar" ? "bar" : "psi";
  const [minText, setMinText] = useState("25.5");
  const [maxText, setMaxText] = useState("28.3");
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!hudState) return;
    setMinText(kpaToDisplay(hudState.config.pressure_min_kpa ?? 176.0, unit));
    setMaxText(kpaToDisplay(hudState.config.pressure_max_kpa ?? 195.0, unit));
  }, [hudState, unit]);

  const handleUnitChange = async (nextUnit: PressureUnit) => {
    if (!hudState) return;
    const updated = await invoke<HudStateDto>("save_hud_layout_cmd", {
      widgets: hudState.config.widgets,
      pressureUnit: nextUnit,
    });
    onHudStateChange(updated);
  };

  const handleDeltaMode = async (mode: DeltaReferenceMode) => {
    const updated = await invoke<HudStateDto>("set_delta_reference_mode_cmd", { mode });
    onHudStateChange(updated);
  };

  const saveWindowKpa = async (minKpa: number, maxKpa: number, label?: string) => {
    const updated = await invoke<HudStateDto>("save_pressure_window_cmd", {
      pressureMinKpa: minKpa,
      pressureMaxKpa: maxKpa,
    });
    onHudStateChange(updated);
    setNotice(
      label
        ? `Preset aplicado: ${label}`
        : `Ventana guardada: ${kpaToDisplay(minKpa, unit)} – ${kpaToDisplay(maxKpa, unit)} ${unit.toUpperCase()}`
    );
  };

  const handleSaveManualWindow = () => {
    const minVal = Number.parseFloat(minText);
    const maxVal = Number.parseFloat(maxText);
    if (!Number.isFinite(minVal) || !Number.isFinite(maxVal)) return;
    void saveWindowKpa(displayToKpa(minVal, unit), displayToKpa(maxVal, unit));
  };

  return (
    <div className="space-y-4">
      <div className="rounded border border-slate-800 bg-slate-900/70 p-4 text-xs space-y-3">
        <h2 className="text-sm font-medium text-slate-200">Preferencias del HUD Overlay</h2>
        <div className="grid gap-3 md:grid-cols-3">
          <div className="rounded border border-slate-800 bg-slate-950/60 p-3">
            <div className="text-slate-400">Resolución detectada</div>
            <div className="mt-1 text-base font-semibold">{hudState?.resolution ?? "—"}</div>
          </div>
          <div className="rounded border border-slate-800 bg-slate-950/60 p-3 space-y-1.5">
            <div className="text-slate-400">Unidad de presión de neumáticos</div>
            <div className="flex gap-2">
              {(["psi", "bar"] as PressureUnit[]).map((u) => (
                <button
                  key={u}
                  type="button"
                  onClick={() => void handleUnitChange(u)}
                  className={`rounded border px-3 py-1 font-medium uppercase ${
                    unit === u
                      ? "border-emerald-500/50 bg-emerald-600/30 text-emerald-200"
                      : "border-slate-700 bg-slate-800 text-slate-300"
                  }`}
                >
                  {u}
                </button>
              ))}
            </div>
          </div>
          <div className="rounded border border-slate-800 bg-slate-950/60 p-3 space-y-1.5">
            <div className="text-slate-400">Modo de referencia Delta</div>
            <select
              value={hudState?.deltaReferenceMode ?? "session_best"}
              onChange={(e) => void handleDeltaMode(e.target.value as DeltaReferenceMode)}
              className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1"
            >
              <option value="session_best">Mejor de sesión</option>
              <option value="historical_best">Récord histórico (SQLite)</option>
              <option value="loaded_file">Archivo JSON cargado</option>
            </select>
          </div>
        </div>
        <div className="flex gap-2 pt-1">
          <button
            type="button"
            onClick={() =>
              void invoke("reset_hud_layout_cmd").then((u) =>
                onHudStateChange(u as HudStateDto)
              )
            }
            className="rounded border border-amber-500/40 bg-amber-950/50 px-3 py-1 text-amber-200 hover:bg-amber-900/50"
          >
            Restablecer layout de esta resolución
          </button>
        </div>
      </div>

      {/* Hot Pressure Window for Per-Wheel Grip Root-Cause Diagnostics */}
      <div className="rounded border border-slate-800 bg-slate-900/70 p-4 text-xs space-y-3">
        <h2 className="text-sm font-medium text-slate-200">
          Ventana de Presión Óptima en Caliente (Diagnóstico de Grip)
        </h2>
        <p className="text-slate-400">
          Define el rango ideal de presión en caliente ({unit.toUpperCase()}) para detectar pérdida
          de adherencia por <strong className="text-sky-300">PSI ↓</strong> o{" "}
          <strong className="text-amber-300">PSI ↑</strong> en cada rueda.
        </p>

        <div className="flex flex-wrap items-end gap-3">
          <label className="space-y-1">
            <span className="text-slate-400">Mínima ({unit.toUpperCase()})</span>
            <input
              type="number"
              step={unit === "bar" ? 0.02 : 0.1}
              value={minText}
              onChange={(e) => setMinText(e.target.value)}
              className="block w-28 rounded border border-slate-700 bg-slate-950 px-2 py-1 tabular-nums"
            />
          </label>
          <label className="space-y-1">
            <span className="text-slate-400">Máxima ({unit.toUpperCase()})</span>
            <input
              type="number"
              step={unit === "bar" ? 0.02 : 0.1}
              value={maxText}
              onChange={(e) => setMaxText(e.target.value)}
              className="block w-28 rounded border border-slate-700 bg-slate-950 px-2 py-1 tabular-nums"
            />
          </label>
          <button
            type="button"
            onClick={handleSaveManualWindow}
            className="rounded bg-emerald-600 px-3 py-1.5 font-medium text-white hover:bg-emerald-500"
          >
            Guardar Rango
          </button>
        </div>

        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void saveWindowKpa(176.0, 195.0, "GT3 / DTM (25.5–28.3 PSI)")}
            className="rounded border border-slate-700 bg-slate-800 px-2.5 py-1 hover:bg-slate-700"
          >
            GT3 / DTM (25.5–28.3 PSI)
          </button>
          <button
            type="button"
            onClick={() => void saveWindowKpa(179.0, 200.0, "GT4 / Cup (26.0–29.0 PSI)")}
            className="rounded border border-slate-700 bg-slate-800 px-2.5 py-1 hover:bg-slate-700"
          >
            GT4 / Cup (26.0–29.0 PSI)
          </button>
          <button
            type="button"
            onClick={() => void saveWindowKpa(186.0, 210.0, "TCR (27.0–30.5 PSI)")}
            className="rounded border border-slate-700 bg-slate-800 px-2.5 py-1 hover:bg-slate-700"
          >
            TCR (27.0–30.5 PSI)
          </button>
        </div>
        {notice && <p className="text-emerald-300">{notice}</p>}
      </div>

      <div className="rounded border border-slate-800 bg-slate-900/70 p-4 text-xs space-y-2">
        <h2 className="text-sm font-medium text-slate-200">Rutas y Diagnóstico Local</h2>
        <div className="rounded border border-slate-800 bg-slate-950/60 p-3 space-y-1 font-mono text-[11px] text-slate-300">
          <div>SQLite WAL DB: {dbPath || "—"}</div>
          <div>Atajo Modo Edición: Ctrl + Shift + H</div>
          <div>Atajo Visibilidad HUD: Ctrl + Shift + O</div>
        </div>
        {hudState?.hotkeyWarning && (
          <p className="text-amber-300">Aviso atajos: {hudState.hotkeyWarning}</p>
        )}
      </div>
    </div>
  );
}
