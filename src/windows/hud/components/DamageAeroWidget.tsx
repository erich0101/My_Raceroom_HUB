import type {
  DamageDiagnosticSnapshot,
  DamageSeverity,
} from "../../../shared/types/telemetry";

interface DamageAeroWidgetProps {
  diag: DamageDiagnosticSnapshot;
}

function severityColor(sev: DamageSeverity): string {
  switch (sev) {
    case "SEVERE":
      return "#EF4444";
    case "MODERATE":
      return "#F97316";
    case "LIGHT":
      return "#EAB308";
    default:
      return "#22C55E";
  }
}

function lossToColor(lossPct: number): string {
  if (lossPct >= 28) return "#EF4444";
  if (lossPct >= 10) return "#F97316";
  if (lossPct >= 2) return "#EAB308";
  return "#22C55E";
}

function SubsystemBar({
  label,
  damagePct,
  severity,
  available,
}: {
  label: string;
  damagePct: number;
  severity: DamageSeverity;
  available: boolean;
}) {
  const color = available ? severityColor(severity) : "#64748B";
  const pct = available ? Math.max(0, Math.min(100, damagePct)) : 0;
  return (
    <div className="flex items-center gap-1.5 text-[9px]">
      <span className="w-8 font-semibold text-slate-300">{label}</span>
      <div className="h-1.5 flex-1 overflow-hidden rounded-[1px] bg-white/10">
        <div
          className="h-full transition-all duration-100"
          style={{ width: `${Math.max(pct, available && pct > 0 ? 4 : 0)}%`, backgroundColor: color }}
        />
      </div>
      <span className="w-7 text-right font-semibold tabular-nums" style={{ color }}>
        {available ? `${Math.round(pct)}%` : "N/A"}
      </span>
    </div>
  );
}

export function DamageAeroWidget({ diag }: DamageAeroWidgetProps) {
  const aero = diag.aeroControl;
  const frontWingColor = lossToColor(aero.frontLossPct);
  const rearWingColor = lossToColor(aero.rearLossPct);
  const bodyColor =
    diag.aero.available && diag.aero.damagePct >= 2
      ? severityColor(diag.aero.severity)
      : "#334155";
  const engineColor = diag.engine.available
    ? severityColor(diag.engine.severity)
    : "#475569";
  const transColor = diag.transmission.available
    ? severityColor(diag.transmission.severity)
    : "#475569";

  const cornerColors = diag.corners.map((c) => severityColor(c.severity));
  const lastImpact = diag.recentImpacts[0] ?? null;

  return (
    <div className="cmrt-panel w-[244px] px-2.5 py-2 text-white select-none">
      <div className="flex items-center justify-between text-[9px] uppercase tracking-wider text-slate-400">
        <span>Daños / Control Aero</span>
        {diag.repairRecommended ? (
          <span className="rounded border border-rose-500/50 bg-rose-500/20 px-1 py-0 text-[8px] font-bold text-rose-300">
            BOX
          </span>
        ) : (
          <span
            className="text-[8px] font-semibold"
            style={{ color: severityColor(diag.overallSeverity) }}
          >
            {diag.totalMaxDamagePct < 2 ? "OK" : `${Math.round(diag.totalMaxDamagePct)}% MAX`}
          </span>
        )}
      </div>

      {/* Top row: mini SVG chassis + 4 subsystem bars */}
      <div className="mt-1.5 flex items-center gap-2.5">
        <svg viewBox="0 0 60 100" className="h-[88px] w-[54px] shrink-0">
          {/* Front wing / splitter */}
          <rect
            x="10"
            y="4"
            width="40"
            height="7"
            rx="2"
            fill={frontWingColor}
            fillOpacity="0.9"
          />
          {/* Bodywork */}
          <path
            d="M18 14 C18 11, 42 11, 42 14 L44 82 C44 86, 16 86, 16 82 Z"
            fill="#0F172A"
            stroke={bodyColor}
            strokeWidth="2"
          />
          {/* Engine block */}
          <rect
            x="24"
            y="24"
            width="12"
            height="18"
            rx="2"
            fill={engineColor}
            fillOpacity="0.75"
          />
          {/* Transmission / gearbox */}
          <rect
            x="25"
            y="60"
            width="10"
            height="16"
            rx="2"
            fill={transColor}
            fillOpacity="0.75"
          />
          {/* Rear wing / diffuser */}
          <rect
            x="9"
            y="88"
            width="42"
            height="7"
            rx="2"
            fill={rearWingColor}
            fillOpacity="0.9"
          />
          {/* Wheels / Suspension corners: FL, FR, RL, RR */}
          <rect x="3" y="18" width="9" height="18" rx="2" fill={cornerColors[0]} />
          <rect x="48" y="18" width="9" height="18" rx="2" fill={cornerColors[1]} />
          <rect x="3" y="62" width="9" height="18" rx="2" fill={cornerColors[2]} />
          <rect x="48" y="62" width="9" height="18" rx="2" fill={cornerColors[3]} />
        </svg>

        <div className="flex-1 space-y-1.5">
          <SubsystemBar
            label="AERO"
            damagePct={diag.aero.damagePct}
            severity={diag.aero.severity}
            available={diag.aero.available}
          />
          <SubsystemBar
            label="SUSP"
            damagePct={diag.suspension.damagePct}
            severity={diag.suspension.severity}
            available={diag.suspension.available}
          />
          <SubsystemBar
            label="MOT"
            damagePct={diag.engine.damagePct}
            severity={diag.engine.severity}
            available={diag.engine.available}
          />
          <SubsystemBar
            label="CAJA"
            damagePct={diag.transmission.damagePct}
            severity={diag.transmission.severity}
            available={diag.transmission.available}
          />
          {Math.abs(diag.steeringPullDeg) >= 1.2 && (
            <div className="pt-0.5 text-[8.5px] font-semibold tabular-nums text-amber-300">
              Volante {diag.steeringPullDeg > 0 ? "+" : ""}
              {diag.steeringPullDeg.toFixed(1)}° en recta
            </div>
          )}
        </div>
      </div>

      {/* Aero control effects */}
      <div className="mt-2 border-t border-white/10 pt-1.5 text-[9.5px]">
        <div className="flex items-center justify-between">
          <span className="font-semibold text-slate-200">{aero.zoneLabel}</span>
          <span className="tabular-nums text-cyan-300">
            {aero.currentDownforceN !== null
              ? `${(aero.currentDownforceN / 1000).toFixed(2)} kN`
              : "-- kN"}
          </span>
        </div>

        <div className="mt-0.5 text-[8.5px] text-slate-300">{aero.tendencyLabel}</div>

        <div className="mt-1 grid grid-cols-3 gap-1 text-[9px] tabular-nums">
          <div className="rounded bg-white/5 px-1.5 py-0.5 text-center">
            <div className="text-[7px] uppercase text-slate-400">Carga</div>
            <div
              className="font-semibold"
              style={{ color: aero.downforceLossPct >= 2 ? lossToColor(aero.downforceLossPct) : "#94A3B8" }}
            >
              -{aero.downforceLossPct.toFixed(0)}%
            </div>
          </div>
          <div className="rounded bg-white/5 px-1.5 py-0.5 text-center">
            <div className="text-[7px] uppercase text-slate-400">Punta</div>
            <div
              className={`font-semibold ${
                aero.estTopSpeedLossKmh >= 0.5 ? "text-amber-300" : "text-slate-400"
              }`}
            >
              -{aero.estTopSpeedLossKmh.toFixed(1)}
            </div>
          </div>
          <div className="rounded bg-white/5 px-1.5 py-0.5 text-center">
            <div className="text-[7px] uppercase text-slate-400">Fren.</div>
            <div
              className={`font-semibold ${
                aero.estHighSpeedBrakeExtendM >= 0.5 ? "text-rose-300" : "text-slate-400"
              }`}
            >
              +{aero.estHighSpeedBrakeExtendM.toFixed(1)}m
            </div>
          </div>
        </div>

        {lastImpact && (
          <div className="mt-1 truncate text-[8px] text-amber-200/90" title={lastImpact.summary}>
            Golpe: V{lastImpact.lapNumber} · {Math.round(lastImpact.lapDistanceM)}m (
            {lastImpact.directionLabel})
          </div>
        )}
      </div>
    </div>
  );
}
