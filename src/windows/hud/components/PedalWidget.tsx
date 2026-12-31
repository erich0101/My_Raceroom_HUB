import { useEffect, useRef, type MutableRefObject } from "react";
import type { PedalHistoryPoint } from "../../../shared/types/hud";

interface PedalWidgetProps {
  throttlePct: number;
  brakePct: number;
  clutchPct: number;
  steerAngleDeg: number;
  steerWheelRangeDeg: number;
  historyRef: MutableRefObject<PedalHistoryPoint[]>;
}

const CANVAS_W = 196;
const CANVAS_H = 112;
const HISTORY_MS = 2000;

export function PedalWidget({
  throttlePct,
  brakePct,
  clutchPct,
  steerAngleDeg,
  steerWheelRangeDeg,
  historyRef,
}: PedalWidgetProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    let rafId = 0;

    const render = () => {
      const canvas = canvasRef.current;
      if (canvas) {
        const ctx = canvas.getContext("2d");
        if (ctx) {
          const dpr = window.devicePixelRatio || 1;
          const targetW = Math.round(CANVAS_W * dpr);
          const targetH = Math.round(CANVAS_H * dpr);
          if (canvas.width !== targetW || canvas.height !== targetH) {
            canvas.width = targetW;
            canvas.height = targetH;
          }

          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          ctx.clearRect(0, 0, CANVAS_W, CANVAS_H);

          // Subtle horizontal reference grid
          ctx.strokeStyle = "rgba(255, 255, 255, 0.06)";
          ctx.lineWidth = 1;
          for (const frac of [0.25, 0.5, 0.75]) {
            const y = Math.round(CANVAS_H * frac) + 0.5;
            ctx.beginPath();
            ctx.moveTo(0, y);
            ctx.lineTo(CANVAS_W, y);
            ctx.stroke();
          }

          const now = performance.now();
          const pts = historyRef.current;

          const drawCurve = (
            selector: (p: PedalHistoryPoint) => number,
            color: string,
            fillAlpha: string
          ) => {
            if (pts.length < 2) return;
            ctx.strokeStyle = color;
            ctx.lineWidth = 2;
            ctx.beginPath();
            let started = false;
            let firstX = 0;
            let lastX = 0;
            for (let i = 0; i < pts.length; i++) {
              const p = pts[i];
              const age = now - p.tsMs;
              if (age > HISTORY_MS) continue;
              const x = CANVAS_W - (age / HISTORY_MS) * CANVAS_W;
              const val = Math.max(0, Math.min(100, selector(p)));
              const y = CANVAS_H - (val / 100) * (CANVAS_H - 6) - 3;
              if (!started) {
                ctx.moveTo(x, y);
                firstX = x;
                started = true;
              } else {
                ctx.lineTo(x, y);
              }
              lastX = x;
            }
            if (started) {
              ctx.stroke();
              ctx.lineTo(lastX, CANVAS_H);
              ctx.lineTo(firstX, CANVAS_H);
              ctx.closePath();
              ctx.fillStyle = fillAlpha;
              ctx.fill();
            }
          };

          drawCurve((p) => p.clutchPct, "#38BDF8", "rgba(56, 189, 248, 0.10)");
          drawCurve((p) => p.brakePct, "#EF4444", "rgba(239, 68, 68, 0.14)");
          drawCurve((p) => p.throttlePct, "#22C55E", "rgba(34, 197, 94, 0.14)");
        }
      }
      rafId = window.requestAnimationFrame(render);
    };

    rafId = window.requestAnimationFrame(render);
    return () => window.cancelAnimationFrame(rafId);
  }, [historyRef]);

  const halfRange = Math.max(90, steerWheelRangeDeg * 0.5);
  const steerFraction = Math.max(-1, Math.min(1, steerAngleDeg / halfRange));
  const steerMarkerLeftPct = 50 + steerFraction * 50;

  return (
    <div className="cmrt-panel overflow-hidden text-white select-none">
      {/* Header strip */}
      <div className="flex items-center justify-between border-b border-white/10 px-2.5 py-1">
        <span className="ti-header">Inputs · Trace</span>
        <div className="flex items-center gap-2 text-[8.5px] font-bold tabular-nums">
          <span className="text-[#38bdf8]">C {Math.round(clutchPct)}</span>
          <span className="text-[#f87171]">B {Math.round(brakePct)}</span>
          <span className="text-[#22c55e]">T {Math.round(throttlePct)}</span>
        </div>
      </div>

      <div className="flex items-end gap-2 p-2.5 pb-2">
        <canvas
          ref={canvasRef}
          style={{ width: `${CANVAS_W}px`, height: `${CANVAS_H}px` }}
          className="rounded-[4px] border border-white/[0.06] bg-black/45"
        />

        {/* Vertical telemetry bars */}
        <div className="flex items-end gap-1.5">
          {[
            { label: "C", value: clutchPct, color: "#38BDF8", grad: "linear-gradient(180deg, #38bdf8, #0284c7)" },
            { label: "B", value: brakePct, color: "#EF4444", grad: "linear-gradient(180deg, #f87171, #dc2626)" },
            { label: "T", value: throttlePct, color: "#22C55E", grad: "linear-gradient(180deg, #4ade80, #16a34a)" },
          ].map((bar) => {
            const hPct = Math.max(0, Math.min(100, bar.value));
            return (
              <div key={bar.label} className="flex flex-col items-center gap-1">
                <div
                  className="relative overflow-hidden rounded-[2px] border border-white/[0.08] bg-white/[0.06]"
                  style={{ width: "12px", height: `${CANVAS_H}px` }}
                >
                  <div
                    className="absolute bottom-0 left-0 right-0 transition-[height] duration-[16ms] ease-linear"
                    style={{
                      height: `${hPct}%`,
                      background: bar.grad,
                      boxShadow: hPct > 4 ? `0 0 8px ${bar.color}66` : "none",
                    }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Footer Steering Angle Indicator */}
      <div className="flex items-center gap-2 border-t border-white/10 bg-black/45 px-2.5 py-1.5">
        <span className="ti-header">Steer</span>
        <div className="relative h-1.5 flex-1 rounded-full bg-white/10">
          <div className="absolute left-1/2 top-0 h-1.5 w-[2px] -translate-x-1/2 -skew-x-[18deg] bg-white/70" />
          <div
            className="absolute top-1/2 h-3 w-1.5 -translate-x-1/2 -translate-y-1/2 -skew-x-[14deg] rounded-[1px] bg-[#38bdf8] shadow-[0_0_8px_rgba(56,189,248,0.8)]"
            style={{ left: `${steerMarkerLeftPct}%` }}
          />
        </div>
        <span className="w-10 text-right text-[10px] font-bold text-slate-100 tabular-nums">
          {steerAngleDeg >= 0 ? "+" : ""}
          {Math.round(steerAngleDeg)}°
        </span>
      </div>
    </div>
  );
}
