import { useEffect, useRef, type MutableRefObject } from "react";
import type { RadarContact } from "../../../shared/types/telemetry";

export interface RadarLiveState {
  contacts: RadarContact[];
  selfWidthM: number;
  selfLengthM: number;
}

interface RadarWidgetProps {
  radarStateRef: MutableRefObject<RadarLiveState>;
  editMode: boolean;
}

const SIZE = 186;
const HALF = SIZE / 2;
const MAX_RANGE_M = 12.0;
const PX_PER_M = (HALF - 12) / MAX_RANGE_M;

const PREVIEW_CONTACTS: RadarContact[] = [
  {
    slotId: 101,
    rightM: -2.5,
    forwardM: 0.4,
    distanceM: 2.53,
    relativeYawRad: 0,
    carWidthM: 2.02,
    carLengthM: 4.63,
    classId: 1703,
  },
  {
    slotId: 102,
    rightM: 3.1,
    forwardM: 5.4,
    distanceM: 6.22,
    relativeYawRad: 0.06,
    carWidthM: 2.02,
    carLengthM: 4.63,
    classId: 2104,
  },
];

function contactColor(distM: number): { fill: string; stroke: string; arc: string } {
  if (distM < 3.0) {
    return {
      fill: "rgba(239, 68, 68, 0.90)",
      stroke: "#FCA5A5",
      arc: "rgba(239, 68, 68, 0.95)",
    };
  }
  if (distM <= 8.0) {
    return {
      fill: "rgba(234, 179, 8, 0.85)",
      stroke: "#FDE047",
      arc: "rgba(234, 179, 8, 0.80)",
    };
  }
  return {
    fill: "rgba(148, 163, 184, 0.55)",
    stroke: "#CBD5E1",
    arc: "rgba(148, 163, 184, 0.35)",
  };
}

export function RadarWidget({ radarStateRef, editMode }: RadarWidgetProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    let rafId = 0;

    const render = () => {
      const canvas = canvasRef.current;
      if (canvas) {
        const ctx = canvas.getContext("2d");
        if (ctx) {
          const dpr = window.devicePixelRatio || 1;
          const target = Math.round(SIZE * dpr);
          if (canvas.width !== target || canvas.height !== target) {
            canvas.width = target;
            canvas.height = target;
          }

          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          ctx.clearRect(0, 0, SIZE, SIZE);

          const live = radarStateRef.current;
          const contacts =
            live.contacts.length > 0
              ? live.contacts
              : editMode
                ? PREVIEW_CONTACTS
                : [];

          // Active only when an opponent is < 12 m away (or in Edit Mode)
          if (contacts.length === 0) {
            rafId = window.requestAnimationFrame(render);
            return;
          }

          // Track Impulse radial backdrop
          const grad = ctx.createRadialGradient(HALF, HALF, 8, HALF, HALF, HALF - 6);
          grad.addColorStop(0, "rgba(22, 29, 41, 0.88)");
          grad.addColorStop(0.75, "rgba(11, 15, 22, 0.84)");
          grad.addColorStop(1, "rgba(7, 10, 15, 0.65)");
          ctx.fillStyle = grad;
          ctx.beginPath();
          ctx.arc(HALF, HALF, HALF - 6, 0, Math.PI * 2);
          ctx.fill();

          // Outer subtle ring border
          ctx.strokeStyle = "rgba(255, 255, 255, 0.14)";
          ctx.lineWidth = 1.5;
          ctx.beginPath();
          ctx.arc(HALF, HALF, HALF - 6, 0, Math.PI * 2);
          ctx.stroke();

          // Range rings: 3m (red), 8m (amber), 12m (outer)
          const rings: Array<{ r: number; color: string; dashed: boolean }> = [
            { r: 3.0 * PX_PER_M, color: "rgba(239, 68, 68, 0.38)", dashed: true },
            { r: 8.0 * PX_PER_M, color: "rgba(234, 179, 8, 0.32)", dashed: true },
          ];
          for (const ring of rings) {
            ctx.strokeStyle = ring.color;
            ctx.lineWidth = 1;
            ctx.setLineDash(ring.dashed ? [3, 3] : []);
            ctx.beginPath();
            ctx.arc(HALF, HALF, ring.r, 0, Math.PI * 2);
            ctx.stroke();
          }
          ctx.setLineDash([]);

          // Crosshairs
          ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
          ctx.beginPath();
          ctx.moveTo(HALF, 12);
          ctx.lineTo(HALF, SIZE - 12);
          ctx.moveTo(12, HALF);
          ctx.lineTo(SIZE - 12, HALF);
          ctx.stroke();

          // Lateral proximity warning arcs for close cars (< 8 m)
          for (const c of contacts) {
            if (c.distanceM > 8.0) continue;
            const style = contactColor(c.distanceM);
            const angle = Math.atan2(-c.forwardM, c.rightM);
            ctx.strokeStyle = style.arc;
            ctx.lineWidth = c.distanceM < 3.0 ? 5 : 3;
            ctx.lineCap = "round";
            ctx.beginPath();
            ctx.arc(HALF, HALF, HALF - 9, angle - 0.38, angle + 0.38);
            ctx.stroke();
          }
          ctx.lineCap = "butt";

          // Opponent bounding boxes
          for (const c of contacts) {
            const style = contactColor(c.distanceM);
            const cx = HALF + c.rightM * PX_PER_M;
            const cy = HALF - c.forwardM * PX_PER_M;
            const w = Math.max(8, c.carWidthM * PX_PER_M);
            const h = Math.max(16, c.carLengthM * PX_PER_M);

            ctx.save();
            ctx.translate(cx, cy);
            ctx.rotate(c.relativeYawRad);
            ctx.fillStyle = style.fill;
            ctx.strokeStyle = style.stroke;
            ctx.lineWidth = 1.2;
            ctx.beginPath();
            ctx.roundRect(-w / 2, -h / 2, w, h, 3);
            ctx.fill();
            ctx.stroke();
            ctx.restore();
          }

          // Player car centered
          const sw = Math.max(8, live.selfWidthM * PX_PER_M);
          const sh = Math.max(16, live.selfLengthM * PX_PER_M);
          ctx.fillStyle = "#F8FAFC";
          ctx.strokeStyle = "#38BDF8";
          ctx.lineWidth = 1.6;
          ctx.beginPath();
          ctx.roundRect(HALF - sw / 2, HALF - sh / 2, sw, sh, 3);
          ctx.fill();
          ctx.stroke();
        }
      }
      rafId = window.requestAnimationFrame(render);
    };

    rafId = window.requestAnimationFrame(render);
    return () => window.cancelAnimationFrame(rafId);
  }, [radarStateRef, editMode]);

  return (
    <canvas
      ref={canvasRef}
      style={{ width: `${SIZE}px`, height: `${SIZE}px` }}
      className="pointer-events-none select-none"
    />
  );
}
