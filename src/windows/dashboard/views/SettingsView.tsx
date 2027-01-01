import { useEffect, useRef, useState, type ChangeEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  AudioMode,
  AudioStatusDto,
  DeltaReferenceMode,
  HudStateDto,
  PressureUnit,
} from "../../../shared/types/hud";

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
  const [avatarNotice, setAvatarNotice] = useState<string | null>(null);
  const [audioStatus, setAudioStatus] = useState<AudioStatusDto | null>(null);
  const avatarInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    let active = true;
    const pollAudio = () => {
      void invoke<AudioStatusDto>("get_audio_status_cmd")
        .then((res) => {
          if (active) setAudioStatus(res);
        })
        .catch(() => {});
    };
    pollAudio();
    const timer = window.setInterval(pollAudio, 2000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, []);

  const handleAudioMode = async (mode: AudioMode) => {
    try {
      const res = await invoke<AudioStatusDto>("set_audio_mode_cmd", { mode });
      setAudioStatus(res);
    } catch {
      // Ignore transient error
    }
  };

  const handleToggleBeeps = async () => {
    const current = audioStatus?.beepsEnabled ?? hudState?.config.beeps_enabled ?? true;
    try {
      const res = await invoke<AudioStatusDto>("set_audio_beeps_cmd", {
        enabled: !current,
      });
      setAudioStatus(res);
    } catch {
      // Ignore transient error
    }
  };

  const handleVoiceChange = async (voiceId: string) => {
    try {
      const res = await invoke<AudioStatusDto>("set_engineer_voice_cmd", {
        voiceId: voiceId || null,
      });
      setAudioStatus(res);
    } catch {
      // Ignore transient error
    }
  };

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

  const handleAvatarSelected = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;

    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = async () => {
        const size = 192;
        const canvas = document.createElement("canvas");
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext("2d");
        if (!ctx) return;

        // Center-crop square keeping upper face area nicely framed
        const side = Math.min(img.width, img.height);
        const sx = (img.width - side) / 2;
        const sy = Math.max(0, (img.height - side) * 0.25);
        ctx.drawImage(img, sx, sy, side, side, 0, 0, size, size);

        const dataUrl = canvas.toDataURL("image/jpeg", 0.88);
        try {
          const updated = await invoke<HudStateDto>("save_driver_avatar_cmd", {
            avatarDataUrl: dataUrl,
          });
          onHudStateChange(updated);
          setAvatarNotice("Foto de piloto guardada localmente en el HUD.");
        } catch (err) {
          setAvatarNotice(`Error al guardar foto: ${String(err)}`);
        }
      };
      if (typeof reader.result === "string") {
        img.src = reader.result;
      }
    };
    reader.readAsDataURL(file);
  };

  const handleClearAvatar = async () => {
    try {
      const updated = await invoke<HudStateDto>("save_driver_avatar_cmd", {
        avatarDataUrl: null,
      });
      onHudStateChange(updated);
      setAvatarNotice("Foto eliminada (se mostrarán tus iniciales).");
    } catch (err) {
      setAvatarNotice(`Error al quitar foto: ${String(err)}`);
    }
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

      {/* Driver Profile Photo for HUD Cluster */}
      <div className="rounded border border-slate-800 bg-slate-900/70 p-4 text-xs space-y-3">
        <h2 className="text-sm font-medium text-slate-200">
          Foto de Perfil del Piloto (Overlay Marchas / RPM)
        </h2>
        <div className="flex flex-wrap items-center gap-4">
          {hudState?.config.driver_avatar ? (
            <img
              src={hudState.config.driver_avatar}
              alt="Avatar piloto"
              className="h-16 w-16 rounded-full border-2 border-sky-400/70 object-cover object-top"
            />
          ) : (
            <div className="flex h-16 w-16 items-center justify-center rounded-full border-2 border-slate-700 bg-slate-800 text-lg font-bold text-slate-300">
              P
            </div>
          )}
          <div className="space-y-2">
            <p className="text-slate-400">
              Se guarda localmente en <code className="text-slate-300">%APPDATA%\R3ETelemetry\config.json</code>{" "}
              (nunca se sube a GitHub).
            </p>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => avatarInputRef.current?.click()}
                className="rounded bg-sky-600 px-3 py-1 font-medium text-white hover:bg-sky-500"
              >
                Elegir foto (.jpg / .png / .webp)
              </button>
              {hudState?.config.driver_avatar && (
                <button
                  type="button"
                  onClick={() => void handleClearAvatar()}
                  className="rounded border border-slate-700 bg-slate-800 px-3 py-1 text-slate-200 hover:bg-slate-700"
                >
                  Quitar foto
                </button>
              )}
              <input
                ref={avatarInputRef}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                onChange={handleAvatarSelected}
                className="hidden"
              />
            </div>
          </div>
        </div>
        {avatarNotice && <p className="text-emerald-300">{avatarNotice}</p>}
      </div>

      {/* Local Spanish Race Engineer & Audio Controls */}
      <div className="rounded border border-slate-800 bg-slate-900/70 p-4 text-xs space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-medium text-slate-200">
              Ingeniero de Pista Local / Voces (Español Latino)
            </h2>
            <p className="text-[11px] text-slate-400">
              Motor activo:{" "}
              <span className="font-medium text-sky-300">
                {audioStatus?.backendLabel ?? "Detectando..."}
              </span>{" "}
              · Bips preventivos de frenada, banderas amarillas (adelante/atrás), combustible pre-carrera, sectores, rivales, neumáticos, presiones y posición.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {(
            [
              { id: "silent", label: "Silencio" },
              { id: "beeps_critical", label: "Solo bips y críticos" },
              { id: "full", label: "Ingeniero Completo" },
            ] as Array<{ id: AudioMode; label: string }>
          ).map((item) => {
            const active = (audioStatus?.mode ?? hudState?.config.audio_mode ?? "full") === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => void handleAudioMode(item.id)}
                className={`rounded border px-3 py-1 font-medium ${
                  active
                    ? "border-emerald-500/60 bg-emerald-600/25 text-emerald-200"
                    : "border-slate-700 bg-slate-800 text-slate-300 hover:bg-slate-700"
                }`}
              >
                {item.label}
              </button>
            );
          })}

          <button
            type="button"
            onClick={() => void handleToggleBeeps()}
            className={`rounded border px-3 py-1 font-medium ${
              (audioStatus?.beepsEnabled ?? hudState?.config.beeps_enabled ?? true)
                ? "border-amber-500/60 bg-amber-600/25 text-amber-200"
                : "border-slate-700 bg-slate-800 text-slate-400 hover:bg-slate-700"
            }`}
          >
            Bips: {(audioStatus?.beepsEnabled ?? hudState?.config.beeps_enabled ?? true) ? "ON" : "OFF"}
          </button>

          <div className="flex-1" />

          <button
            type="button"
            onClick={() => void invoke("test_brake_beep_cmd")}
            className="rounded border border-amber-500/40 bg-amber-950/50 px-2.5 py-1 text-amber-200 hover:bg-amber-900/50"
          >
            Probar Bip (800 Hz)
          </button>
          <button
            type="button"
            onClick={() =>
              void invoke("test_engineer_voice_cmd", {
                text: "Prueba de radio confirmada. Ingeniero de pista en español listo.",
              })
            }
            className="rounded border border-sky-500/40 bg-sky-950/50 px-2.5 py-1 text-sky-200 hover:bg-sky-900/50"
          >
            Probar Voz
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-3 rounded border border-slate-800 bg-slate-950/60 px-3 py-2">
          <span className="text-[11px] font-medium text-slate-300">
            Voz masculina offline:
          </span>
          <select
            value={audioStatus?.selectedVoice ?? hudState?.config.selected_voice ?? ""}
            onChange={(e) => void handleVoiceChange(e.target.value)}
            className="min-w-[260px] flex-1 rounded border border-slate-700 bg-slate-900 px-2.5 py-1 text-xs text-slate-100"
          >
            {audioStatus?.availableVoices && audioStatus.availableVoices.length > 0 ? (
              audioStatus.availableVoices.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.label}
                </option>
              ))
            ) : (
              <option value="">Windows SAPI Offline (Automático)</option>
            )}
          </select>
        </div>

        <div className="rounded border border-slate-800 bg-slate-950/60 p-2.5">
          <div className="mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
            Últimos avisos de radio ({audioStatus?.recentMessages.length ?? 0})
          </div>
          {audioStatus && audioStatus.recentMessages.length > 0 ? (
            <ul className="max-h-40 space-y-1 overflow-y-auto text-[11px]">
              {audioStatus.recentMessages.map((entry, idx) => (
                <li
                  key={`${entry.timestamp}-${idx}`}
                  className="flex items-start gap-2 border-b border-slate-800/60 pb-1 last:border-b-0"
                >
                  <span className="shrink-0 font-mono text-[10px] text-slate-500">
                    {entry.timestamp}
                  </span>
                  <span
                    className={`shrink-0 rounded px-1 py-0 text-[9px] font-bold ${
                      entry.priority === "CRITICAL"
                        ? "bg-rose-500/20 text-rose-300"
                        : entry.priority === "WARNING"
                          ? "bg-amber-500/20 text-amber-300"
                          : "bg-sky-500/20 text-sky-300"
                    }`}
                  >
                    {entry.category}
                  </span>
                  <span className="text-slate-200">{entry.message}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="text-[11px] text-slate-500">
              Sin mensajes todavía. Inicia una sesión o pulsa &quot;Probar Voz&quot;.
            </p>
          )}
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
