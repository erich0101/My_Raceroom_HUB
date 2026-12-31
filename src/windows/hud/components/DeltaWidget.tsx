import type { DeltaReferenceMode } from "../../../shared/types/hud";

interface DeltaWidgetProps {
  deltaSec: number | null;
  referenceMode: DeltaReferenceMode;
  referenceLabel: string | null;
  editMode: boolean;
  onChangeMode?: (mode: DeltaReferenceMode) => void;
}

const MODE_LABELS: Array<{ id: DeltaReferenceMode; short: string }> = [
  { id: "session_best", short: "Sesión" },
  { id: "historical_best", short: "Récord" },
  { id: "loaded_file", short: "Archivo" },
];

export function DeltaWidget({
  deltaSec,
  referenceMode,
  referenceLabel,
  editMode,
  onChangeMode,
}: DeltaWidgetProps) {
  const hasDelta = deltaSec !== null && Number.isFinite(deltaSec);
  const clamped = hasDelta ? Math.max(-1.0, Math.min(1.0, deltaSec!)) : 0;
  const isFaster = hasDelta && deltaSec! <= 0;
  const color = !hasDelta ? "#94A3B8" : isFaster ? "#22C55E" : "#EF4444";

  const formatted = !hasDelta
    ? "--.--"
    : `${deltaSec! >= 0 ? "+" : ""}${deltaSec!.toFixed(2)}`;

  // Centered bar: +/- 1.0 s fills 0..50% left or right
  const barWidthPct = Math.abs(clamped) * 50;
  const barLeftPct = clamped < 0 ? 50 - barWidthPct : 50;

  return (
    <div className="cmrt-panel flex w-[238px] flex-col overflow-hidden text-white select-none">
      {/* Header strip */}
      <div className="flex items-center justify-between border-b border-white/10 px-3 py-1">
        <span className="ti-header">Delta</span>
        <span className="max-w-[146px] truncate text-[8.5px] font-semibold text-slate-300">
          {referenceLabel ??
            (referenceMode === "session_best"
              ? "Esperando vuelta..."
              : referenceMode === "historical_best"
                ? "Sin récord SQLite"
                : "Sin archivo")}
        </span>
      </div>

      {/* Main Delta Readout + Track Impulse slanted pill */}
      <div className="flex flex-col items-center px-3 pt-1.5 pb-2">
        <div
          className="text-[30px] font-extrabold italic leading-none tracking-tight tabular-nums"
          style={{
            color,
            textShadow: hasDelta ? `0 0 14px ${color}44` : "none",
          }}
        >
          {formatted}
        </div>

        {/* Centered horizontal progress bar (+/- 1.0 s) */}
        <div className="relative mt-2 h-[7px] w-full overflow-hidden rounded-[2px] bg-white/10">
          <div
            className="absolute bottom-0 top-0 transition-all duration-[32ms] ease-linear"
            style={{
              left: `${barLeftPct}%`,
              width: `${barWidthPct}%`,
              background: isFaster
                ? "linear-gradient(90deg, #22c55e, rgba(21,128,61,0.55))"
                : "linear-gradient(90deg, rgba(153,27,27,0.55), #ef4444)",
            }}
          />
          <div className="absolute bottom-0 left-1/2 top-0 w-[2px] -translate-x-1/2 -skew-x-[18deg] bg-white/90" />
        </div>

        <div className="mt-1 flex w-full justify-between text-[8px] font-bold text-slate-500 tabular-nums">
          <span>-1.0s</span>
          <span>0.0</span>
          <span>+1.0s</span>
        </div>
      </div>

      {editMode && onChangeMode && (
        <div className="grid w-full grid-cols-3 gap-1 border-t border-white/10 bg-black/45 p-1.5">
          {MODE_LABELS.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => onChangeMode(item.id)}
              className={`rounded-[3px] border px-1 py-0.5 text-[8.5px] font-bold uppercase tracking-wide ${
                referenceMode === item.id
                  ? "border-emerald-400/60 bg-emerald-500/20 text-emerald-200"
                  : "border-white/10 bg-white/5 text-slate-300 hover:bg-white/10"
              }`}
            >
              {item.short}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
