import type { PressureUnit } from "../../../shared/types/hud";
import type { GripLossCause, WheelGripDiagnostic } from "../../../shared/types/telemetry";

interface TyreBrakeWidgetProps {
  tyreTempZonesC: [
    [number, number, number],
    [number, number, number],
    [number, number, number],
    [number, number, number],
  ];
  tyrePressureKpa: [number, number, number, number];
  tyreWearPct: [number, number, number, number];
  brakeTempC: [number, number, number, number];
  pressureUnit: PressureUnit;
  wheelDiagnostics?: [
    WheelGripDiagnostic,
    WheelGripDiagnostic,
    WheelGripDiagnostic,
    WheelGripDiagnostic,
  ];
}

const WHEEL_LABELS = ["FL", "FR", "RL", "RR"] as const;

/** Normative thermal gradient from Section 6.3 Widget 4 */
function tyreZoneColor(tempC: number): string {
  if (tempC < 70) return "#3B82F6"; // blue (< 70°C)
  if (tempC < 75) return "#0EA5E9"; // transition toward optimal
  if (tempC <= 95) return "#22C55E"; // green optimal (75-95°C)
  if (tempC <= 105) return "#F97316"; // orange (95-105°C)
  return "#EF4444"; // red (> 105°C)
}

function gripColor(pct: number): string {
  if (pct < 75) return "#EF4444";
  if (pct < 88) return "#EAB308";
  return "#22C55E";
}

function causeBorderColor(cause: GripLossCause, gripPct: number): string {
  if (
    cause === "OFF_TRACK" ||
    cause === "WHEEL_LOCK" ||
    cause === "WHEEL_SPIN" ||
    gripPct < 75
  ) {
    return "#EF4444";
  }
  if (
    cause === "CORNER_OVERSPEED" ||
    cause === "DIRTY_TREAD" ||
    cause === "LOW_PRESSURE" ||
    cause === "HIGH_PRESSURE" ||
    cause === "KERB" ||
    cause === "THERMAL_OR_WEAR"
  ) {
    return "#EAB308";
  }
  return "rgba(255, 255, 255, 0.25)";
}

function badgeClass(cause: GripLossCause): string {
  if (cause === "OFF_TRACK" || cause === "WHEEL_LOCK" || cause === "WHEEL_SPIN") {
    return "bg-rose-500/85 text-white";
  }
  if (cause === "LOW_PRESSURE") {
    return "bg-sky-500/80 text-slate-950";
  }
  if (cause === "HIGH_PRESSURE") {
    return "bg-amber-400/90 text-slate-950";
  }
  if (cause === "DIRTY_TREAD" || cause === "KERB" || cause === "CORNER_OVERSPEED") {
    return "bg-amber-500/85 text-slate-950";
  }
  if (cause === "THERMAL_OR_WEAR") {
    return "bg-orange-400/80 text-slate-950";
  }
  return "bg-white/10 text-emerald-300";
}

function formatPressure(kpa: number, unit: PressureUnit): string {
  if (kpa <= 0) return "--";
  if (unit === "bar") {
    return `${(kpa * 0.01).toFixed(2)}`;
  }
  return `${(kpa * 0.1450377).toFixed(1)}`;
}

interface WheelCellProps {
  label: string;
  zones: [number, number, number];
  pressureKpa: number;
  wearPct: number;
  brakeTemp: number;
  unit: PressureUnit;
  side: "left" | "right";
  diag?: WheelGripDiagnostic;
}

function WheelCell({
  label,
  zones,
  pressureKpa,
  wearPct,
  brakeTemp,
  unit,
  side,
  diag,
}: WheelCellProps) {
  const lowWear = wearPct < 30;
  const hotBrake = brakeTemp > 750;
  const avgTemp = (zones[0] + zones[1] + zones[2]) / 3;
  const gripPct = diag?.gripPct ?? 100;
  const cause: GripLossCause = diag?.cause ?? "OPTIMAL";
  const badge = diag?.badge ?? "OK";
  const pressureColor =
    diag?.pressureState === "LOW"
      ? "#38BDF8"
      : diag?.pressureState === "HIGH"
        ? "#FDBA74"
        : "#FFFFFF";

  const brakePill = (
    <div
      className="flex h-[54px] w-7 flex-col items-center justify-center rounded-[2px] border text-[9px] font-semibold tabular-nums"
      style={{
        backgroundColor: hotBrake ? "#FFFFFF" : "rgba(255, 255, 255, 0.07)",
        borderColor: hotBrake ? "#FFFFFF" : "rgba(255, 255, 255, 0.14)",
        color: hotBrake ? "#0F172A" : brakeTemp > 600 ? "#FDBA74" : "#CBD5E1",
        boxShadow: hotBrake ? "0 0 8px rgba(255, 255, 255, 0.85)" : "none",
      }}
      title={`Freno ${label}: ${Math.round(brakeTemp)}°C`}
    >
      <span>{Math.round(brakeTemp)}</span>
      <span className="text-[7px] opacity-75">°C</span>
    </div>
  );

  return (
    <div className="flex flex-col items-center gap-0.5">
      {/* Per-wheel Grip % + Root-Cause Badge */}
      <div className="flex w-full items-center justify-between gap-1 px-0.5 text-[8px] tabular-nums">
        <span className="font-bold" style={{ color: gripColor(gripPct) }}>
          {Math.round(gripPct)}%
        </span>
        <span className={`rounded-[2px] px-1 py-px font-bold leading-none ${badgeClass(cause)}`}>
          {badge}
        </span>
      </div>

      <div className="flex items-center gap-1">
        {side === "right" && brakePill}

        <div className="flex flex-col items-center gap-0.5">
          {/* Tire body: 3 surface temperature zones + pressure overlay */}
          <div
            className="relative h-[54px] w-[52px] overflow-hidden rounded-[4px] border-[1.5px] bg-black/50"
            style={{ borderColor: causeBorderColor(cause, gripPct) }}
          >
            <div className="grid h-full w-full grid-cols-3">
              {zones.map((z, idx) => (
                <div
                  key={idx}
                  className="h-full"
                  style={{ backgroundColor: tyreZoneColor(z), opacity: 0.78 }}
                />
              ))}
            </div>
            <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center bg-black/30">
              <span className="text-[8px] font-medium uppercase text-white/80">
                {label}
              </span>
              <span
                className="text-[11px] font-bold leading-none tabular-nums drop-shadow"
                style={{ color: pressureColor }}
              >
                {formatPressure(pressureKpa, unit)}
              </span>
              <span className="mt-0.5 text-[8px] leading-none text-white/85 tabular-nums">
                {Math.round(avgTemp)}°
              </span>
            </div>
          </div>

          {/* Horizontal residual wear bar (alert < 30%) */}
          <div className="flex w-[52px] items-center gap-1">
            <div className="h-1.5 flex-1 overflow-hidden rounded-[1px] bg-white/15">
              <div
                className="h-full transition-all duration-100"
                style={{
                  width: `${Math.max(0, Math.min(100, wearPct))}%`,
                  backgroundColor: lowWear ? "#EF4444" : "#22C55E",
                }}
              />
            </div>
            <span
              className={`text-[8px] tabular-nums ${
                lowWear ? "font-bold text-rose-400" : "text-slate-300"
              }`}
            >
              {Math.round(wearPct)}%
            </span>
          </div>
        </div>

        {side === "left" && brakePill}
      </div>
    </div>
  );
}

export function TyreBrakeWidget({
  tyreTempZonesC,
  tyrePressureKpa,
  tyreWearPct,
  brakeTempC,
  pressureUnit,
  wheelDiagnostics,
}: TyreBrakeWidgetProps) {
  return (
    <div className="cmrt-panel p-2.5 text-white select-none">
      <div className="mb-1.5 flex items-center justify-between text-[9px] uppercase tracking-wider text-slate-400">
        <span>Neumáticos / Grip</span>
        <span>{pressureUnit.toUpperCase()}</span>
      </div>
      <div className="grid grid-cols-2 gap-x-3 gap-y-2">
        <WheelCell
          label={WHEEL_LABELS[0]}
          zones={tyreTempZonesC[0]}
          pressureKpa={tyrePressureKpa[0]}
          wearPct={tyreWearPct[0]}
          brakeTemp={brakeTempC[0]}
          unit={pressureUnit}
          side="left"
          diag={wheelDiagnostics?.[0]}
        />
        <WheelCell
          label={WHEEL_LABELS[1]}
          zones={tyreTempZonesC[1]}
          pressureKpa={tyrePressureKpa[1]}
          wearPct={tyreWearPct[1]}
          brakeTemp={brakeTempC[1]}
          unit={pressureUnit}
          side="right"
          diag={wheelDiagnostics?.[1]}
        />
        <WheelCell
          label={WHEEL_LABELS[2]}
          zones={tyreTempZonesC[2]}
          pressureKpa={tyrePressureKpa[2]}
          wearPct={tyreWearPct[2]}
          brakeTemp={brakeTempC[2]}
          unit={pressureUnit}
          side="left"
          diag={wheelDiagnostics?.[2]}
        />
        <WheelCell
          label={WHEEL_LABELS[3]}
          zones={tyreTempZonesC[3]}
          pressureKpa={tyrePressureKpa[3]}
          wearPct={tyreWearPct[3]}
          brakeTemp={brakeTempC[3]}
          unit={pressureUnit}
          side="right"
          diag={wheelDiagnostics?.[3]}
        />
      </div>
    </div>
  );
}
