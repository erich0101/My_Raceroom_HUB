import type { RelativeDriverEntry } from "../../../shared/types/telemetry";

interface RelativeWidgetProps {
  entries: RelativeDriverEntry[];
}

const CLASS_COLORS = [
  "#38BDF8", // sky
  "#F97316", // orange
  "#A855F7", // purple
  "#22C55E", // green
  "#EAB308", // amber
  "#EC4899", // pink
];

function classColor(classId: number): string {
  const idx = Math.abs(classId) % CLASS_COLORS.length;
  return CLASS_COLORS[idx];
}

export function RelativeWidget({ entries }: RelativeWidgetProps) {
  return (
    <div className="cmrt-panel w-[248px] px-2.5 py-2 text-white select-none">
      <div className="mb-1 flex items-center justify-between text-[9px] uppercase tracking-wider text-slate-400">
        <span>Relativo</span>
        <span>Gap (s)</span>
      </div>

      <div className="space-y-0.5">
        {entries.length === 0 ? (
          <div className="py-2 text-center text-[10px] text-slate-500">
            Sin autos en pista
          </div>
        ) : (
          entries.map((row, idx) => {
            const cColor = classColor(row.classId);
            const deltaText = row.isSelf
              ? "0.0"
              : `${row.timeDeltaSec >= 0 ? "+" : ""}${row.timeDeltaSec.toFixed(1)}`;
            const deltaColor = row.isSelf
              ? "text-white font-semibold"
              : row.lapsDiff > 0
                ? "text-sky-300"
                : row.lapsDiff < 0
                  ? "text-amber-300"
                  : row.timeDeltaSec > 0
                    ? "text-slate-200"
                    : "text-slate-300";

            return (
              <div
                key={`${row.place}-${row.carNumber}-${idx}`}
                className={`flex items-center gap-1.5 rounded-[2px] px-1.5 py-0.5 text-[11px] ${
                  row.isSelf ? "bg-white/15 font-semibold" : "bg-black/20"
                }`}
              >
                <span className="w-6 text-right text-[10px] text-slate-300 tabular-nums">
                  P{row.place}
                </span>
                <span
                  className="w-7 rounded-[2px] px-1 text-center text-[9px] font-bold leading-4 text-slate-950 tabular-nums"
                  style={{ backgroundColor: cColor }}
                >
                  {row.carNumber}
                </span>
                <span className="min-w-0 flex-1 truncate text-[11px] text-slate-100">
                  {row.driverName.slice(0, 12)}
                </span>
                {row.inPitlane && (
                  <span className="rounded bg-amber-500/25 px-1 text-[8px] font-bold text-amber-300">
                    PIT
                  </span>
                )}
                <span className={`w-10 text-right text-[11px] tabular-nums ${deltaColor}`}>
                  {deltaText}
                </span>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
