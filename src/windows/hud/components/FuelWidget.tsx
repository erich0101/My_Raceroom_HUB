import type { FuelEstimateSource, FuelStrategySnapshot } from "../../../shared/types/telemetry";

interface FuelWidgetProps {
  strategy: FuelStrategySnapshot;
}

function formatDurationSec(sec: number | null): string {
  if (sec === null || !Number.isFinite(sec) || sec <= 0) return "--m --s";
  const totalSec = Math.round(sec);
  if (totalSec >= 3600) {
    const hrs = Math.floor(totalSec / 3600);
    const mins = Math.floor((totalSec % 3600) / 60);
    return `${hrs}h ${String(mins).padStart(2, "0")}m`;
  }
  const mins = Math.floor(totalSec / 60);
  const remSec = totalSec % 60;
  return `${mins}m ${String(remSec).padStart(2, "0")}s`;
}

function formatShortLap(sec: number | null): string {
  if (sec === null || !Number.isFinite(sec) || sec <= 0) return "--:--.-";
  const mins = Math.floor(sec / 60);
  const rem = sec - mins * 60;
  return `${mins}:${rem.toFixed(1).padStart(4, "0")}`;
}

function sourceBadge(
  source: FuelEstimateSource,
  consecutiveCleanLaps: number
): { label: string; bg: string; color: string } {
  switch (source) {
    case "LIVE_MEASURED":
      return { label: "VIVO", bg: "#22C55E", color: "#020617" };
    case "HISTORICAL_DB":
      return { label: "HIST", bg: "#38BDF8", color: "#020617" };
    case "SIM_ESTIMATE":
      return { label: "EST", bg: "#EAB308", color: "#020617" };
    default:
      return {
        label: `${Math.min(consecutiveCleanLaps, 2)}/2`,
        bg: "#334155",
        color: "#E2E8F0",
      };
  }
}

export function FuelWidget({ strategy }: FuelWidgetProps) {
  const pct =
    strategy.fuelCapacityL > 0
      ? Math.max(0, Math.min(100, (strategy.fuelLeftL / strategy.fuelCapacityL) * 100))
      : 0;

  const isShort = strategy.loadAlert === "SHORT";
  const isOverloaded = strategy.loadAlert === "OVERLOADED";
  const isCritical =
    (strategy.lapsRemaining !== null && strategy.lapsRemaining <= 1) || isShort;
  const isLow =
    (strategy.lapsRemaining !== null && strategy.lapsRemaining <= 2 && !isCritical) ||
    isOverloaded;
  const accentColor = isCritical ? "#EF4444" : isLow ? "#EAB308" : "#22C55E";
  const badge = sourceBadge(strategy.estimateSource, strategy.consecutiveCleanLaps);
  const showPendingHint =
    strategy.estimateSource !== "LIVE_MEASURED" &&
    strategy.estimateSource !== "NONE" &&
    strategy.consecutiveCleanLaps === 1;

  return (
    <div
      className="cmrt-panel w-[238px] overflow-hidden text-white select-none"
      style={{
        borderColor: isShort
          ? "rgba(239,68,68,0.7)"
          : isOverloaded
            ? "rgba(234,179,8,0.65)"
            : "rgba(255,255,255,0.10)",
      }}
    >
      {/* Header strip */}
      <div className="flex items-center justify-between border-b border-white/10 px-3 py-1">
        <span className="ti-header">Fuel · Strategy</span>
        <div className="flex items-center gap-1.5">
          <span
            className="inline-flex -skew-x-[14deg] rounded-[2px] px-1.5 py-0.5 text-[7.5px] font-extrabold leading-none"
            style={{ backgroundColor: badge.bg, color: badge.color }}
          >
            <span className="skew-x-[14deg]">{badge.label}</span>
          </span>
          <span className="text-[9px] font-bold text-slate-300 tabular-nums">
            {strategy.fuelCapacityL > 0 ? `${Math.round(pct)}%` : ""}
          </span>
        </div>
      </div>

      {/* Main Autonomy Row */}
      <div className="px-3 pt-2 pb-1.5">
        <div className="flex items-end justify-between gap-2">
          <div className="leading-none">
            <span
              className="text-[28px] font-extrabold italic tracking-tight tabular-nums"
              style={{ color: accentColor }}
            >
              {strategy.fuelLeftL.toFixed(1)}
            </span>
            <span className="ml-0.5 text-[10px] font-bold text-slate-400">L</span>
          </div>
          <div className="text-right leading-tight">
            <div className="text-[13px] font-extrabold tabular-nums text-white">
              {strategy.lapsRemainingExact !== null
                ? `${strategy.lapsRemainingExact.toFixed(1)} v`
                : "-- v"}
              {strategy.lapsRemaining !== null && (
                <span className="ml-1 text-[9px] font-semibold text-slate-400">
                  ({strategy.lapsRemaining})
                </span>
              )}
            </div>
            <div className="text-[10px] font-bold tabular-nums text-[#38bdf8]">
              {formatDurationSec(strategy.timeRemainingSec)}
            </div>
          </div>
        </div>

        {/* Gradient fuel tank bar */}
        <div className="mt-2 h-[6px] w-full overflow-hidden rounded-[2px] bg-white/10">
          <div
            className="h-full transition-all duration-100"
            style={{
              width: `${pct}%`,
              background: isCritical
                ? "linear-gradient(90deg, #dc2626, #f87171)"
                : isLow
                  ? "linear-gradient(90deg, #ca8a04, #facc15)"
                  : "linear-gradient(90deg, rgba(21,128,61,0.7), #22c55e)",
            }}
          />
        </div>
      </div>

      {/* Pre-race / Race Fuel Load Alert Banner */}
      {strategy.raceTargetLabel && strategy.loadAlert !== "UNKNOWN" && (
        <div
          className={`flex items-center justify-between border-t border-white/10 px-3 py-1 text-[8.5px] font-extrabold tabular-nums ${
            isShort
              ? "bg-rose-500/20 text-rose-200"
              : isOverloaded
                ? "bg-amber-500/20 text-amber-200"
                : "bg-emerald-500/15 text-emerald-200"
          }`}
        >
          <span className="truncate uppercase tracking-wider">
            {isShort
              ? `FALTA · ${strategy.raceTargetLabel}`
              : isOverloaded
                ? `CARGADO · ${strategy.raceTargetLabel}`
                : `OK · ${strategy.raceTargetLabel}`}
          </span>
          <span className="shrink-0 ml-1">
            {isShort && strategy.fuelDeltaVsTargetL !== null
              ? `+${Math.abs(strategy.fuelDeltaVsTargetL).toFixed(1)}L`
              : isOverloaded && strategy.fuelDeltaVsTargetL !== null
                ? `-${strategy.fuelDeltaVsTargetL.toFixed(1)}L (${strategy.fuelExtraWeightKg.toFixed(1)}kg)`
                : strategy.fuelDeltaVsTargetL !== null
                  ? `+${Math.max(0, strategy.fuelDeltaVsTargetL).toFixed(1)}L`
                  : "OK"}
          </span>
        </div>
      )}

      {/* Dark Footer Metrics Strip */}
      <div className="grid grid-cols-3 gap-1 border-t border-white/10 bg-black/45 px-3 py-1.5 text-[10px]">
        <div>
          <div className="text-[7px] font-bold italic uppercase tracking-wider text-slate-500">
            Consumo
          </div>
          <div className="font-bold tabular-nums text-slate-100">
            {strategy.avgFuelPerLapL !== null
              ? `${strategy.avgFuelPerLapL.toFixed(2)}L`
              : `${Math.min(strategy.consecutiveCleanLaps, 2)}/2`}
            {showPendingHint && (
              <span className="ml-0.5 text-[7.5px] text-slate-400">(1/2)</span>
            )}
          </div>
        </div>
        <div className="text-center">
          <div className="text-[7px] font-bold italic uppercase tracking-wider text-slate-500">
            Ritmo
          </div>
          <div className="font-bold tabular-nums text-slate-200">
            {formatShortLap(strategy.refLapTimeSec)}
          </div>
        </div>
        <div className="text-right">
          <div className="text-[7px] font-bold italic uppercase tracking-wider text-slate-500">
            Recarga
          </div>
          <div
            className={`font-extrabold tabular-nums ${
              strategy.suggestedRefuelL !== null && strategy.suggestedRefuelL > 0.1
                ? "text-amber-300"
                : "text-emerald-300"
            }`}
          >
            {strategy.suggestedRefuelL !== null
              ? strategy.suggestedRefuelL > 0.05
                ? `+${strategy.suggestedRefuelL.toFixed(1)}L`
                : "OK"
              : "N/A"}
          </div>
        </div>
      </div>
    </div>
  );
}
