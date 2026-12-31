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

const CANVAS_W = 190;
const CANVAS_H = 120;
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
            color: string
          ) => {
            if (pts.length < 2) return;
            ctx.strokeStyle = color;
            ctx.lineWidth = 2;
            ctx.beginPath();
            let started = false;
            for (let i = 0; i < pts.length; i++) {
              const p = pts[i];
              const age = now - p.tsMs;
              if (age > HISTORY_MS) continue;
              const x = CANVAS_W - (age / HISTORY_MS) * CANVAS_W;
              const val = Math.max(0, Math.min(100, selector(p)));
              const y = CANVAS_H - (val / 100) * (CANVAS_H - 4) - 2;
              if (!started) {
                ctx.moveTo(x, y);
                started = true;
              } else {
                ctx.lineTo(x, y);
              }
            }
            if (started) ctx.stroke();
          };

          drawCurve((p) => p.clutchPct, "#3B82F6");
          drawCurve((p) => p.brakePct, "#EF4444");
          drawCurve((p) => p.throttlePct, "#22C55E");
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
    <div className="cmrt-panel p-2.5 text-white select-none">
      <div className="flex items-end gap-2">
        <canvas
          ref={canvasRef}
          style={{ width: `${CANVAS_W}px`, height: `${CANVAS_H}px` }}
          className="rounded-sm bg-black/30"
        />

        {/* Three vertical bars: 12px x 120px (Section 6.3 Widget 1) */}
        <div className="flex items-end gap-1.5">
          {[
            { label: "C", value: clutchPct, color: "#3B82F6" },
            { label: "B", value: brakePct, color: "#EF4444" },
            { label: "T", value: throttlePct, color: "#22C55E" },
          ].map((bar) => (
            <div key={bar.label} className="flex flex-col items-center gap-1">
              <div
                className="relative overflow-hidden rounded-[2px] bg-white/10"
                style={{ width: "12px", height: "120px" }}
              >
                <div
                  className="absolute bottom-0 left-0 right-0 transition-[height] duration-[16ms] ease-linear"
                  style={{
                    height: `${Math.max(0, Math.min(100, bar.value))}%`,
                    backgroundColor: bar.color,
                  }}
                />
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Horizontal steering angle indicator in real degrees */}
      <div className="mt-2 flex items-center gap-2">
        <div className="relative h-2 flex-1 rounded-full bg-white/10">
          <div className="absolute left-1/2 top-0 h-2 w-px -translate-x-1/2 bg-white/40" />
          <div
            className="absolute top-1/2 h-3 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-[1px] bg-sky-400 shadow"
            style={{ left: `${steerMarkerLeftPct}%` }}
          />
        </div>
        <span className="w-11 text-right text-[11px] font-medium text-slate-200 tabular-nums">
          {steerAngleDeg >= 0 ? "+" : ""}
          {Math.round(steerAngleDeg)}°
        </span>
      </div>
    </div>
  );
}
