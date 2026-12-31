import type { SetupDiffField } from "../../../shared/types/setup";

interface SetupDiffTableProps {
  setupATag: string;
  setupBTag: string;
  diffs: SetupDiffField[];
}

export function SetupDiffTable({ setupATag, setupBTag, diffs }: SetupDiffTableProps) {
  if (diffs.length === 0) {
    return (
      <p className="rounded border border-slate-800 bg-slate-950/60 px-3 py-2 text-xs text-slate-400">
        No hay diferencias mecánicas entre <strong>{setupATag}</strong> y{" "}
        <strong>{setupBTag}</strong>.
      </p>
    );
  }

  return (
    <div className="overflow-x-auto rounded border border-slate-800">
      <table className="w-full text-left text-xs">
        <thead className="border-b border-slate-800 bg-slate-900/90 text-slate-400">
          <tr>
            <th className="px-2.5 py-1.5">Componente</th>
            <th className="px-2.5 py-1.5">Parámetro</th>
            <th className="px-2.5 py-1.5 text-right">{setupATag}</th>
            <th className="px-2.5 py-1.5 text-right">{setupBTag}</th>
            <th className="px-2.5 py-1.5 text-right">Delta</th>
          </tr>
        </thead>
        <tbody>
          {diffs.map((d) => {
            const numA = typeof d.valueA === "number" ? d.valueA : Number.NaN;
            const numB = typeof d.valueB === "number" ? d.valueB : Number.NaN;
            const hasNumericDelta = Number.isFinite(numA) && Number.isFinite(numB);
            const delta = hasNumericDelta ? numB - numA : 0;
            const deltaClass =
              delta > 0
                ? "text-emerald-300"
                : delta < 0
                  ? "text-rose-300"
                  : "text-slate-400";

            return (
              <tr
                key={`${d.component}.${d.parameter}`}
                className="border-b border-slate-800/60 hover:bg-slate-800/30"
              >
                <td className="px-2.5 py-1.5 capitalize text-slate-400">{d.component}</td>
                <td className="px-2.5 py-1.5 font-mono text-[11px] text-slate-200">
                  {d.parameter}
                </td>
                <td className="px-2.5 py-1.5 text-right text-slate-300 tabular-nums">
                  {String(d.valueA)}
                </td>
                <td className="px-2.5 py-1.5 text-right font-medium text-white tabular-nums">
                  {String(d.valueB)}
                </td>
                <td className={`px-2.5 py-1.5 text-right font-medium tabular-nums ${deltaClass}`}>
                  {hasNumericDelta
                    ? `${delta >= 0 ? "+" : ""}${delta.toFixed(2).replace(/\.00$/, "")} ${d.unit}`
                    : d.unit}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
