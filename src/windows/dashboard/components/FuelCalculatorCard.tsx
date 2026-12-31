import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  ComboFuelStatsSummary,
  LiveTelemetrySnapshot,
} from "../../../shared/types/telemetry";

interface FuelCalculatorCardProps {
  liveSnapshot: LiveTelemetrySnapshot | null;
  completedLapsPersisted: number;
}

type PlanMode = "time" | "laps";

const QUICK_MINUTES = [15, 20, 30, 45, 60];

function formatDuration(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "--m --s";
  const totalSec = Math.round(sec);
  if (totalSec >= 3600) {
    const hrs = Math.floor(totalSec / 3600);
    const mins = Math.floor((totalSec % 3600) / 60);
    const rem = totalSec % 60;
    return `${hrs}h ${String(mins).padStart(2, "0")}m ${String(rem).padStart(2, "0")}s`;
  }
  const mins = Math.floor(totalSec / 60);
  const rem = totalSec % 60;
  return `${mins}m ${String(rem).padStart(2, "0")}s`;
}

function formatLapTimeShort(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "--:--.-";
  const mins = Math.floor(sec / 60);
  const rem = sec - mins * 60;
  return `${mins}:${rem.toFixed(1).padStart(4, "0")}`;
}

function comboKey(c: ComboFuelStatsSummary): string {
  return `${c.trackId}:${c.layoutId}:${c.carId}`;
}

export function FuelCalculatorCard({
  liveSnapshot,
  completedLapsPersisted,
}: FuelCalculatorCardProps) {
  const [combos, setCombos] = useState<ComboFuelStatsSummary[]>([]);
  const [selectedComboKey, setSelectedComboKey] = useState<string>("");
  const [hydratedOnce, setHydratedOnce] = useState(false);

  const [fuelPerLapL, setFuelPerLapL] = useState<number>(2.85);
  const [lapTimeSec, setLapTimeSec] = useState<number>(92.0);
  const [loadedFuelL, setLoadedFuelL] = useState<number>(48.0);

  const [planMode, setPlanMode] = useState<PlanMode>("time");
  const [raceMinutes, setRaceMinutes] = useState<number>(30);
  const [raceLaps, setRaceLaps] = useState<number>(20);
  const [extraLapAfterTimer, setExtraLapAfterTimer] = useState<boolean>(true);
  const [safetyMarginLaps, setSafetyMarginLaps] = useState<number>(1.0);

  useEffect(() => {
    let active = true;
    void invoke<ComboFuelStatsSummary[]>("list_combo_fuel_stats_cmd")
      .then((list) => {
        if (!active) return;
        setCombos(list);
        if (!hydratedOnce && list.length > 0) {
          const first = list[0];
          setSelectedComboKey(comboKey(first));
          if (first.avgFuelPerLapL && first.avgFuelPerLapL > 0.05) {
            setFuelPerLapL(Number(first.avgFuelPerLapL.toFixed(2)));
          }
          if (first.avgLapTimeSec && first.avgLapTimeSec > 1) {
            setLapTimeSec(Number(first.avgLapTimeSec.toFixed(1)));
          }
          setHydratedOnce(true);
        }
      })
      .catch(() => {
        // Ignore transient startup error
      });
    return () => {
      active = false;
    };
  }, [completedLapsPersisted, hydratedOnce]);

  // If no historical DB combo exists yet, auto-seed once from live snapshot.
  useEffect(() => {
    if (hydratedOnce || !liveSnapshot) return;
    const fs = liveSnapshot.fuelStrategy;
    if (fs.avgFuelPerLapL && fs.avgFuelPerLapL > 0.05) {
      setFuelPerLapL(Number(fs.avgFuelPerLapL.toFixed(2)));
    }
    if (fs.refLapTimeSec && fs.refLapTimeSec > 1) {
      setLapTimeSec(Number(fs.refLapTimeSec.toFixed(1)));
    }
    if (fs.fuelLeftL > 0) {
      setLoadedFuelL(Number(fs.fuelLeftL.toFixed(1)));
    }
    setHydratedOnce(true);
  }, [hydratedOnce, liveSnapshot]);

  const handleSelectCombo = (key: string) => {
    setSelectedComboKey(key);
    const match = combos.find((c) => comboKey(c) === key);
    if (!match) return;
    if (match.avgFuelPerLapL && match.avgFuelPerLapL > 0.05) {
      setFuelPerLapL(Number(match.avgFuelPerLapL.toFixed(2)));
    }
    if (match.avgLapTimeSec && match.avgLapTimeSec > 1) {
      setLapTimeSec(Number(match.avgLapTimeSec.toFixed(1)));
    }
  };

  const handleSyncFromLive = () => {
    if (!liveSnapshot) return;
    const fs = liveSnapshot.fuelStrategy;
    if (fs.avgFuelPerLapL && fs.avgFuelPerLapL > 0.05) {
      setFuelPerLapL(Number(fs.avgFuelPerLapL.toFixed(2)));
    }
    if (fs.refLapTimeSec && fs.refLapTimeSec > 1) {
      setLapTimeSec(Number(fs.refLapTimeSec.toFixed(1)));
    }
    setLoadedFuelL(Number(fs.fuelLeftL.toFixed(1)));
  };

  const tankCapacityL =
    liveSnapshot && liveSnapshot.fuelCapacityL > 0 ? liveSnapshot.fuelCapacityL : 120;

  const autonomy = useMemo(() => {
    if (fuelPerLapL <= 0.05 || lapTimeSec <= 1) {
      return { exactLaps: 0, wholeLaps: 0, durationSec: 0 };
    }
    const exactLaps = Math.max(0, loadedFuelL) / fuelPerLapL;
    return {
      exactLaps,
      wholeLaps: Math.floor(exactLaps),
      durationSec: exactLaps * lapTimeSec,
    };
  }, [fuelPerLapL, lapTimeSec, loadedFuelL]);

  const plan = useMemo(() => {
    if (fuelPerLapL <= 0.05 || lapTimeSec <= 1) {
      return {
        baseLaps: 0,
        totalLaps: 0,
        recommendedL: 0,
        coveredTimeSec: 0,
        deltaFromLoadedL: 0,
        exceedsTank: false,
      };
    }
    const baseLaps =
      planMode === "time"
        ? Math.ceil((Math.max(1, raceMinutes) * 60) / lapTimeSec) +
          (extraLapAfterTimer ? 1 : 0)
        : Math.max(1, Math.round(raceLaps));
    const totalLaps = baseLaps + Math.max(0, safetyMarginLaps);
    const recommendedL = Math.ceil(totalLaps * fuelPerLapL * 10) / 10;
    const coveredTimeSec = totalLaps * lapTimeSec;
    return {
      baseLaps,
      totalLaps,
      recommendedL,
      coveredTimeSec,
      deltaFromLoadedL: recommendedL - loadedFuelL,
      exceedsTank: recommendedL > tankCapacityL,
    };
  }, [
    fuelPerLapL,
    lapTimeSec,
    planMode,
    raceMinutes,
    raceLaps,
    extraLapAfterTimer,
    safetyMarginLaps,
    loadedFuelL,
    tankCapacityL,
  ]);

  return (
    <section className="rounded border border-slate-800 bg-slate-900/70 p-4">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-medium text-slate-200">
            Calculadora Pre-Carrera de Combustible
          </h2>
          <p className="text-[11px] text-slate-400">
            Autonomía en vueltas y minutos antes de salir a pista (auto-rellenado desde SQLite o sesión activa).
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs">
          {combos.length > 0 && (
            <select
              value={selectedComboKey}
              onChange={(e) => handleSelectCombo(e.target.value)}
              className="rounded border border-slate-700 bg-slate-950 px-2 py-1 text-xs text-slate-200"
            >
              <option value="">Histórico SQLite ({combos.length})</option>
              {combos.map((c) => {
                const k = comboKey(c);
                return (
                  <option key={k} value={k}>
                    {c.carName} · {c.trackName} ({c.cleanLapCount}v)
                  </option>
                );
              })}
            </select>
          )}
          <button
            type="button"
            disabled={!liveSnapshot}
            onClick={handleSyncFromLive}
            className="rounded border border-sky-500/40 bg-sky-950/50 px-2.5 py-1 text-sky-200 hover:bg-sky-900/60 disabled:opacity-40"
          >
            Sincronizar sesión en vivo
          </button>
        </div>
      </div>

      {/* Shared Editable Inputs */}
      <div className="mb-4 grid grid-cols-1 gap-3 text-xs md:grid-cols-3">
        <label className="block rounded border border-slate-800 bg-slate-950/60 p-2.5">
          <div className="mb-1 text-[10px] uppercase tracking-wider text-slate-400">
            Consumo (L / vuelta)
          </div>
          <input
            type="number"
            min={0.1}
            max={25}
            step={0.01}
            value={fuelPerLapL}
            onChange={(e) => setFuelPerLapL(Math.max(0.05, Number(e.target.value) || 0))}
            className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1 text-sm font-semibold tabular-nums text-white"
          />
        </label>

        <label className="block rounded border border-slate-800 bg-slate-950/60 p-2.5">
          <div className="mb-1 flex items-center justify-between text-[10px] uppercase tracking-wider text-slate-400">
            <span>Tiempo de vuelta (seg)</span>
            <span className="text-cyan-300 tabular-nums">{formatLapTimeShort(lapTimeSec)}</span>
          </div>
          <input
            type="number"
            min={10}
            max={900}
            step={0.1}
            value={lapTimeSec}
            onChange={(e) => setLapTimeSec(Math.max(1, Number(e.target.value) || 0))}
            className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1 text-sm font-semibold tabular-nums text-white"
          />
        </label>

        <div className="rounded border border-slate-800 bg-slate-950/60 p-2.5">
          <div className="mb-1 flex items-center justify-between text-[10px] uppercase tracking-wider text-slate-400">
            <span>Gasolina cargada (L)</span>
            {liveSnapshot && (
              <button
                type="button"
                onClick={() => setLoadedFuelL(Number(liveSnapshot.fuelLeftL.toFixed(1)))}
                className="text-[10px] font-medium normal-case text-emerald-300 hover:underline"
              >
                Tomar tanque ({liveSnapshot.fuelLeftL.toFixed(1)} L)
              </button>
            )}
          </div>
          <input
            type="number"
            min={0}
            max={300}
            step={0.5}
            value={loadedFuelL}
            onChange={(e) => setLoadedFuelL(Math.max(0, Number(e.target.value) || 0))}
            className="w-full rounded border border-slate-700 bg-slate-900 px-2 py-1 text-sm font-semibold tabular-nums text-white"
          />
        </div>
      </div>

      {/* Two Output Panels */}
      <div className="grid gap-4 lg:grid-cols-2">
        {/* Panel A: Autonomy of loaded fuel */}
        <div className="rounded border border-slate-800 bg-slate-950/70 p-3.5">
          <div className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
            Autonomía de la Gasolina Cargada ({loadedFuelL.toFixed(1)} L)
          </div>
          <div className="mt-3 grid grid-cols-2 gap-3">
            <div className="rounded border border-slate-800/80 bg-slate-900/70 p-3">
              <div className="text-[10px] uppercase text-slate-400">Vueltas estimadas</div>
              <div className="mt-1 text-2xl font-bold tabular-nums text-emerald-300">
                {autonomy.exactLaps.toFixed(1)} <span className="text-sm font-medium">v</span>
              </div>
              <div className="mt-0.5 text-[11px] text-slate-400 tabular-nums">
                {autonomy.wholeLaps} vueltas completas
              </div>
            </div>
            <div className="rounded border border-slate-800/80 bg-slate-900/70 p-3">
              <div className="text-[10px] uppercase text-slate-400">Duración en carrera</div>
              <div className="mt-1 text-2xl font-bold tabular-nums text-cyan-300">
                {formatDuration(autonomy.durationSec)}
              </div>
              <div className="mt-0.5 text-[11px] text-slate-400 tabular-nums">
                A ritmo de {formatLapTimeShort(lapTimeSec)}
              </div>
            </div>
          </div>
        </div>

        {/* Panel B: Pre-Race Planner */}
        <div className="rounded border border-slate-800 bg-slate-950/70 p-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              Planificador Pre-Carrera (¿Cuánto cargar?)
            </span>
            <div className="flex rounded border border-slate-700 bg-slate-900 p-0.5 text-[11px]">
              <button
                type="button"
                onClick={() => setPlanMode("time")}
                className={`rounded px-2 py-0.5 ${
                  planMode === "time"
                    ? "bg-emerald-600 font-medium text-white"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                Por Tiempo
              </button>
              <button
                type="button"
                onClick={() => setPlanMode("laps")}
                className={`rounded px-2 py-0.5 ${
                  planMode === "laps"
                    ? "bg-emerald-600 font-medium text-white"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                Por Vueltas
              </button>
            </div>
          </div>

          <div className="mt-2.5 flex flex-wrap items-center gap-2 text-xs">
            {planMode === "time" ? (
              <>
                <div className="flex items-center gap-1">
                  {QUICK_MINUTES.map((m) => (
                    <button
                      key={m}
                      type="button"
                      onClick={() => setRaceMinutes(m)}
                      className={`rounded border px-2 py-0.5 tabular-nums ${
                        raceMinutes === m
                          ? "border-emerald-500/60 bg-emerald-500/20 text-emerald-200"
                          : "border-slate-700 bg-slate-900 text-slate-300 hover:bg-slate-800"
                      }`}
                    >
                      {m}m
                    </button>
                  ))}
                </div>
                <input
                  type="number"
                  min={1}
                  max={1440}
                  value={raceMinutes}
                  onChange={(e) => setRaceMinutes(Math.max(1, Number(e.target.value) || 1))}
                  className="w-16 rounded border border-slate-700 bg-slate-900 px-2 py-0.5 text-center tabular-nums text-white"
                />
                <span className="text-slate-400">min</span>
              </>
            ) : (
              <>
                <input
                  type="number"
                  min={1}
                  max={500}
                  value={raceLaps}
                  onChange={(e) => setRaceLaps(Math.max(1, Number(e.target.value) || 1))}
                  className="w-20 rounded border border-slate-700 bg-slate-900 px-2 py-0.5 text-center tabular-nums text-white"
                />
                <span className="text-slate-400">vueltas de carrera</span>
              </>
            )}
          </div>

          <div className="mt-2 flex flex-wrap items-center gap-4 text-[11px] text-slate-300">
            {planMode === "time" && (
              <label className="flex cursor-pointer items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={extraLapAfterTimer}
                  onChange={(e) => setExtraLapAfterTimer(e.target.checked)}
                />
                <span>+1 vuelta extra (Tiempo + 1v)</span>
              </label>
            )}
            <label className="flex items-center gap-1.5">
              <span>Margen seguridad:</span>
              <input
                type="number"
                min={0}
                max={10}
                step={0.5}
                value={safetyMarginLaps}
                onChange={(e) =>
                  setSafetyMarginLaps(Math.max(0, Number(e.target.value) || 0))
                }
                className="w-14 rounded border border-slate-700 bg-slate-900 px-1.5 py-0.5 text-center tabular-nums text-white"
              />
              <span className="text-slate-400">v</span>
            </label>
          </div>

          <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded border border-slate-800 bg-slate-900/80 px-3 py-2">
            <div>
              <div className="text-[10px] uppercase text-slate-400">Carga recomendada</div>
              <div className="text-xl font-bold tabular-nums text-amber-300">
                {plan.recommendedL.toFixed(1)} L
              </div>
            </div>
            <div className="text-right text-[11px] tabular-nums text-slate-300">
              <div>
                Cubre <strong>{plan.totalLaps.toFixed(1)} v</strong> ({formatDuration(plan.coveredTimeSec)})
              </div>
              <div
                className={
                  plan.deltaFromLoadedL > 0.05 ? "text-amber-300" : "text-emerald-300"
                }
              >
                {plan.deltaFromLoadedL > 0.05
                  ? `Faltan +${plan.deltaFromLoadedL.toFixed(1)} L vs cargado`
                  : `Sobra ${Math.abs(plan.deltaFromLoadedL).toFixed(1)} L vs cargado`}
              </div>
            </div>
          </div>

          {plan.exceedsTank && (
            <div className="mt-2 rounded border border-rose-500/40 bg-rose-950/50 px-2.5 py-1 text-[11px] text-rose-200">
              Supera la capacidad del tanque ({tankCapacityL.toFixed(0)} L): necesitarás parada en boxes.
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
