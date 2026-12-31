import type { RelativeDriverEntry } from "../../../shared/types/telemetry";

interface RelativeWidgetProps {
  entries: RelativeDriverEntry[];
  completedLaps?: number;
  selfLastLapSec?: number;
  sessionBestLapSec?: number | null;
}

function classBadge(classId: number): { label: string; color: string } {
  if (classId === 1703) return { label: "GT3", color: "#38BDF8" };
  if (classId === 2104) return { label: "GT4", color: "#F97316" };
  const palette = ["#38BDF8", "#F97316", "#A855F7", "#22C55E", "#EAB308", "#EC4899"];
  return {
    label: `C${Math.abs(classId) % 9}`,
    color: palette[Math.abs(classId) % palette.length],
  };
}

function formatLapShort(sec: number | null | undefined): string {
  if (sec === null || sec === undefined || !Number.isFinite(sec) || sec <= 1) return "--:--.-";
  const mins = Math.floor(sec / 60);
  const rem = sec - mins * 60;
  return `${mins}:${rem.toFixed(1).padStart(4, "0")}`;
}

function formatRating(rating: number | null | undefined): string {
  if (rating === null || rating === undefined || !Number.isFinite(rating) || rating <= 0) {
    return "—";
  }
  return rating >= 1000 ? `${(rating / 1000).toFixed(1)}k` : `${Math.round(rating)}`;
}

function sectorColor(state: number): string {
  switch (state) {
    case 3:
      return "#C084FC"; // purple = overall best
    case 2:
      return "#22C55E"; // green = personal best
    case 1:
      return "#F59E0B"; // amber = slower
    default:
      return "rgba(255,255,255,0.12)"; // pending
  }
}

function tyreRingColor(subtype: number): string {
  switch (subtype) {
    case 0:
      return "#FB7185"; // Soft (pink/red)
    case 1:
      return "#FACC15"; // Medium (yellow)
    case 2:
      return "#F1F5F9"; // Hard (white)
    case 3:
      return "#38BDF8"; // Wet / Alternate
    default:
      return "#94A3B8";
  }
}

export function RelativeWidget({
  entries,
  completedLaps = 0,
  selfLastLapSec = 0,
  sessionBestLapSec = null,
}: RelativeWidgetProps) {
  const selfIdx = entries.findIndex((e) => e.isSelf);
  const self = selfIdx >= 0 ? entries[selfIdx] : null;
  const ahead = selfIdx > 0 ? entries[selfIdx - 1] : null;
  const behind =
    selfIdx >= 0 && selfIdx + 1 < entries.length ? entries[selfIdx + 1] : null;

  const aheadGap = ahead ? Math.abs(ahead.timeDeltaSec) : null;
  const behindGap = behind ? Math.abs(behind.timeDeltaSec) : null;
  const aheadFill = aheadGap !== null ? Math.max(8, Math.min(100, (1 - aheadGap / 3.5) * 100)) : 0;
  const behindFill = behindGap !== null ? Math.max(8, Math.min(100, (1 - behindGap / 3.5) * 100)) : 0;

  // Determine overall best lap (prefer $R3E session leader best, fallback to fastest visible entry)
  let overallBestLap = Number.POSITIVE_INFINITY;
  let overallBestDriver: string | null = null;
  for (const row of entries) {
    if (row.bestLapSec !== null && row.bestLapSec > 1 && row.bestLapSec < overallBestLap) {
      overallBestLap = row.bestLapSec;
      overallBestDriver = row.driverName;
    }
  }
  const raceBestSec =
    sessionBestLapSec !== null && sessionBestLapSec > 1
      ? sessionBestLapSec
      : Number.isFinite(overallBestLap)
        ? overallBestLap
        : null;
  const raceBestOwner =
    raceBestSec !== null
      ? entries.find(
          (r) => r.bestLapSec !== null && Math.abs(r.bestLapSec - raceBestSec) < 0.05
        )?.driverName ?? overallBestDriver
      : null;

  return (
    <div
      className="w-[672px] overflow-hidden rounded-[6px] border border-white/10 text-white select-none shadow-[0_8px_24px_rgba(0,0,0,0.6)]"
      style={{ backgroundColor: "rgba(11, 14, 19, 0.92)", backdropFilter: "blur(6px)" }}
    >
      {/* Compact Top Battle Bar */}
      <div className="border-b border-white/10 bg-black/40 px-3 py-1.5">
        <div className="mb-1 flex items-center justify-between text-[7.5px] font-bold uppercase tracking-[0.14em]">
          <span className="italic text-[#22c55e]">
            AHEAD {aheadGap !== null ? `${aheadGap.toFixed(2)}s` : "—"}
          </span>
          <span className="flex items-center gap-2 text-slate-400 tabular-nums">
            <span>
              FOR <span className="ml-0.5 text-[9px] font-extrabold text-white">P{self?.place ?? "—"}</span>
            </span>
            <span className="text-slate-600">·</span>
            <span>
              LAP <span className="ml-0.5 text-[9px] font-extrabold text-white">{completedLaps + 1}</span>
            </span>
            {raceBestSec !== null && (
              <>
                <span className="text-slate-600">·</span>
                <span className="inline-flex items-center gap-1 rounded-[2px] bg-purple-500/20 px-1.5 py-px text-[8px] font-extrabold text-purple-300">
                  <span>FL {formatLapShort(raceBestSec)}</span>
                  {raceBestOwner && (
                    <span className="max-w-[74px] truncate text-purple-200/80">
                      ({raceBestOwner})
                    </span>
                  )}
                </span>
              </>
            )}
          </span>
          <span className="italic text-[#ef4444]">
            {behindGap !== null ? `${behindGap.toFixed(2)}s` : "—"} BEHIND
          </span>
        </div>
        <div className="flex items-center gap-1.5">
          <div className="h-[4px] flex-1 overflow-hidden rounded-[1px] bg-white/10">
            <div
              className="h-full transition-all duration-100"
              style={{
                width: `${aheadFill}%`,
                background: "linear-gradient(90deg, rgba(21,128,61,0.5), #22c55e)",
              }}
            />
          </div>
          <div className="h-[8px] w-[2px] -skew-x-[18deg] bg-white/90" />
          <div className="h-[4px] flex-1 overflow-hidden rounded-[1px] bg-white/10">
            <div
              className="ml-auto h-full transition-all duration-100"
              style={{
                width: `${behindFill}%`,
                background: "linear-gradient(90deg, #ef4444, rgba(153,27,27,0.5))",
              }}
            />
          </div>
        </div>
      </div>

      {/* Column Headers */}
      <div className="grid grid-cols-[42px_42px_1fr_44px_46px_46px_48px_60px_58px_56px_32px] items-center gap-1.5 border-b border-white/[0.08] bg-black/55 px-2.5 py-1 text-[7.5px] font-bold uppercase tracking-[0.1em] text-slate-500">
        <span className="text-center">P</span>
        <span>#</span>
        <span>Name</span>
        <span className="text-center">Car</span>
        <span className="text-right">RAT</span>
        <span className="text-center">REP</span>
        <span className="text-right">GAP</span>
        <span className="text-center">Sectors</span>
        <span className="text-right">Best</span>
        <span className="text-right">Last</span>
        <span className="text-center">Tyre</span>
      </div>

      {/* Driver Rows (Relative / Standings hybrid) */}
      <div className="divide-y divide-white/[0.05]">
        {entries.length === 0 ? (
          <div className="py-3 text-center text-[10px] text-slate-500">
            Sin autos en pista
          </div>
        ) : (
          entries.map((row, idx) => {
            const cls = classBadge(row.classId);
            const isOverallBest =
              row.bestLapSec !== null &&
              row.bestLapSec > 1 &&
              Math.abs(row.bestLapSec - overallBestLap) < 0.015;
            const lastSec =
              row.lastLapSec && row.lastLapSec > 1
                ? row.lastLapSec
                : row.isSelf && selfLastLapSec > 1
                  ? selfLastLapSec
                  : null;
            const gapText = row.isSelf
              ? "0.0"
              : `${row.timeDeltaSec >= 0 ? "+" : ""}${row.timeDeltaSec.toFixed(1)}`;
            const gapColor = row.isSelf
              ? "text-slate-300"
              : row.lapsDiff > 0
                ? "text-sky-300"
                : row.lapsDiff < 0
                  ? "text-amber-300"
                  : row.timeDeltaSec > 0
                    ? "text-white"
                    : "text-[#f87171]";

            return (
              <div
                key={`${row.place}-${row.carNumber}-${idx}`}
                className="relative grid grid-cols-[42px_42px_1fr_44px_46px_46px_48px_60px_58px_56px_32px] items-center gap-1.5 px-2.5 py-[5px] text-[10.5px] tabular-nums"
                style={
                  row.isSelf
                    ? {
                        background:
                          "linear-gradient(90deg, rgba(239,68,68,0.22) 0%, rgba(239,68,68,0.06) 55%, rgba(15,23,42,0.35) 100%)",
                        boxShadow: "inset 3px 0 0 #ef4444",
                      }
                    : undefined
                }
              >
                {/* Slanted Position Badge */}
                <div className="flex justify-center">
                  <span
                    className="inline-flex h-[18px] w-[32px] -skew-x-[14deg] items-center justify-center rounded-[2px] text-[10px] font-extrabold italic leading-none"
                    style={{
                      backgroundColor: row.isSelf ? "#ef4444" : "rgba(255,255,255,0.09)",
                      color: row.isSelf ? "#ffffff" : "#e2e8f0",
                    }}
                  >
                    <span className="skew-x-[14deg]">P{row.place}</span>
                  </span>
                </div>

                {/* Class accent bar + car number */}
                <div className="flex items-center gap-1.5">
                  <span
                    className="h-3.5 w-[3px] -skew-x-[16deg] rounded-[1px]"
                    style={{ backgroundColor: cls.color }}
                  />
                  <span className="font-semibold text-slate-300">{row.carNumber}</span>
                </div>

                {/* Driver Name + YOU / PIT badge */}
                <div className="flex min-w-0 items-center gap-1.5">
                  <span className="truncate text-[10.5px] font-extrabold italic uppercase tracking-tight text-white">
                    {row.driverName}
                  </span>
                  {row.isSelf && (
                    <span className="text-[7.5px] font-extrabold italic uppercase tracking-wider text-[#f87171]">
                      YOU
                    </span>
                  )}
                  {row.inPitlane && (
                    <span className="rounded-[2px] bg-amber-500/25 px-1 text-[7.5px] font-bold text-amber-300">
                      PIT
                    </span>
                  )}
                </div>

                {/* Car Class Pill */}
                <div className="flex justify-center">
                  <span
                    className="rounded-[3px] border px-1.5 py-px text-[8px] font-bold tracking-wider"
                    style={{
                      borderColor: `${cls.color}66`,
                      backgroundColor: `${cls.color}1a`,
                      color: cls.color,
                    }}
                  >
                    {cls.label}
                  </span>
                </div>

                {/* Rating */}
                <span className="text-right font-bold text-slate-100">
                  {formatRating(row.rating)}
                </span>

                {/* Reputation */}
                <span className="text-center font-bold text-[#38bdf8]">
                  {row.reputation !== null ? `${Math.round(row.reputation)}` : "—"}
                </span>

                {/* Gap */}
                <span className={`text-right font-bold ${gapColor}`}>{gapText}</span>

                {/* 3 Slanted Sector Micro-Bars */}
                <div className="flex items-center justify-center gap-1">
                  {[0, 1, 2].map((s) => (
                    <span
                      key={s}
                      className="h-[6px] w-[14px] -skew-x-[18deg] rounded-[1px]"
                      style={{ backgroundColor: sectorColor(row.sectorStates?.[s] ?? 0) }}
                    />
                  ))}
                </div>

                {/* Best Lap */}
                <div className="flex justify-end">
                  <span
                    className={`rounded-[2px] px-1 py-px text-[10px] font-bold ${
                      isOverallBest
                        ? "bg-purple-500/25 text-purple-300"
                        : row.isSelf && row.bestLapSec
                          ? "bg-cyan-500/20 text-cyan-300"
                          : "text-slate-200"
                    }`}
                  >
                    {formatLapShort(row.bestLapSec)}
                  </span>
                </div>

                {/* Last Lap */}
                <span className="text-right font-semibold text-slate-300">
                  {formatLapShort(lastSec)}
                </span>

                {/* Tyre Compound Ring */}
                <div className="flex justify-center">
                  <span
                    className="h-[11px] w-[11px] rounded-full border-[2.5px]"
                    style={{ borderColor: tyreRingColor(row.tyreSubtype) }}
                  />
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
