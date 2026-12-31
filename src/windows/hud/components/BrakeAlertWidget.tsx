import type { BrakingAlertSnapshot } from "../../../shared/types/telemetry";

interface BrakeAlertWidgetProps {
  alert: BrakingAlertSnapshot;
  editMode: boolean;
}

function gripColor(pct: number): string {
  if (pct < 70) return "#EF4444";
  if (pct < 85) return "#EAB308";
  return "#22C55E";
}

const WHEEL_NAMES = ["FL", "FR", "RL", "RR"] as const;

export function BrakeAlertWidget({ alert, editMode }: BrakeAlertWidgetProps) {
  const isCritical = alert.level === "OVERSPEED_CRITICAL";
  const isBrakeNow = alert.level === "BRAKE_NOW";
  const isPrepare = alert.level === "PREPARE";
  const isIdle = alert.level === "IDLE";

  const mainColor = isCritical
    ? "#EF4444"
    : isBrakeNow
      ? "#F97316"
      : isPrepare
        ? "#EAB308"
        : gripColor(alert.effectiveGripPct);

  const gColor = gripColor(alert.effectiveGripPct);
  const lowGrip = alert.effectiveGripPct < 88 || alert.offTrackWheels > 0;
  const causeLabel = alert.primaryCauseLabel;

  // Compact low-profile Grip pill while cruising on straights (not approaching a corner)
  if (isIdle && !editMode) {
    return (
      <div
        className="cmrt-panel flex w-[296px] items-center justify-between px-3 py-1.5 text-white select-none"
        style={{
          borderColor: lowGrip || causeLabel ? gColor : "rgba(255, 255, 255, 0.08)",
          opacity: lowGrip || causeLabel ? 1 : 0.78,
        }}
      >
        <div className="flex items-center gap-1.5">
          <span
            className="text-[11px] font-bold tracking-wide tabular-nums"
            style={{ color: gColor }}
          >
            {alert.offTrackWheels > 0
              ? `OFF-TRACK ${Math.round(alert.effectiveGripPct)}%`
              : lowGrip
                ? `BAJO GRIP ${Math.round(alert.effectiveGripPct)}%`
                : `GRIP ${Math.round(alert.effectiveGripPct)}%`}
          </span>
          {causeLabel && (
            <span className="rounded-[2px] bg-amber-500/25 px-1 py-px text-[9px] font-bold text-amber-200">
              {causeLabel}
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <div className="flex items-center gap-0.5">
            {alert.wheelGripPct.map((g, idx) => (
              <div
                key={WHEEL_NAMES[idx]}
                title={`${WHEEL_NAMES[idx]}: ${Math.round(g)}%`}
                className="h-2.5 w-2 rounded-[1px]"
                style={{ backgroundColor: gripColor(g) }}
              />
            ))}
          </div>
          <span className="text-[9px] text-slate-400 tabular-nums">
            {alert.zonesLearned > 0 ? `${alert.zonesLearned} curvas` : "Aprendiendo"}
          </span>
        </div>
      </div>
    );
  }

  const headline = isCritical
    ? "¡FRENA!"
    : isBrakeNow
      ? "FRENAR"
      : isPrepare
        ? "PREPARA FRENADA"
        : "ALERTA FRENADA";

  const halfBarPct = Math.max(0, Math.min(1, alert.urgencyNorm)) * 50;
  const distText =
    alert.distToBrakeM !== null
      ? alert.distToBrakeM < 0
        ? `PASADO ${Math.round(alert.distToBrakeM)} m`
        : `${Math.round(alert.distToBrakeM)} m`
      : "BAJO GRIP";

  return (
    <div
      className={`cmrt-panel w-[296px] px-3 py-2 text-white select-none ${
        isCritical ? "animate-pulse" : ""
      }`}
      style={{
        borderColor: mainColor,
        boxShadow: isCritical
          ? "0 0 18px rgba(239, 68, 68, 0.75)"
          : isBrakeNow
            ? "0 0 12px rgba(249, 115, 22, 0.45)"
            : "0 4px 12px rgba(0, 0, 0, 0.4)",
      }}
    >
      {/* Top Row: Corner + Callout + Effective Grip */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5">
          {alert.cornerLabel && (
            <span className="rounded-[2px] bg-white/15 px-1.5 py-0.5 text-[10px] font-bold text-white">
              {alert.cornerLabel}
            </span>
          )}
          <span
            className="text-sm font-extrabold tracking-wider"
            style={{ color: isCritical ? "#FFFFFF" : mainColor }}
          >
            {headline}
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          <div className="flex items-center gap-0.5">
            {alert.wheelGripPct.map((g, idx) => (
              <div
                key={WHEEL_NAMES[idx]}
                className="h-2.5 w-1.5 rounded-[1px]"
                style={{ backgroundColor: gripColor(g) }}
              />
            ))}
          </div>
          <span
            className="text-[11px] font-bold tabular-nums"
            style={{ color: gColor }}
          >
            {Math.round(alert.effectiveGripPct)}%
          </span>
        </div>
      </div>

      {/* Converging F1/CMRT braking countdown bar */}
      <div className="relative mt-2 h-3 w-full overflow-hidden rounded-[2px] bg-white/10">
        <div
          className="absolute bottom-0 left-0 top-0 transition-[width] duration-[20ms] ease-linear"
          style={{ width: `${halfBarPct}%`, backgroundColor: mainColor }}
        />
        <div
          className="absolute bottom-0 right-0 top-0 transition-[width] duration-[20ms] ease-linear"
          style={{ width: `${halfBarPct}%`, backgroundColor: mainColor }}
        />
        <div className="absolute bottom-0 left-1/2 top-0 w-0.5 -translate-x-1/2 bg-white/85" />
      </div>

      {/* Bottom Metrics Row */}
      <div className="mt-1.5 flex items-center justify-between text-[10px] tabular-nums">
        <span className="font-semibold text-slate-100">{distText}</span>

        <span className="text-slate-300">
          {alert.speedDeltaKmh >= 0.5 ? (
            <span className="text-amber-300">+{alert.speedDeltaKmh.toFixed(0)} km/h</span>
          ) : alert.speedDeltaKmh <= -0.5 ? (
            <span className="text-sky-300">{alert.speedDeltaKmh.toFixed(0)} km/h</span>
          ) : (
            "En ritmo"
          )}
          {alert.targetApexKmh !== null ? ` · Vmin ${Math.round(alert.targetApexKmh)}` : ""}
        </span>

        {alert.earlyShiftM >= 3.0 ? (
          <span className="rounded-[2px] bg-amber-500/25 px-1 py-0.5 text-[9px] font-bold text-amber-200">
            +{Math.round(alert.earlyShiftM)}m{causeLabel ? ` · ${causeLabel}` : " antes"}
          </span>
        ) : causeLabel ? (
          <span className="rounded-[2px] bg-amber-500/20 px-1 py-0.5 text-[9px] font-bold text-amber-200">
            {causeLabel}
          </span>
        ) : (
          <span className="text-[9px] text-slate-400">
            {alert.offTrackWheels > 0 ? "PISTA SUCIADA" : "Ref OK"}
          </span>
        )}
      </div>
    </div>
  );
}
