import type {
  DamageDiagnosticSnapshot,
  DamageSeverity,
} from "../../../shared/types/telemetry";

interface DamageDiagnosticCardProps {
  diag: DamageDiagnosticSnapshot | null;
}

const CORNER_NAMES = ["FL (Del. Izq)", "FR (Del. Der)", "RL (Tras. Izq)", "RR (Tras. Der)"];

function severityBadge(sev: DamageSeverity): { label: string; className: string } {
  switch (sev) {
    case "SEVERE":
      return {
        label: "CRÍTICO",
        className: "border-rose-500/50 bg-rose-500/20 text-rose-300",
      };
    case "MODERATE":
      return {
        label: "MODERADO",
        className: "border-orange-500/50 bg-orange-500/20 text-orange-300",
      };
    case "LIGHT":
      return {
        label: "LEVE",
        className: "border-amber-500/50 bg-amber-500/20 text-amber-300",
      };
    default:
      return {
        label: "ÓPTIMO",
        className: "border-emerald-500/40 bg-emerald-500/15 text-emerald-300",
      };
  }
}

export function DamageDiagnosticCard({ diag }: DamageDiagnosticCardProps) {
  if (!diag) {
    return (
      <section className="rounded border border-slate-800 bg-slate-900/70 p-4 text-xs text-slate-400">
        <h2 className="mb-1 text-sm font-medium text-slate-200">
          Daños &amp; Control de Aerodinámica
        </h2>
        Sin datos de telemetría activos todavía. Inicia RaceRoom o el Mock 60 Hz para monitorear
        aerodinámica, suspensión, motor y transmisión.
      </section>
    );
  }

  const aero = diag.aeroControl;
  const subsystems = [
    { key: "aero", label: "Aerodinámica", data: diag.aero },
    { key: "susp", label: "Suspensión", data: diag.suspension },
    { key: "eng", label: "Motor", data: diag.engine },
    { key: "trans", label: "Transmisión", data: diag.transmission },
  ];
  const overall = severityBadge(diag.overallSeverity);

  return (
    <section className="rr-card overflow-hidden">
      <div className="rr-card-header">
        <div>
          <h2 className="rr-section-title">
            Daños &amp; Control de Aerodinámica
          </h2>
          <p className="text-[11px] text-[#9298a5]">{diag.primarySummary}</p>
        </div>
        <div className="flex items-center gap-2 text-xs">
          {diag.repairRecommended && (
            <span className="inline-flex -skew-x-[12deg] border border-[#e1251b] bg-[#e1251b]/20 px-2 py-0.5 text-[10px] font-extrabold uppercase text-rose-200">
              <span className="skew-x-[12deg]">Recomendado boxes</span>
            </span>
          )}
          <span className={`inline-flex -skew-x-[12deg] border px-2 py-0.5 text-[10px] font-extrabold ${overall.className}`}>
            <span className="skew-x-[12deg]">{overall.label}</span>
          </span>
        </div>
      </div>
      <div className="space-y-4 p-4">

      {/* 4 Subsystem Health Cards */}
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4 text-xs">
        {subsystems.map(({ key, label, data }) => {
          const badge = severityBadge(data.severity);
          return (
            <div key={key} className="rounded border border-slate-800 bg-slate-950/60 p-3">
              <div className="flex items-center justify-between">
                <span className="text-[10px] uppercase tracking-wider text-slate-400">
                  {label}
                </span>
                <span className={`rounded border px-1 py-0 text-[9px] font-semibold ${badge.className}`}>
                  {data.available ? badge.label : "N/A"}
                </span>
              </div>
              <div className="mt-1.5 text-xl font-bold tabular-nums text-slate-100">
                {data.available ? `${data.damagePct.toFixed(1)}%` : "--"}
                <span className="ml-1 text-[10px] font-normal text-slate-400">daño</span>
              </div>
              <div className="mt-1 h-1.5 w-full overflow-hidden rounded bg-slate-800">
                <div
                  className="h-full transition-all"
                  style={{
                    width: `${data.available ? Math.max(data.damagePct, 0) : 0}%`,
                    backgroundColor:
                      data.severity === "SEVERE"
                        ? "#EF4444"
                        : data.severity === "MODERATE"
                          ? "#F97316"
                          : data.severity === "LIGHT"
                            ? "#EAB308"
                            : "#22C55E",
                  }}
                />
              </div>
            </div>
          );
        })}
      </div>

      <div className="grid gap-4 lg:grid-cols-2 text-xs">
        {/* Aerodynamic Control Detail */}
        <div className="rounded border border-slate-800 bg-slate-950/60 p-3.5 space-y-2.5">
          <div className="flex items-center justify-between">
            <span className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              Control de Aerodinámica (Dónde y Cuánto Afecta)
            </span>
            <span className="tabular-nums text-cyan-300 font-semibold">
              {aero.currentDownforceN !== null
                ? `${(aero.currentDownforceN / 1000).toFixed(2)} kN`
                : "-- kN"}
            </span>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-slate-800/80 bg-slate-900/70 px-3 py-2">
            <div>
              <div className="text-[10px] text-slate-400">Zona afectada</div>
              <div className="font-semibold text-slate-100">{aero.zoneLabel}</div>
            </div>
            <div className="text-right">
              <div className="text-[10px] text-slate-400">Efecto en manejo</div>
              <div className="font-semibold text-amber-300">{aero.tendencyLabel}</div>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-2 tabular-nums">
            <div className="rounded border border-slate-800/70 bg-slate-900/50 p-2">
              <div className="text-[10px] text-slate-400">Pérdida carga Del. / Tras.</div>
              <div className="mt-0.5 font-semibold text-slate-100">
                -{aero.frontLossPct.toFixed(0)}% / -{aero.rearLossPct.toFixed(0)}%
              </div>
            </div>
            <div className="rounded border border-slate-800/70 bg-slate-900/50 p-2">
              <div className="text-[10px] text-slate-400">Desvío balance aero</div>
              <div className="mt-0.5 font-semibold text-slate-100">
                {aero.aeroBalanceShiftPct >= 0 ? "+" : ""}
                {aero.aeroBalanceShiftPct.toFixed(1)}% Del.
              </div>
            </div>
            <div className="rounded border border-slate-800/70 bg-slate-900/50 p-2">
              <div className="text-[10px] text-slate-400">Pérdida punta en recta</div>
              <div className="mt-0.5 font-semibold text-amber-300">
                -{aero.estTopSpeedLossKmh.toFixed(1)} km/h
              </div>
            </div>
            <div className="rounded border border-slate-800/70 bg-slate-900/50 p-2">
              <div className="text-[10px] text-slate-400">Curva rápida / Frenada</div>
              <div className="mt-0.5 font-semibold text-rose-300">
                -{aero.estFastCornerLossKmh.toFixed(1)} km/h · +{aero.estHighSpeedBrakeExtendM.toFixed(1)} m
              </div>
            </div>
          </div>
        </div>

        {/* Suspension corners & Impact History */}
        <div className="rounded border border-slate-800 bg-slate-950/60 p-3.5 space-y-2.5">
          <div className="flex items-center justify-between">
            <span className="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              Suspensión y Geometría por Esquina
            </span>
            <span className="tabular-nums text-[11px] text-amber-300">
              Volante en recta: {diag.steeringPullDeg >= 0 ? "+" : ""}
              {diag.steeringPullDeg.toFixed(1)}°
            </span>
          </div>

          <div className="grid grid-cols-2 gap-2 tabular-nums">
            {diag.corners.map((c, idx) => {
              const badge = severityBadge(c.severity);
              return (
                <div
                  key={CORNER_NAMES[idx]}
                  className="rounded border border-slate-800/70 bg-slate-900/50 p-2"
                >
                  <div className="flex items-center justify-between">
                    <span className="font-medium text-slate-200">{CORNER_NAMES[idx]}</span>
                    <span className={`rounded border px-1 text-[9px] font-semibold ${badge.className}`}>
                      {c.badge}
                    </span>
                  </div>
                  <div className="mt-1 text-[10px] text-slate-400">
                    ΔAltura {c.rideHeightDeltaMm >= 0 ? "+" : ""}
                    {c.rideHeightDeltaMm.toFixed(1)} mm · ΔCaída{" "}
                    {c.camberDeltaDeg >= 0 ? "+" : ""}
                    {c.camberDeltaDeg.toFixed(2)}°
                  </div>
                </div>
              );
            })}
          </div>

          <div className="border-t border-slate-800 pt-2">
            <div className="mb-1 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              Últimos impactos en pista
            </div>
            {diag.recentImpacts.length === 0 ? (
              <p className="text-[11px] text-slate-500">Sin impactos registrados en esta sesión.</p>
            ) : (
              <ul className="space-y-1 text-[11px] text-slate-300">
                {diag.recentImpacts.map((ev, idx) => (
                  <li key={`${ev.lapNumber}-${ev.lapDistanceM}-${idx}`} className="tabular-nums">
                    {ev.summary}
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      </div>
      </div>
    </section>
  );
}
