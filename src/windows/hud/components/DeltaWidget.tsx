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
    <div className="cmrt-panel flex w-[220px] flex-col items-center px-3 py-2 text-white select-none">
      <div className="flex w-full items-center justify-between text-[10px] uppercase tracking-wider text-slate-400">
        <span>Delta</span>
        <span className="max-w-[140px] truncate text-[9px] normal-case text-slate-300">
          {referenceLabel ??
            (referenceMode === "session_best"
              ? "Esperando vuelta..."
              : referenceMode === "historical_best"
                ? "Sin récord SQLite"
                : "Sin archivo")}
        </span>
      </div>

      <div
        className="mt-0.5 text-3xl font-bold leading-tight tabular-nums"
        style={{ color }}
      >
        {formatted}
      </div>

      {/* Centered horizontal progress bar (+/- 1.0 s) */}
      <div className="relative mt-1.5 h-2.5 w-full overflow-hidden rounded-[2px] bg-white/10">
        <div
          className="absolute bottom-0 top-0 transition-all duration-[32ms] ease-linear"
          style={{
            left: `${barLeftPct}%`,
            width: `${barWidthPct}%`,
            backgroundColor: color,
          }}
        />
        <div className="absolute bottom-0 left-1/2 top-0 w-px -translate-x-1/2 bg-white/70" />
      </div>

      <div className="mt-1 flex w-full justify-between text-[9px] text-slate-500 tabular-nums">
        <span>-1.0s</span>
        <span>0</span>
        <span>+1.0s</span>
      </div>

      {editMode && onChangeMode && (
        <div className="mt-2 grid w-full grid-cols-3 gap-1">
          {MODE_LABELS.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => onChangeMode(item.id)}
              className={`rounded-[2px] border px-1 py-0.5 text-[9px] font-medium ${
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
