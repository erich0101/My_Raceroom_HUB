import { useEffect, useState } from "react";
import { resolveBrandSlug } from "../../../shared/utils/brandLogos";
import type {
  BrakingAlertSnapshot,
  DamageDiagnosticSnapshot,
  FuelStrategySnapshot,
  RelativeDriverEntry,
} from "../../../shared/types/telemetry";

interface GearRpmWidgetProps {
  gear: number;
  speedKmh: number;
  rpm: number;
  maxRpm: number;
  upshiftRpm: number;
  tcActive: boolean;
  absActive: boolean;
  tcSetting: number;
  absSetting: number;
  position?: number;
  completedLaps?: number;
  lapDistanceM?: number;
  trackLengthM?: number;
  lapTimeCurrentSec?: number;
  lapTimePreviousSec?: number;
  lapTimeBestSec?: number;
  sessionTimeRemainingSec?: number;
  incidentPoints?: number;
  liveDeltaSec?: number | null;
  relativeEntries?: RelativeDriverEntry[];
  fuelStrategy?: FuelStrategySnapshot;
  brakingAlert?: BrakingAlertSnapshot;
  damageDiag?: DamageDiagnosticSnapshot;
  playerName?: string;
  carName?: string;
  driverAvatar?: string | null;
  flagBlack?: boolean;
  flagYellow?: boolean;
  flagBlue?: boolean;
  flagWhite?: boolean;
  flagCheckered?: boolean;
  flagBlackAndWhite?: boolean;
  flagGreen?: boolean;
}

interface ActiveFlagDisplay {
  label: string;
  bg: string;
  text: string;
  ring: string;
  pulse: boolean;
  checkered?: boolean;
}

function resolveActiveFlag(props: GearRpmWidgetProps): ActiveFlagDisplay | null {
  if (props.flagBlack) {
    return {
      label: "BLACK FLAG · PIT",
      bg: "#09090B",
      text: "#F8FAFC",
      ring: "#EF4444",
      pulse: true,
    };
  }
  if (props.flagYellow) {
    return {
      label: "YELLOW FLAG · PRECAUCIÓN",
      bg: "#FACC15",
      text: "#09090B",
      ring: "#FACC15",
      pulse: true,
    };
  }
  if (props.flagBlue) {
    return {
      label: "BLUE FLAG · CEDE PASO",
      bg: "#2563EB",
      text: "#F8FAFC",
      ring: "#3B82F6",
      pulse: true,
    };
  }
  if (props.flagBlackAndWhite) {
    return {
      label: "BANDERA B/N · AVISO",
      bg: "linear-gradient(135deg, #09090B 50%, #F8FAFC 50%)",
      text: "#FACC15",
      ring: "#F8FAFC",
      pulse: false,
    };
  }
  if (props.flagCheckered) {
    return {
      label: "CHECKERED · FINAL",
      bg: "#18181B",
      text: "#F8FAFC",
      ring: "#F8FAFC",
      pulse: false,
      checkered: true,
    };
  }
  if (props.flagWhite) {
    return {
      label: "WHITE FLAG · ÚLTIMA VUELTA",
      bg: "#F8FAFC",
      text: "#0F172A",
      ring: "#F8FAFC",
      pulse: false,
    };
  }
  return null;
}

function driverInitials(name?: string): string {
  const clean = (name || "").trim();
  if (!clean) return "P";
  const parts = clean.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  }
  return clean.slice(0, 2).toUpperCase();
}

function formatGear(gear: number): { label: string; color: string } {
  if (gear === -1) return { label: "R", color: "#EF4444" };
  if (gear === 0) return { label: "N", color: "#EAB308" };
  if (gear < -1) return { label: "-", color: "#94A3B8" };
  return { label: String(gear), color: "#F8FAFC" };
}

function formatLapTime(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "--:--.---";
  const mins = Math.floor(sec / 60);
  const rem = sec - mins * 60;
  return `${mins}:${rem.toFixed(3).padStart(6, "0")}`;
}

function formatClock(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "--:--";
  const total = Math.floor(sec);
  const mins = Math.floor(total / 60);
  const rem = total % 60;
  return `${String(mins).padStart(2, "0")}:${String(rem).padStart(2, "0")}`;
}

function polar(cx: number, cy: number, r: number, angleDeg: number): { x: number; y: number } {
  const rad = ((angleDeg - 90) * Math.PI) / 180;
  return { x: cx + r * Math.cos(rad), y: cy + r * Math.sin(rad) };
}

function arcPath(cx: number, cy: number, r: number, startDeg: number, endDeg: number): string {
  const s = polar(cx, cy, r, startDeg);
  const e = polar(cx, cy, r, endDeg);
  const large = Math.abs(endDeg - startDeg) > 180 ? 1 : 0;
  return `M ${s.x.toFixed(2)} ${s.y.toFixed(2)} A ${r} ${r} 0 ${large} 1 ${e.x.toFixed(2)} ${e.y.toFixed(2)}`;
}

export function GearRpmWidget(props: GearRpmWidgetProps) {
  const {
    gear,
    speedKmh,
    rpm,
    maxRpm,
    upshiftRpm,
    tcActive,
    absActive,
    tcSetting,
    absSetting,
    position = 0,
    completedLaps = 0,
    lapDistanceM = 0,
    trackLengthM = 0,
    lapTimeCurrentSec = 0,
    lapTimePreviousSec = 0,
    lapTimeBestSec = 0,
    sessionTimeRemainingSec = -1,
    incidentPoints = 0,
    liveDeltaSec = null,
    relativeEntries = [],
    fuelStrategy,
    brakingAlert,
    damageDiag,
    playerName,
    carName,
    driverAvatar,
  } = props;

  const activeFlag = resolveActiveFlag(props);

  const maxRpmEffective = maxRpm > 1000 ? maxRpm : 9000;
  const maxK = Math.max(6, Math.ceil(maxRpmEffective / 1000));
  const dialMaxRpm = maxK * 1000;
  const startAngle = -140;
  const endAngle = 140;
  const sweep = endAngle - startAngle;

  const rpmRatio = Math.max(0, Math.min(1.02, rpm / dialMaxRpm));
  const needleAngle = startAngle + rpmRatio * sweep;
  const warnStartAngle =
    startAngle +
    ((upshiftRpm > 1000 ? upshiftRpm * 0.9 : maxRpmEffective * 0.8) / dialMaxRpm) * sweep;
  const redStartAngle =
    startAngle +
    ((upshiftRpm > 1000 ? upshiftRpm : maxRpmEffective * 0.92) / dialMaxRpm) * sweep;
  const atUpshift = upshiftRpm > 500 && rpm >= upshiftRpm;
  const gearDisplay = formatGear(gear);

  const selfIdx = relativeEntries.findIndex((e) => e.isSelf);
  const ahead = selfIdx > 0 ? relativeEntries[selfIdx - 1] : null;
  const behind =
    selfIdx >= 0 && selfIdx + 1 < relativeEntries.length
      ? relativeEntries[selfIdx + 1]
      : null;
  const aheadGap = ahead ? Math.abs(ahead.timeDeltaSec) : null;
  const behindGap = behind ? Math.abs(behind.timeDeltaSec) : null;
  const aheadFill =
    aheadGap !== null ? Math.max(8, Math.min(100, (1 - aheadGap / 3.5) * 100)) : 0;
  const behindFill =
    behindGap !== null ? Math.max(8, Math.min(100, (1 - behindGap / 3.5) * 100)) : 0;

  const lastVsBest =
    lapTimePreviousSec > 1 && lapTimeBestSec > 1
      ? lapTimePreviousSec - lapTimeBestSec
      : null;
  const lapPct =
    trackLengthM > 10
      ? Math.max(0, Math.min(100, Math.round((lapDistanceM / trackLengthM) * 100)))
      : 0;
  const effectivePos =
    position > 0 ? position : selfIdx >= 0 ? relativeEntries[selfIdx].place : 0;
  const gripPct = brakingAlert ? Math.round(brakingAlert.effectiveGripPct) : 100;
  const [brandLogoFailed, setBrandLogoFailed] = useState(false);
  const brandSlug = resolveBrandSlug(carName ?? "");
  const brandLogoSrc = brandSlug && !brandLogoFailed ? `/brand-logos/${brandSlug}.svg` : null;

  useEffect(() => {
    setBrandLogoFailed(false);
  }, [brandSlug]);

  const dmgPct = damageDiag ? Math.round(damageDiag.totalMaxDamagePct) : 0;

  const fuelMinsText =
    fuelStrategy?.timeRemainingSec && fuelStrategy.timeRemainingSec > 0
      ? `${Math.round(fuelStrategy.timeRemainingSec / 60)}m`
      : "--m";

  const tachRingColor = activeFlag
    ? activeFlag.ring
    : atUpshift
      ? "#3B82F6"
      : "rgba(255,255,255,0.14)";
  const tachGlow = activeFlag
    ? `0 0 22px ${activeFlag.ring}aa, 0 8px 24px rgba(0,0,0,0.75)`
    : atUpshift
      ? "0 0 18px rgba(59,130,246,0.75), 0 8px 24px rgba(0,0,0,0.75)"
      : "0 8px 24px rgba(0,0,0,0.75)";

  return (
    <div className="relative flex w-[830px] shrink-0 flex-col select-none">
      {/* Visual Flag Alert Banner (floats above cluster when any flag is active) */}
      {activeFlag && (
        <div
          className={`mb-1.5 ml-[128px] mr-[96px] flex items-center justify-center gap-2 rounded-[4px] border px-3 py-1 text-[10px] font-extrabold italic uppercase tracking-[0.16em] shadow-lg ${
            activeFlag.pulse ? "animate-pulse" : ""
          }`}
          style={{
            background: activeFlag.bg,
            borderColor: activeFlag.ring,
            color: activeFlag.text,
            boxShadow: `0 0 16px ${activeFlag.ring}88`,
          }}
        >
          {activeFlag.checkered && (
            <span className="inline-grid h-3 w-4 grid-cols-4 grid-rows-2 overflow-hidden rounded-[1px] border border-white/40">
              {Array.from({ length: 8 }).map((_, i) => (
                <span
                  key={i}
                  className={
                    (Math.floor(i / 4) + (i % 4)) % 2 === 0 ? "bg-white" : "bg-black"
                  }
                />
              ))}
            </span>
          )}
          <span>{activeFlag.label}</span>
        </div>
      )}

      <div className="relative flex items-center">
        {/* Right Pill Container (fixed width so live timers never cause layout jitter) */}
        <div
          className="ml-[86px] mr-[46px] flex min-w-0 flex-1 flex-col overflow-hidden rounded-r-[48px] border border-white/10 pl-[76px] pr-[68px] pt-1.5 pb-0 text-white shadow-[0_10px_28px_rgba(0,0,0,0.6)]"
          style={{
            backgroundColor: "rgba(11, 16, 23, 0.90)",
            backdropFilter: "blur(6px)",
            borderColor: activeFlag ? activeFlag.ring : "rgba(255,255,255,0.10)",
          }}
        >
          {/* Top Mini Battle Strip */}
          <div className="mb-1.5 flex items-center justify-between gap-2 border-b border-white/10 pb-1">
            <div className="flex min-w-0 flex-1 items-center gap-1.5">
              <span className="inline-flex w-[28px] shrink-0 -skew-x-[14deg] items-center justify-center rounded-[2px] bg-[#22c55e] py-0.5 text-[9px] font-extrabold italic leading-none text-slate-950 tabular-nums">
                <span className="skew-x-[14deg]">{ahead ? `P${ahead.place}` : "—"}</span>
              </span>
              <span className="min-w-0 flex-1 truncate text-[9.5px] font-extrabold italic uppercase text-slate-100">
                {ahead ? ahead.driverName : "CLEAR"}
              </span>
              <span className="w-[34px] shrink-0 text-right text-[10px] font-bold tabular-nums text-[#22c55e]">
                {aheadGap !== null ? aheadGap.toFixed(2) : "--"}
              </span>
            </div>

            <div className="flex w-[112px] shrink-0 items-center gap-1">
              <div className="h-[4px] flex-1 overflow-hidden rounded-[1px] bg-white/10">
                <div className="h-full bg-[#22c55e]" style={{ width: `${aheadFill}%` }} />
              </div>
              <div className="h-[7px] w-[2px] -skew-x-[18deg] bg-white/85" />
              <div className="h-[4px] flex-1 overflow-hidden rounded-[1px] bg-white/10">
                <div className="ml-auto h-full bg-[#ef4444]" style={{ width: `${behindFill}%` }} />
              </div>
            </div>

            <div className="flex min-w-0 flex-1 items-center justify-end gap-1.5">
              <span className="w-[34px] shrink-0 text-left text-[10px] font-bold tabular-nums text-[#f87171]">
                {behindGap !== null ? behindGap.toFixed(2) : "--"}
              </span>
              <span className="min-w-0 flex-1 truncate text-right text-[9.5px] font-extrabold italic uppercase text-slate-100">
                {behind ? behind.driverName : "CLEAR"}
              </span>
              <span className="inline-flex w-[28px] shrink-0 -skew-x-[14deg] items-center justify-center rounded-[2px] bg-[#ef4444] py-0.5 text-[9px] font-extrabold italic leading-none text-white tabular-nums">
                <span className="skew-x-[14deg]">{behind ? `P${behind.place}` : "—"}</span>
              </span>
            </div>
          </div>

          {/* Main Telemetry Grid (all column widths locked) */}
          <div className="flex items-center justify-between gap-3 pb-1.5">
            {/* Column 1: Incidents / Delta / ABS / TC */}
            <div className="grid w-[104px] shrink-0 grid-cols-2 gap-x-2.5 gap-y-1 text-left">
              <div>
                <div className="text-[7px] font-bold uppercase tracking-wider text-slate-400">
                  Incidents
                </div>
                <div className="text-[14px] font-extrabold leading-tight tabular-nums text-white">
                  {incidentPoints}x
                </div>
              </div>
              <div>
                <div className="text-[7px] font-bold uppercase tracking-wider text-slate-400">
                  Delta
                </div>
                <div
                  className={`text-[14px] font-extrabold leading-tight tabular-nums ${
                    liveDeltaSec === null
                      ? "text-slate-400"
                      : liveDeltaSec < 0
                        ? "text-[#22c55e]"
                        : "text-[#f87171]"
                  }`}
                >
                  {liveDeltaSec !== null
                    ? `${liveDeltaSec >= 0 ? "+" : ""}${liveDeltaSec.toFixed(2)}`
                    : "--"}
                </div>
              </div>
              <div>
                <div className="text-[7px] font-bold uppercase tracking-wider text-slate-400">
                  ABS
                </div>
                <div
                  className={`text-[13px] font-extrabold leading-tight tabular-nums ${
                    absActive
                      ? "text-[#facc15] drop-shadow-[0_0_6px_rgba(250,204,21,0.8)]"
                      : "text-white"
                  }`}
                >
                  {absSetting >= 0 ? absSetting : "—"}
                </div>
              </div>
              <div>
                <div className="text-[7px] font-bold uppercase tracking-wider text-slate-400">
                  TC
                </div>
                <div
                  className={`text-[13px] font-extrabold leading-tight tabular-nums ${
                    tcActive
                      ? "text-[#facc15] drop-shadow-[0_0_6px_rgba(250,204,21,0.8)]"
                      : "text-white"
                  }`}
                >
                  {tcSetting >= 0 ? tcSetting : "—"}
                </div>
              </div>
            </div>

            {/* Column 2: Corner / Grip micro indicator */}
            <div className="flex w-[64px] shrink-0 flex-col items-center justify-center rounded border border-white/10 bg-white/[0.03] px-1.5 py-1 text-center">
              <div className="text-[7px] font-bold uppercase tracking-wider text-slate-400">
                {brakingAlert?.cornerLabel ?? "TRACK"}
              </div>
              <div
                className="mt-0.5 text-[13px] font-extrabold leading-none tabular-nums"
                style={{
                  color: gripPct < 75 ? "#EF4444" : gripPct < 88 ? "#EAB308" : "#22C55E",
                }}
              >
                {gripPct}%
              </div>
              <div className="mt-1 text-[8px] font-semibold tabular-nums text-amber-300">
                {brakingAlert?.distToBrakeM !== null && brakingAlert?.distToBrakeM !== undefined
                  ? `${Math.round(brakingAlert.distToBrakeM)}m`
                  : "GRIP"}
              </div>
            </div>

            {/* Column 3: Timings (fixed width + monospace digits to stop horizontal jitter) */}
            <div className="w-[162px] shrink-0 overflow-hidden border-l border-white/10 pl-3 leading-tight">
              <div className="text-[7px] font-bold italic uppercase tracking-wider text-slate-400">
                This Lap
              </div>
              <div className="whitespace-nowrap font-mono text-[19px] font-extrabold leading-none tracking-tight tabular-nums text-white">
                {formatLapTime(lapTimeCurrentSec)}
              </div>
              <div className="mt-1 flex items-center gap-1.5 text-[9px] tabular-nums">
                <span className="w-6 shrink-0 text-[7px] font-bold italic uppercase text-slate-400">
                  Last
                </span>
                <span className="w-[56px] shrink-0 whitespace-nowrap font-mono font-semibold text-slate-200">
                  {formatLapTime(lapTimePreviousSec)}
                </span>
                {lastVsBest !== null && (
                  <span
                    className={`w-[36px] shrink-0 whitespace-nowrap font-mono text-[8.5px] font-bold ${
                      lastVsBest <= 0 ? "text-[#22c55e]" : "text-[#f87171]"
                    }`}
                  >
                    {lastVsBest >= 0 ? "+" : ""}
                    {lastVsBest.toFixed(2)}
                  </span>
                )}
              </div>
              <div className="mt-0.5 flex items-center gap-1.5 text-[9px] tabular-nums">
                <span className="w-6 shrink-0 text-[7px] font-bold italic uppercase text-slate-400">
                  Best
                </span>
                <span className="whitespace-nowrap rounded bg-cyan-500/15 px-1 font-mono font-bold text-cyan-300">
                  {formatLapTime(lapTimeBestSec)}
                </span>
              </div>
            </div>

            {/* Column 4: Race Time Left & Position Badge */}
            <div className="flex w-[166px] shrink-0 items-center justify-between gap-2 border-l border-white/10 pl-3">
              <div className="min-w-0">
                <div className="text-[7px] font-bold italic uppercase tracking-wider text-slate-400">
                  Race · Time Left
                </div>
                <div className="whitespace-nowrap font-mono text-[25px] font-extrabold leading-none tracking-tight tabular-nums text-white">
                  {formatClock(sessionTimeRemainingSec)}
                </div>
                <div className="mt-1.5 flex items-center gap-1.5 text-[8px] font-bold uppercase text-slate-400 tabular-nums">
                  <span className="shrink-0">Lap {completedLaps + 1}</span>
                  <div className="h-[4px] w-[40px] shrink-0 overflow-hidden rounded bg-white/15">
                    <div className="h-full bg-[#22c55e]" style={{ width: `${lapPct}%` }} />
                  </div>
                  <span className="w-[24px] shrink-0 text-right">{lapPct}%</span>
                </div>
              </div>

              <div className="flex h-10 w-12 shrink-0 -skew-x-[14deg] items-center justify-center rounded-[4px] bg-[#ef4444] shadow-[0_0_12px_rgba(239,68,68,0.4)]">
                <span className="skew-x-[14deg] text-[18px] font-extrabold italic leading-none text-white tabular-nums">
                  P{effectivePos > 0 ? effectivePos : "—"}
                </span>
              </div>
            </div>
          </div>

          {/* Bottom Status Sub-Strip: Car (+ Official Brand Logo, Replay card style) | Fuel | Grip | Damage */}
          <div className="-ml-10 mr-2 flex items-center justify-between gap-4 rounded-b-[6px] border-t border-white/10 bg-[#0D1117]/95 px-4 py-1.5 text-[9px] font-semibold tabular-nums text-slate-300">
            <div className="flex min-w-0 items-center gap-2.5 truncate">
              {brandLogoSrc && (
                <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-white/15 bg-white/8 p-1 shadow-inner">
                  <img
                    src={brandLogoSrc}
                    alt={brandSlug ?? ""}
                    onError={() => setBrandLogoFailed(true)}
                    className="h-full w-full object-contain"
                  />
                </div>
              )}
              <span className="max-w-[230px] truncate font-sans text-[11px] font-extrabold uppercase tracking-wide text-slate-100">
                {carName || "—"}
              </span>
            </div>

            <div className="flex shrink-0 items-center gap-3">
              <div>
                <span className="mr-1 text-[7px] italic uppercase text-slate-500">Fuel</span>
                <span className="text-emerald-300">
                  {fuelStrategy ? `${fuelStrategy.fuelLeftL.toFixed(1)}L` : "--"}
                </span>
                {fuelStrategy?.lapsRemainingExact !== null &&
                  fuelStrategy?.lapsRemainingExact !== undefined && (
                    <span className="ml-1 text-slate-300">
                      ({fuelStrategy.lapsRemainingExact.toFixed(1)}v · {fuelMinsText})
                    </span>
                  )}
              </div>
              <div>
                <span className="mr-1 text-[7px] italic uppercase text-slate-500">Grip</span>
                <span
                  style={{
                    color: gripPct < 75 ? "#EF4444" : gripPct < 88 ? "#EAB308" : "#22C55E",
                  }}
                >
                  {gripPct}%
                </span>
              </div>
              <div>
                <span className="mr-1 text-[7px] italic uppercase text-slate-500">Daño</span>
                <span
                  className={
                    dmgPct >= 15
                      ? "text-rose-400"
                      : dmgPct >= 2
                        ? "text-amber-300"
                        : "text-slate-200"
                  }
                >
                  {dmgPct}%
                </span>
              </div>
            </div>
          </div>
        </div>

        {/* Left Overlapping Circular Analog Tachometer */}
        <div
          className="absolute left-0 top-1/2 h-[152px] w-[152px] -translate-y-1/2 rounded-full border-2"
          style={{
            borderColor: tachRingColor,
            background:
              "radial-gradient(circle at 50% 45%, #161d29 0%, #0b0f16 74%, #070a0f 100%)",
            boxShadow: tachGlow,
          }}
        >
          <svg viewBox="0 0 160 160" className="h-full w-full">
            <path
              d={arcPath(80, 80, 66, startAngle, endAngle)}
              fill="none"
              stroke="rgba(255,255,255,0.12)"
              strokeWidth="3.5"
              strokeLinecap="round"
            />
            <path
              d={arcPath(80, 80, 66, warnStartAngle, redStartAngle)}
              fill="none"
              stroke="#eab308"
              strokeWidth="4"
            />
            <path
              d={arcPath(80, 80, 66, redStartAngle, endAngle)}
              fill="none"
              stroke="#ef4444"
              strokeWidth="4.5"
            />

            {Array.from({ length: maxK + 1 }).map((_, k) => {
              const ang = startAngle + (k / maxK) * sweep;
              const pOuter = polar(80, 80, 62, ang);
              const pInner = polar(80, 80, 53, ang);
              const pText = polar(80, 80, 44, ang);
              const isRed =
                k * 1000 >= (upshiftRpm > 1000 ? upshiftRpm : maxRpmEffective * 0.92);
              const isWarn = !isRed && k * 1000 >= maxRpmEffective * 0.8;
              return (
                <g key={k}>
                  <line
                    x1={pOuter.x}
                    y1={pOuter.y}
                    x2={pInner.x}
                    y2={pInner.y}
                    stroke={isRed ? "#ef4444" : isWarn ? "#eab308" : "#e2e8f0"}
                    strokeWidth="2"
                  />
                  <text
                    x={pText.x}
                    y={pText.y + 3}
                    textAnchor="middle"
                    fontSize="9"
                    fontWeight="700"
                    fill={isRed ? "#ef4444" : isWarn ? "#facc15" : "#cbd5e1"}
                  >
                    {k}
                  </text>
                </g>
              );
            })}

            <g transform={`rotate(${needleAngle.toFixed(1)} 80 80)`}>
              <line
                x1="80"
                y1="88"
                x2="80"
                y2="20"
                stroke="#ef4444"
                strokeWidth="2.6"
                strokeLinecap="round"
              />
              <circle cx="80" cy="80" r="6" fill="#0f172a" stroke="#475569" strokeWidth="1.5" />
              <circle cx="80" cy="80" r="2.2" fill="#ef4444" />
            </g>
          </svg>

          <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center pt-5">
            <div className="text-[6.5px] font-bold uppercase tracking-[0.16em] text-slate-400">
              Gear
            </div>
            <div
              className="text-[30px] font-extrabold leading-none tabular-nums"
              style={{ color: gearDisplay.color }}
            >
              {gearDisplay.label}
            </div>
            <div className="mt-1.5 text-[13px] font-bold leading-none tabular-nums text-white">
              {Math.round(speedKmh)}
            </div>
            <div className="text-[6px] font-semibold uppercase tracking-wider text-slate-400">
              km/h
            </div>
            <div className="mt-0.5 text-[8px] font-bold tabular-nums text-slate-300">
              {Math.round(rpm)}
            </div>
          </div>
        </div>

        {/* Right Overlapping Driver Avatar Medallion (smaller than left 152px tachometer) */}
        <div className="absolute right-0 top-1/2 flex h-[106px] w-[106px] -translate-y-1/2 flex-col items-center justify-center">
          <div
            className="relative h-[104px] w-[104px] overflow-hidden rounded-full border-2 bg-slate-900"
            style={{
              borderColor: activeFlag ? activeFlag.ring : "rgba(56, 189, 248, 0.72)",
              boxShadow: activeFlag
                ? `0 0 18px ${activeFlag.ring}aa, 0 8px 22px rgba(0,0,0,0.75)`
                : "0 0 14px rgba(56,189,248,0.28), 0 8px 22px rgba(0,0,0,0.75)",
            }}
          >
            {driverAvatar ? (
              <img
                src={driverAvatar}
                alt={playerName || "Piloto"}
                className="h-full w-full object-cover object-top"
              />
            ) : (
              <div className="flex h-full w-full items-center justify-center bg-gradient-to-br from-slate-800 to-slate-950 text-[28px] font-extrabold italic text-slate-200">
                {driverInitials(playerName)}
              </div>
            )}
          </div>

          <div
            className="absolute -bottom-2.5 max-w-[118px] -skew-x-[14deg] rounded-[3px] border px-2 py-0.5 shadow-lg"
            style={{
              backgroundColor: "rgba(9, 13, 20, 0.96)",
              borderColor: activeFlag ? activeFlag.ring : "rgba(56, 189, 248, 0.55)",
            }}
          >
            <div className="skew-x-[14deg] truncate text-[8.5px] font-extrabold italic uppercase tracking-wide text-white">
              {playerName || "PILOTO"}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
