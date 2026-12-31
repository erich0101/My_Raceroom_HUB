import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  createDefaultSetupParams,
  parseSetupParams,
  SETUP_FIELDS,
  SETUP_SECTION_LABELS,
  type SetupComponentKey,
  type SetupDiffField,
  type SetupParams,
  type SetupRecord,
} from "../../../shared/types/setup";
import type { SessionSummary } from "../../../shared/types/telemetry";
import { SetupDiffTable } from "../components/SetupDiffTable";

interface SetupManagerViewProps {
  sessions: SessionSummary[];
  activeSetupId: number | null;
  onActiveSetupChange: (id: number | null) => void;
  onSessionsChanged: () => void;
}

const SECTION_KEYS: SetupComponentKey[] = [
  "tyres",
  "suspension",
  "dampers",
  "brakes",
  "drivetrain",
  "aerodynamics",
  "electronics",
];

export function SetupManagerView({
  sessions,
  activeSetupId,
  onActiveSetupChange,
  onSessionsChanged,
}: SetupManagerViewProps) {
  const [setups, setSetups] = useState<SetupRecord[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [tag, setTag] = useState("v1_base");
  const [carName, setCarName] = useState("Porsche 911 GT3 R (992)");
  const [carId, setCarId] = useState(4201);
  const [trackName, setTrackName] = useState("Nürburgring Grand Prix");
  const [trackId, setTrackId] = useState(1675);
  const [notes, setNotes] = useState("");
  const [params, setParams] = useState<SetupParams>(createDefaultSetupParams());

  const [diffAId, setDiffAId] = useState<number | null>(null);
  const [diffBId, setDiffBId] = useState<number | null>(null);
  const [diffs, setDiffs] = useState<SetupDiffField[]>([]);

  const [linkSessionId, setLinkSessionId] = useState<number | null>(null);
  const [linkAmbTemp, setLinkAmbTemp] = useState("22.0");
  const [linkTrackTemp, setLinkTrackTemp] = useState("31.0");
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadSetups = useCallback(async () => {
    try {
      const list = await invoke<SetupRecord[]>("list_setups_cmd", {
        carId: null,
        trackId: null,
      });
      setSetups(list);
      if (selectedId === null && list.length > 0) {
        selectRecord(list[0]);
      }
      if (diffAId === null && list.length > 0) setDiffAId(list[0].id);
      if (diffBId === null && list.length > 1) setDiffBId(list[1].id);
    } catch (e) {
      setError(String(e));
    }
  }, [selectedId, diffAId, diffBId]);

  useEffect(() => {
    void loadSetups();
  }, [loadSetups]);

  useEffect(() => {
    if (linkSessionId === null && sessions.length > 0) {
      setLinkSessionId(sessions[0].id);
    }
  }, [sessions, linkSessionId]);

  useEffect(() => {
    if (diffAId !== null && diffBId !== null) {
      void invoke<SetupDiffField[]>("diff_setups_cmd", {
        setupAId: diffAId,
        setupBId: diffBId,
      })
        .then(setDiffs)
        .catch((e) => setError(String(e)));
    } else {
      setDiffs([]);
    }
  }, [diffAId, diffBId, setups]);

  const selectRecord = (rec: SetupRecord) => {
    setSelectedId(rec.id);
    setTag(rec.tag);
    setCarId(rec.carId);
    setCarName(rec.carName);
    setTrackId(rec.trackId);
    setTrackName(rec.trackName);
    setNotes(rec.notes ?? "");
    setParams(parseSetupParams(rec.paramsJson));
    setError(null);
  };

  const handleNewBlank = () => {
    setSelectedId(null);
    setTag(`v1_base`);
    if (sessions.length > 0) {
      setCarId(sessions[0].carId);
      setCarName(sessions[0].carName);
      setTrackId(sessions[0].trackId);
      setTrackName(sessions[0].trackName);
    }
    setNotes("");
    setParams(createDefaultSetupParams());
    setMessage("Editando borrador de nuevo setup. Pulsa 'Guardar Setup'.");
  };

  const handleSave = async () => {
    setError(null);
    try {
      const paramsJson = JSON.stringify(params);
      if (selectedId === null) {
        const created = await invoke<SetupRecord>("create_setup_cmd", {
          payload: {
            carId,
            carName,
            trackId,
            trackName,
            tag,
            parentSetupId: null,
            notes: notes.trim() || null,
            paramsJson,
          },
        });
        setMessage(`Setup '${created.tag}' creado (#${created.id}).`);
        selectRecord(created);
      } else {
        const updated = await invoke<SetupRecord>("update_setup_cmd", {
          id: selectedId,
          tag,
          notes: notes.trim() || null,
          paramsJson,
        });
        setMessage(`Setup '${updated.tag}' actualizado.`);
        selectRecord(updated);
      }
      await loadSetups();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleClone = async (srcId: number) => {
    setError(null);
    try {
      const cloned = await invoke<SetupRecord>("clone_setup_cmd", {
        sourceId: srcId,
        newTag: null,
      });
      setMessage(`Clonado como '${cloned.tag}' (#${cloned.id}).`);
      await loadSetups();
      selectRecord(cloned);
      setDiffAId(srcId);
      setDiffBId(cloned.id);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleDelete = async (id: number) => {
    try {
      await invoke("delete_setup_cmd", { id });
      if (selectedId === id) setSelectedId(null);
      if (activeSetupId === id) onActiveSetupChange(null);
      await loadSetups();
      setMessage("Setup eliminado.");
    } catch (e) {
      setError(String(e));
    }
  };

  const handleSetActive = async (id: number | null) => {
    try {
      const next = await invoke<number | null>("set_active_setup_cmd", {
        setupId: id,
      });
      onActiveSetupChange(next);
      setMessage(
        next ? `Setup #${next} marcado como activo para próximas tandas.` : "Setup activo quitado."
      );
    } catch (e) {
      setError(String(e));
    }
  };

  const handleLinkSession = async () => {
    if (linkSessionId === null || selectedId === null) return;
    try {
      await invoke("assign_session_setup_cmd", {
        sessionId: linkSessionId,
        setupId: selectedId,
        ambientTempC: Number.parseFloat(linkAmbTemp) || null,
        trackTempC: Number.parseFloat(linkTrackTemp) || null,
        notes: null,
      });
      onSessionsChanged();
      setMessage(`Sesión #${linkSessionId} vinculada al setup '${tag}'.`);
    } catch (e) {
      setError(String(e));
    }
  };

  const updateField = (comp: SetupComponentKey, key: string, value: number) => {
    setParams((prev) => ({
      ...prev,
      [comp]: {
        ...prev[comp],
        [key]: Number.isFinite(value) ? value : 0,
      },
    }));
  };

  const setupATag = setups.find((s) => s.id === diffAId)?.tag ?? "A";
  const setupBTag = setups.find((s) => s.id === diffBId)?.tag ?? "B";

  return (
    <div className="space-y-4">
      {error && (
        <div className="rounded border border-rose-500/40 bg-rose-950/50 px-3 py-2 text-xs text-rose-200">
          {error}
        </div>
      )}
      {message && (
        <div className="rounded border border-emerald-500/40 bg-emerald-950/50 px-3 py-2 text-xs text-emerald-200">
          {message}
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-12">
        {/* Left Library */}
        <div className="space-y-3 rounded border border-slate-800 bg-slate-900/70 p-4 lg:col-span-4">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-medium text-slate-200">Biblioteca ({setups.length})</h2>
            <button
              type="button"
              onClick={handleNewBlank}
              className="rounded bg-emerald-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-emerald-500"
            >
              + Nuevo Setup
            </button>
          </div>

          <div className="max-h-96 space-y-2 overflow-y-auto pr-1">
            {setups.map((s) => {
              const isSelected = selectedId === s.id;
              const isActive = activeSetupId === s.id;
              return (
                <div
                  key={s.id}
                  onClick={() => selectRecord(s)}
                  className={`cursor-pointer rounded border p-2.5 text-xs ${
                    isSelected
                      ? "border-sky-500/60 bg-slate-800/90"
                      : "border-slate-800 bg-slate-950/50 hover:bg-slate-800/40"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-semibold text-white">{s.tag}</span>
                    {isActive && (
                      <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] text-emerald-300">
                        ACTIVO
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[11px] text-slate-400">
                    {s.trackName} · {s.carName}
                  </div>
                  <div className="mt-2 flex flex-wrap gap-1">
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleClone(s.id);
                      }}
                      className="rounded border border-slate-700 bg-slate-800 px-2 py-0.5 text-[10px] hover:bg-slate-700"
                    >
                      Clonar 1 clic
                    </button>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleSetActive(isActive ? null : s.id);
                      }}
                      className="rounded border border-emerald-500/40 bg-emerald-950/40 px-2 py-0.5 text-[10px] text-emerald-200 hover:bg-emerald-900/40"
                    >
                      {isActive ? "Quitar Activo" : "Activar Tanda"}
                    </button>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleDelete(s.id);
                      }}
                      className="rounded border border-rose-500/30 bg-rose-950/30 px-2 py-0.5 text-[10px] text-rose-300 hover:bg-rose-900/40"
                    >
                      Borrar
                    </button>
                  </div>
                </div>
              );
            })}
            {setups.length === 0 && (
              <p className="py-6 text-center text-xs text-slate-500">
                Crea tu setup base (`v1_base`) para comenzar el versionado manual por tanda.
              </p>
            )}
          </div>

          {/* Link selected setup to an existing session */}
          {selectedId !== null && sessions.length > 0 && (
            <div className="space-y-2 border-t border-slate-800 pt-3 text-xs">
              <div className="font-medium text-slate-300">Vincular a sesión existente</div>
              <select
                value={linkSessionId ?? ""}
                onChange={(e) => setLinkSessionId(Number(e.target.value))}
                className="w-full rounded border border-slate-700 bg-slate-950 px-2 py-1"
              >
                {sessions.map((sess) => (
                  <option key={sess.id} value={sess.id}>
                    #{sess.id} · {sess.trackName} ({sess.lapCount} v)
                  </option>
                ))}
              </select>
              <div className="grid grid-cols-2 gap-2">
                <input
                  value={linkAmbTemp}
                  onChange={(e) => setLinkAmbTemp(e.target.value)}
                  placeholder="Amb °C"
                  className="rounded border border-slate-700 bg-slate-950 px-2 py-1"
                />
                <input
                  value={linkTrackTemp}
                  onChange={(e) => setLinkTrackTemp(e.target.value)}
                  placeholder="Pista °C"
                  className="rounded border border-slate-700 bg-slate-950 px-2 py-1"
                />
              </div>
              <button
                type="button"
                onClick={() => void handleLinkSession()}
                className="w-full rounded border border-sky-500/40 bg-sky-950/50 py-1 text-sky-200 hover:bg-sky-900/50"
              >
                Vincular &quot;{tag}&quot; a Sesión
              </button>
            </div>
          )}
        </div>

        {/* Right Editor Form */}
        <div className="space-y-3 rounded border border-slate-800 bg-slate-900/70 p-4 lg:col-span-8">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-sm font-medium text-slate-200">
              {selectedId ? `Editar Setup #${selectedId}` : "Nuevo Setup Manual"}
            </h2>
            <button
              type="button"
              onClick={() => void handleSave()}
              className="rounded bg-emerald-600 px-3 py-1 text-xs font-medium text-white hover:bg-emerald-500"
            >
              Guardar Setup
            </button>
          </div>

          <div className="grid gap-2 text-xs md:grid-cols-3">
            <label className="space-y-1">
              <span className="text-slate-400">Tag / Versión</span>
              <input
                value={tag}
                onChange={(e) => setTag(e.target.value)}
                className="w-full rounded border border-slate-700 bg-slate-950 px-2 py-1"
              />
            </label>
            <label className="space-y-1">
              <span className="text-slate-400">Circuito</span>
              <input
                value={trackName}
                onChange={(e) => setTrackName(e.target.value)}
                className="w-full rounded border border-slate-700 bg-slate-950 px-2 py-1"
              />
            </label>
            <label className="space-y-1">
              <span className="text-slate-400">Auto</span>
              <input
                value={carName}
                onChange={(e) => setCarName(e.target.value)}
                className="w-full rounded border border-slate-700 bg-slate-950 px-2 py-1"
              />
            </label>
          </div>

          <label className="block space-y-1 text-xs">
            <span className="text-slate-400">Notas de la tanda</span>
            <input
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder="Ej: Menos ala trasera para recta principal, +1% freno delantero"
              className="w-full rounded border border-slate-700 bg-slate-950 px-2 py-1"
            />
          </label>

          <div className="grid max-h-[380px] gap-3 overflow-y-auto pr-1 md:grid-cols-2">
            {SECTION_KEYS.map((comp) => {
              const fields = SETUP_FIELDS.filter((f) => f.component === comp);
              return (
                <div
                  key={comp}
                  className="rounded border border-slate-800 bg-slate-950/60 p-2.5"
                >
                  <div className="mb-2 text-[11px] font-semibold uppercase tracking-wide text-slate-300">
                    {SETUP_SECTION_LABELS[comp]}
                  </div>
                  <div className="grid grid-cols-2 gap-x-3 gap-y-1.5 text-[11px]">
                    {fields.map((f) => (
                      <label key={f.key} className="flex flex-col gap-0.5">
                        <span className="text-slate-400">
                          {f.label} ({f.unit})
                        </span>
                        <input
                          type="number"
                          step={f.step}
                          value={params[comp][f.key] ?? 0}
                          onChange={(e) =>
                            updateField(comp, f.key, Number.parseFloat(e.target.value))
                          }
                          className="rounded border border-slate-700 bg-slate-900 px-1.5 py-0.5 text-slate-100 tabular-nums"
                        />
                      </label>
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* Integrated Setup Diff Engine */}
      <div className="space-y-3 rounded border border-slate-800 bg-slate-900/70 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-medium text-slate-200">Setup Diff Engine (A vs B)</h3>
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <select
              value={diffAId ?? ""}
              onChange={(e) => setDiffAId(e.target.value ? Number(e.target.value) : null)}
              className="rounded border border-slate-700 bg-slate-950 px-2 py-1"
            >
              <option value="">Setup A...</option>
              {setups.map((s) => (
                <option key={s.id} value={s.id}>
                  #{s.id} {s.tag}
                </option>
              ))}
            </select>
            <span className="text-slate-500">vs</span>
            <select
              value={diffBId ?? ""}
              onChange={(e) => setDiffBId(e.target.value ? Number(e.target.value) : null)}
              className="rounded border border-slate-700 bg-slate-950 px-2 py-1"
            >
              <option value="">Setup B...</option>
              {setups.map((s) => (
                <option key={s.id} value={s.id}>
                  #{s.id} {s.tag}
                </option>
              ))}
            </select>
          </div>
        </div>
        <SetupDiffTable setupATag={setupATag} setupBTag={setupBTag} diffs={diffs} />
      </div>
    </div>
  );
}
