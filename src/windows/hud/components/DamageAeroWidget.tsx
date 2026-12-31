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
      <span className="w-8 font-extrabold italic text-slate-300">{label}</span>
      <div className="h-[5px] flex-1 overflow-hidden rounded-[1px] bg-white/10">
        <div
          className="h-full transition-all duration-100"
          style={{
            width: `${Math.max(pct, available && pct > 0 ? 4 : 0)}%`,
            backgroundColor: color,
            boxShadow: pct >= 10 ? `0 0 8px ${color}88` : "none",
          }}
        />
      </div>
      <span className="w-7 text-right font-extrabold tabular-nums" style={{ color }}>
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
    <div className="cmrt-panel w-[252px] overflow-hidden text-white select-none">
      {/* Header strip */}
      <div className="flex items-center justify-between border-b border-white/10 px-2.5 py-1">
        <span className="ti-header">Damage · Aero</span>
        {diag.repairRecommended ? (
          <span className="inline-flex -skew-x-[14deg] rounded-[2px] bg-[#ef4444] px-1.5 py-0.5 text-[7.5px] font-extrabold leading-none text-white shadow-[0_0_8px_rgba(239,68,68,0.6)]">
            <span className="skew-x-[14deg]">BOX</span>
          </span>
        ) : (
          <span
            className="text-[8.5px] font-extrabold italic tabular-nums"
            style={{ color: severityColor(diag.overallSeverity) }}
          >
            {diag.totalMaxDamagePct < 2 ? "OK" : `${Math.round(diag.totalMaxDamagePct)}% MAX`}
          </span>
        )}
      </div>

      {/* Top row: chassis SVG + 4 subsystem bars */}
      <div className="flex items-center gap-2.5 px-2.5 py-2">
        <svg viewBox="0 0 60 100" className="h-[88px] w-[54px] shrink-0">
          <rect
            x="10"
            y="4"
            width="40"
            height="7"
            rx="2"
            fill={frontWingColor}
            fillOpacity="0.92"
          />
          <path
            d="M18 14 C18 11, 42 11, 42 14 L44 82 C44 86, 16 86, 16 82 Z"
            fill="#070a0f"
            stroke={bodyColor}
            strokeWidth="2"
          />
          <rect
            x="24"
            y="24"
            width="12"
            height="18"
            rx="2"
            fill={engineColor}
            fillOpacity="0.80"
          />
          <rect
            x="25"
            y="60"
            width="10"
            height="16"
            rx="2"
            fill={transColor}
            fillOpacity="0.80"
          />
          <rect
            x="9"
            y="88"
            width="42"
            height="7"
            rx="2"
            fill={rearWingColor}
            fillOpacity="0.92"
          />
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
            <div className="pt-0.5 text-[8.5px] font-bold tabular-nums text-amber-300">
              Volante {diag.steeringPullDeg > 0 ? "+" : ""}
              {diag.steeringPullDeg.toFixed(1)}° recta
            </div>
          )}
        </div>
      </div>

      {/* Aero control footer strip */}
      <div className="border-t border-white/10 bg-black/45 px-2.5 py-1.5 text-[9.5px]">
        <div className="flex items-center justify-between">
          <span className="font-extrabold italic text-slate-100">{aero.zoneLabel}</span>
          <span className="font-bold tabular-nums text-[#38bdf8]">
            {aero.currentDownforceN !== null
              ? `${(aero.currentDownforceN / 1000).toFixed(2)} kN`
              : "-- kN"}
          </span>
        </div>

        <div className="mt-0.5 text-[8.5px] font-medium text-slate-300">{aero.tendencyLabel}</div>

        <div className="mt-1.5 grid grid-cols-3 gap-1 text-[9px] tabular-nums">
          <div className="rounded-[3px] border border-white/[0.06] bg-white/[0.04] px-1.5 py-0.5 text-center">
            <div className="text-[7px] font-bold italic uppercase text-slate-400">Carga</div>
            <div
              className="font-extrabold"
              style={{
                color: aero.downforceLossPct >= 2 ? lossToColor(aero.downforceLossPct) : "#94A3B8",
              }}
            >
              -{aero.downforceLossPct.toFixed(0)}%
            </div>
          </div>
          <div className="rounded-[3px] border border-white/[0.06] bg-white/[0.04] px-1.5 py-0.5 text-center">
            <div className="text-[7px] font-bold italic uppercase text-slate-400">Punta</div>
            <div
              className={`font-extrabold ${
                aero.estTopSpeedLossKmh >= 0.5 ? "text-amber-300" : "text-slate-400"
              }`}
            >
              -{aero.estTopSpeedLossKmh.toFixed(1)}
            </div>
          </div>
          <div className="rounded-[3px] border border-white/[0.06] bg-white/[0.04] px-1.5 py-0.5 text-center">
            <div className="text-[7px] font-bold italic uppercase text-slate-400">Fren.</div>
            <div
              className={`font-extrabold ${
                aero.estHighSpeedBrakeExtendM >= 0.5 ? "text-rose-300" : "text-slate-400"
              }`}
            >
              +{aero.estHighSpeedBrakeExtendM.toFixed(1)}m
            </div>
          </div>
        </div>

        {lastImpact && (
          <div className="mt-1 truncate text-[8px] font-semibold text-amber-200/90" title={lastImpact.summary}>
            Golpe: V{lastImpact.lapNumber} · {Math.round(lastImpact.lapDistanceM)}m (
            {lastImpact.directionLabel})
          </div>
        )}
      </div>
    </div>
  );
}
