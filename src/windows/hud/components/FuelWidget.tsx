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
): { label: string; className: string } {
  switch (source) {
    case "LIVE_MEASURED":
      return {
        label: "VIVO",
        className: "border-emerald-500/40 bg-emerald-500/20 text-emerald-300",
      };
    case "HISTORICAL_DB":
      return {
        label: "HIST",
        className: "border-sky-500/40 bg-sky-500/20 text-sky-300",
      };
    case "SIM_ESTIMATE":
      return {
        label: "EST",
        className: "border-amber-500/40 bg-amber-500/20 text-amber-300",
      };
    default:
      return {
        label: `CALC ${Math.min(consecutiveCleanLaps, 2)}/2`,
        className: "border-slate-500/40 bg-slate-500/20 text-slate-300",
      };
  }
}

export function FuelWidget({ strategy }: FuelWidgetProps) {
  const pct =
    strategy.fuelCapacityL > 0
      ? Math.max(0, Math.min(100, (strategy.fuelLeftL / strategy.fuelCapacityL) * 100))
      : 0;

  const isCritical = strategy.lapsRemaining !== null && strategy.lapsRemaining <= 1;
  const isLow = strategy.lapsRemaining !== null && strategy.lapsRemaining <= 2 && !isCritical;
  const accentColor = isCritical ? "#EF4444" : isLow ? "#EAB308" : "#22C55E";
  const badge = sourceBadge(strategy.estimateSource, strategy.consecutiveCleanLaps);
  const showPendingHint =
    strategy.estimateSource !== "LIVE_MEASURED" &&
    strategy.estimateSource !== "NONE" &&
    strategy.consecutiveCleanLaps === 1;

  return (
    <div className="cmrt-panel w-[214px] px-3 py-2 text-white select-none">
      <div className="flex items-center justify-between text-[9px] uppercase tracking-wider text-slate-400">
        <span>Combustible</span>
        <div className="flex items-center gap-1.5">
          <span
            className={`rounded border px-1 py-0 text-[8px] font-semibold leading-[12px] ${badge.className}`}
          >
            {badge.label}
          </span>
          <span className="tabular-nums">
            {strategy.fuelCapacityL > 0 ? `${Math.round(pct)}%` : ""}
          </span>
        </div>
      </div>

      <div className="mt-1 flex items-end justify-between gap-2">
        <div className="text-2xl font-bold leading-none tabular-nums" style={{ color: accentColor }}>
          {strategy.fuelLeftL.toFixed(1)}
          <span className="ml-0.5 text-xs font-medium text-slate-400">L</span>
        </div>
        <div className="text-right leading-tight">
          <div className="text-[12px] font-bold tabular-nums text-slate-100">
            {strategy.lapsRemainingExact !== null
              ? `${strategy.lapsRemainingExact.toFixed(1)} v`
              : "-- v"}
            {strategy.lapsRemaining !== null && (
              <span className="ml-1 text-[9px] font-normal text-slate-400">
                ({strategy.lapsRemaining})
              </span>
            )}
          </div>
          <div className="text-[10px] font-semibold tabular-nums text-cyan-300">
            ⏱ {formatDurationSec(strategy.timeRemainingSec)}
          </div>
        </div>
      </div>

      <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-[1px] bg-white/10">
        <div
          className="h-full transition-all duration-100"
          style={{ width: `${pct}%`, backgroundColor: accentColor }}
        />
      </div>

      <div className="mt-2 grid grid-cols-3 gap-1.5 border-t border-white/10 pt-1.5 text-[10px]">
        <div>
          <div className="text-[8px] uppercase text-slate-400">Consumo/v</div>
          <div className="font-medium tabular-nums text-slate-100">
            {strategy.avgFuelPerLapL !== null
              ? `${strategy.avgFuelPerLapL.toFixed(2)} L`
              : `Calc ${Math.min(strategy.consecutiveCleanLaps, 2)}/2`}
            {showPendingHint && (
              <span className="ml-0.5 text-[8px] text-slate-400">(1/2)</span>
            )}
          </div>
        </div>
        <div className="text-center">
          <div className="text-[8px] uppercase text-slate-400">Ritmo ref.</div>
          <div className="font-medium tabular-nums text-slate-200">
            {formatShortLap(strategy.refLapTimeSec)}
          </div>
        </div>
        <div className="text-right">
          <div className="text-[8px] uppercase text-slate-400">Recarga</div>
          <div
            className={`font-semibold tabular-nums ${
              strategy.suggestedRefuelL !== null && strategy.suggestedRefuelL > 0.1
                ? "text-amber-300"
                : "text-slate-200"
            }`}
          >
            {strategy.suggestedRefuelL !== null
              ? strategy.suggestedRefuelL > 0.05
                ? `+${strategy.suggestedRefuelL.toFixed(1)} L`
                : "OK"
              : "N/A"}
          </div>
        </div>
      </div>
    </div>
  );
}
