import React, { useEffect, useMemo, useRef, useState } from "react";
import type { NormalizedLapSample } from "../../../shared/types/telemetry";

interface LapTraceChartProps {
  samplesA: NormalizedLapSample[];
  samplesB: NormalizedLapSample[];
  deltaTraceSec: number[];
  labelA: string;
  labelB: string;
  trackLengthM: number;
}

const CHANNEL_H = 112;
const LABEL_PAD_L = 56;
const PAD_R = 14;
const PAD_T = 18;
const PAD_B = 18;

export function LapTraceChart({
  samplesA,
  samplesB,
  deltaTraceSec,
  labelA,
  labelB,
  trackLengthM,
}: LapTraceChartProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [width, setWidth] = useState(900);
  const [zoomRange, setZoomRange] = useState<[number, number]>([0, trackLengthM]);
  const [hoverDist, setHoverDist] = useState<number | null>(null);
  const dragStartDistRef = useRef<number | null>(null);

  useEffect(() => {
    setZoomRange([0, trackLengthM]);
  }, [trackLengthM, samplesA, samplesB]);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      for (const e of entries) {
        if (e.contentRect.width > 200) {
          setWidth(Math.floor(e.contentRect.width));
        }
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const totalH = CHANNEL_H * 5;
  const [minD, maxD] = zoomRange;
  const spanD = Math.max(10, maxD - minD);
  const plotW = Math.max(100, width - LABEL_PAD_L - PAD_R);

  const distToX = (d: number) => LABEL_PAD_L + ((d - minD) / spanD) * plotW;
  const xToDist = (x: number) => minD + ((x - LABEL_PAD_L) / plotW) * spanD;

  const hoverSample = useMemo(() => {
    if (hoverDist === null || samplesA.length === 0) return null;
    const idx = Math.max(
      0,
      Math.min(
        Math.min(samplesA.length, samplesB.length) - 1,
        Math.round(hoverDist / 5.0)
      )
    );
    return {
      idx,
      a: samplesA[idx],
      b: samplesB[idx],
      delta: deltaTraceSec[idx] ?? 0,
    };
  }, [hoverDist, samplesA, samplesB, deltaTraceSec]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(totalH * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    ctx.fillStyle = "#090D16";
    ctx.fillRect(0, 0, width, totalH);

    const drawChannelFrame = (
      chIdx: number,
      title: string,
      minY: number,
      maxY: number,
      unit: string
    ) => {
      const top = chIdx * CHANNEL_H;
      const innerTop = top + PAD_T;
      const innerH = CHANNEL_H - PAD_T - PAD_B;

      // Subtle alternating background
      ctx.fillStyle = chIdx % 2 === 0 ? "rgba(15, 23, 42, 0.55)" : "rgba(15, 23, 42, 0.30)";
      ctx.fillRect(LABEL_PAD_L, innerTop, plotW, innerH);

      // Horizontal border & grid
      ctx.strokeStyle = "rgba(148, 163, 184, 0.14)";
      ctx.lineWidth = 1;
      for (const f of [0, 0.5, 1]) {
        const y = Math.round(innerTop + f * innerH) + 0.5;
        ctx.beginPath();
        ctx.moveTo(LABEL_PAD_L, y);
        ctx.lineTo(LABEL_PAD_L + plotW, y);
        ctx.stroke();
      }

      // Labels
      ctx.fillStyle = "#CBD5E1";
      ctx.font = "600 10px Inter, sans-serif";
      ctx.fillText(title, LABEL_PAD_L + 6, top + 12);

      ctx.fillStyle = "#64748B";
      ctx.font = "10px Inter, sans-serif";
      ctx.fillText(`${maxY.toFixed(unit === "s" ? 2 : 0)}${unit}`, 6, innerTop + 8);
      ctx.fillText(`${minY.toFixed(unit === "s" ? 2 : 0)}${unit}`, 6, innerTop + innerH);

      return { innerTop, innerH };
    };

    const drawSeries = (
      innerTop: number,
      innerH: number,
      minY: number,
      maxY: number,
      xs: NormalizedLapSample[],
      valFn: (s: NormalizedLapSample, i: number) => number,
      color: string,
      dashed = false,
      lineWidth = 1.6
    ) => {
      const spanY = Math.max(1e-5, maxY - minY);
      ctx.save();
      ctx.beginPath();
      ctx.rect(LABEL_PAD_L, innerTop, plotW, innerH);
      ctx.clip();
      ctx.strokeStyle = color;
      ctx.lineWidth = lineWidth;
      ctx.setLineDash(dashed ? [4, 3] : []);
      ctx.beginPath();
      let started = false;
      for (let i = 0; i < xs.length; i++) {
        const d = xs[i].distM;
        if (d < minD - 10 || d > maxD + 10) continue;
        const x = distToX(d);
        const y = innerTop + innerH - ((valFn(xs[i], i) - minY) / spanY) * innerH;
        if (!started) {
          ctx.moveTo(x, y);
          started = true;
        } else {
          ctx.lineTo(x, y);
        }
      }
      if (started) ctx.stroke();
      ctx.restore();
    };

    // Channel 1: Time Delta (s)
    const maxAbsDelta = Math.max(
      0.5,
      deltaTraceSec.reduce((acc, d) => Math.max(acc, Math.abs(d)), 0) * 1.15
    );
    const ch0 = drawChannelFrame(0, "1. Delta Temporal (B − A)", -maxAbsDelta, maxAbsDelta, "s");
    // Zero reference line
    ctx.strokeStyle = "rgba(255,255,255,0.28)";
    ctx.beginPath();
    ctx.moveTo(LABEL_PAD_L, ch0.innerTop + ch0.innerH * 0.5);
    ctx.lineTo(LABEL_PAD_L + plotW, ch0.innerTop + ch0.innerH * 0.5);
    ctx.stroke();
    const minLen = Math.min(samplesA.length, deltaTraceSec.length);
    drawSeries(
      ch0.innerTop,
      ch0.innerH,
      -maxAbsDelta,
      maxAbsDelta,
      samplesA.slice(0, minLen),
      (_, i) => deltaTraceSec[i] ?? 0,
      "#FACC15",
      false,
      1.8
    );

    // Channel 2: Speed (km/h)
    const maxSpd = Math.max(
      240,
      ...samplesA.map((s) => s.speedKmh),
      ...samplesB.map((s) => s.speedKmh)
    );
    const ch1 = drawChannelFrame(1, "2. Velocidad (km/h)", 0, Math.ceil(maxSpd / 20) * 20, "");
    drawSeries(ch1.innerTop, ch1.innerH, 0, Math.ceil(maxSpd / 20) * 20, samplesA, (s) => s.speedKmh, "#38BDF8");
    drawSeries(ch1.innerTop, ch1.innerH, 0, Math.ceil(maxSpd / 20) * 20, samplesB, (s) => s.speedKmh, "#FB923C", true);

    // Channel 3: Throttle & Brake (%)
    const ch2 = drawChannelFrame(2, "3. Pedales (Acelerador / Freno %)", 0, 100, "%");
    drawSeries(ch2.innerTop, ch2.innerH, 0, 100, samplesA, (s) => s.throttlePct, "#22C55E", false, 1.3);
    drawSeries(ch2.innerTop, ch2.innerH, 0, 100, samplesB, (s) => s.throttlePct, "#86EFAC", true, 1.3);
    drawSeries(ch2.innerTop, ch2.innerH, 0, 100, samplesA, (s) => s.brakePct, "#EF4444", false, 1.3);
    drawSeries(ch2.innerTop, ch2.innerH, 0, 100, samplesB, (s) => s.brakePct, "#FCA5A5", true, 1.3);

    // Channel 4: Gear & RPM
    const ch3 = drawChannelFrame(3, "4. Marcha (0-6) y RPM (A sólida / B punteada)", 0, 7, "G");
    drawSeries(ch3.innerTop, ch3.innerH, 0, 7, samplesA, (s) => s.gear, "#38BDF8", false, 1.5);
    drawSeries(ch3.innerTop, ch3.innerH, 0, 7, samplesB, (s) => s.gear, "#FB923C", true, 1.5);
    drawSeries(ch3.innerTop, ch3.innerH, 0, 9000, samplesA, (s) => s.rpm, "#A855F7", false, 1.0);

    // Channel 5: Thermal Balance & Tyre Wear
    const ch4 = drawChannelFrame(4, "5. Temp. Neumáticos Prom. (°C) y Desgaste FL (%)", 40, 115, "°C");
    const avgTemp = (s: NormalizedLapSample) =>
      (s.tyreTempFlC + s.tyreTempFrC + s.tyreTempRlC + s.tyreTempRrC) * 0.25;
    drawSeries(ch4.innerTop, ch4.innerH, 40, 115, samplesA, avgTemp, "#38BDF8", false, 1.5);
    drawSeries(ch4.innerTop, ch4.innerH, 40, 115, samplesB, avgTemp, "#FB923C", true, 1.5);
    drawSeries(ch4.innerTop, ch4.innerH, 40, 115, samplesA, (s) => s.tyreWearFlPct, "#22C55E", false, 1.0);

    // Distance axis ticks at bottom
    ctx.fillStyle = "#64748B";
    ctx.font = "10px Inter, sans-serif";
    for (let t = 0; t <= 6; t++) {
      const d = minD + (t / 6) * spanD;
      const x = distToX(d);
      ctx.fillText(`${Math.round(d)}m`, Math.min(width - 42, Math.max(LABEL_PAD_L, x - 12)), totalH - 4);
    }

    // Synchronized crosshair
    if (hoverDist !== null && hoverDist >= minD && hoverDist <= maxD) {
      const x = distToX(hoverDist);
      ctx.strokeStyle = "rgba(255, 255, 255, 0.55)";
      ctx.lineWidth = 1;
      ctx.setLineDash([3, 3]);
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, totalH);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }, [width, totalH, samplesA, samplesB, deltaTraceSec, minD, maxD, spanD, hoverDist, plotW]);

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const x = e.clientX - rect.left;
    if (x < LABEL_PAD_L || x > LABEL_PAD_L + plotW) {
      setHoverDist(null);
      return;
    }
    setHoverDist(Math.max(minD, Math.min(maxD, xToDist(x))));
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const x = e.clientX - rect.left;
    if (x >= LABEL_PAD_L && x <= LABEL_PAD_L + plotW) {
      dragStartDistRef.current = xToDist(x);
    }
  };

  const handleMouseUp = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (dragStartDistRef.current === null) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const endDist = xToDist(e.clientX - rect.left);
    const startDist = dragStartDistRef.current;
    dragStartDistRef.current = null;
    if (Math.abs(endDist - startDist) >= 40) {
      const lo = Math.max(0, Math.min(startDist, endDist));
      const hi = Math.min(trackLengthM, Math.max(startDist, endDist));
      setZoomRange([lo, hi]);
    }
  };

  return (
    <div ref={containerRef} className="space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <div className="flex items-center gap-3">
          <span className="flex items-center gap-1.5 text-sky-300">
            <span className="inline-block h-0.5 w-4 bg-sky-400" /> A: {labelA}
          </span>
          <span className="flex items-center gap-1.5 text-orange-300">
            <span className="inline-block h-0.5 w-4 border-t border-dashed border-orange-400" /> B:{" "}
            {labelB}
          </span>
          <span className="text-slate-500">
            (Arrastra sobre el gráfico para zoom · Rango: {Math.round(minD)}–{Math.round(maxD)} m)
          </span>
        </div>
        {(minD > 1 || maxD < trackLengthM - 1) && (
          <button
            type="button"
            onClick={() => setZoomRange([0, trackLengthM])}
            className="rounded border border-slate-700 bg-slate-800 px-2 py-0.5 text-[11px] hover:bg-slate-700"
          >
            Reset Zoom
          </button>
        )}
      </div>

      {/* Live synchronized cursor readout */}
      <div className="flex flex-wrap items-center gap-4 rounded border border-slate-800 bg-slate-900/80 px-3 py-1.5 text-[11px] text-slate-300 tabular-nums">
        {hoverSample ? (
          <>
            <strong className="text-white">{Math.round(hoverSample.a.distM)} m</strong>
            <span className={hoverSample.delta <= 0 ? "text-emerald-300" : "text-rose-300"}>
              Δ {hoverSample.delta >= 0 ? "+" : ""}
              {hoverSample.delta.toFixed(3)}s
            </span>
            <span>
              V: <span className="text-sky-300">{hoverSample.a.speedKmh.toFixed(1)}</span> /{" "}
              <span className="text-orange-300">{hoverSample.b.speedKmh.toFixed(1)}</span> km/h
            </span>
            <span>
              THR: <span className="text-emerald-300">{hoverSample.a.throttlePct.toFixed(0)}%</span> /{" "}
              {hoverSample.b.throttlePct.toFixed(0)}%
            </span>
            <span>
              BRK: <span className="text-rose-300">{hoverSample.a.brakePct.toFixed(0)}%</span> /{" "}
              {hoverSample.b.brakePct.toFixed(0)}%
            </span>
            <span>
              G: {hoverSample.a.gear}/{hoverSample.b.gear} · {Math.round(hoverSample.a.rpm)} RPM
            </span>
          </>
        ) : (
          <span className="text-slate-500">
            Pasa el mouse sobre los canales para ver valores exactos sincronizados por distancia.
          </span>
        )}
      </div>

      <canvas
        ref={canvasRef}
        style={{ width: `${width}px`, height: `${totalH}px` }}
        onMouseMove={handleMouseMove}
        onMouseLeave={() => setHoverDist(null)}
        onMouseDown={handleMouseDown}
        onMouseUp={handleMouseUp}
        className="cursor-crosshair rounded border border-slate-800"
      />
    </div>
  );
}
