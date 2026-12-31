import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { CollectorState } from "../../../shared/constants/memory_flags";
import type { HudStateDto, PedalHistoryPoint } from "../../../shared/types/hud";
import type {
  CollectorStatus,
  LiveTelemetrySnapshot,
  RadarContact,
  TelemetryFrameEvent,
} from "../../../shared/types/telemetry";

const HISTORY_WINDOW_MS = 2000;
const DOM_UPDATE_INTERVAL_MS = 32; // ~30 Hz React reconciliation gate

export function useHudTelemetry() {
  const [collectorState, setCollectorState] = useState<CollectorState>(
    CollectorState.DISCONNECTED
  );
  const [snapshot, setSnapshot] = useState<LiveTelemetrySnapshot | null>(null);
  const [hudState, setHudState] = useState<HudStateDto | null>(null);
  const pedalHistoryRef = useRef<PedalHistoryPoint[]>([]);
  const radarStateRef = useRef<{
    contacts: RadarContact[];
    selfWidthM: number;
    selfLengthM: number;
  }>({ contacts: [], selfWidthM: 2.02, selfLengthM: 4.65 });
  const lastDomUpdateRef = useRef<number>(0);

  useEffect(() => {
    let mounted = true;
    const unlisteners: Array<() => void> = [];

    const hydrate = async () => {
      try {
        const [hud, status] = await Promise.all([
          invoke<HudStateDto>("get_hud_state"),
          invoke<CollectorStatus>("get_collector_status"),
        ]);
        if (!mounted) return;
        setHudState(hud);
        setCollectorState(status.state);
        setSnapshot(status.snapshot);
      } catch {
        // Ignore transient startup race before window is ready
      }
    };

    void hydrate();

    const setupListeners = async () => {
      const unlistenHud = await listen<HudStateDto>("hud:state", (ev) => {
        if (mounted) setHudState(ev.payload);
      });
      unlisteners.push(unlistenHud);

      const unlistenFrame = await listen<TelemetryFrameEvent>(
        "telemetry:frame",
        (ev) => {
          if (!mounted) return;
          const payload = ev.payload;
          const now = performance.now();

          if (payload.snapshot) {
            const buf = pedalHistoryRef.current;
            buf.push({
              tsMs: now,
              throttlePct: payload.snapshot.throttlePct,
              brakePct: payload.snapshot.brakePct,
              clutchPct: payload.snapshot.clutchPct,
              steerAngleDeg: payload.snapshot.steerAngleDeg,
            });
            const cutoff = now - HISTORY_WINDOW_MS;
            while (buf.length > 0 && buf[0].tsMs < cutoff) {
              buf.shift();
            }

            radarStateRef.current = {
              contacts: payload.snapshot.radarContacts ?? [],
              selfWidthM: payload.snapshot.selfCarWidthM || 2.02,
              selfLengthM: payload.snapshot.selfCarLengthM || 4.65,
            };
          }

          if (now - lastDomUpdateRef.current >= DOM_UPDATE_INTERVAL_MS) {
            lastDomUpdateRef.current = now;
            setCollectorState(payload.state);
            setSnapshot(payload.snapshot);
          }
        }
      );
      unlisteners.push(unlistenFrame);
    };

    void setupListeners();

    return () => {
      mounted = false;
      for (const fn of unlisteners) fn();
    };
  }, []);

  return {
    collectorState,
    snapshot,
    hudState,
    setHudState,
    pedalHistoryRef,
    radarStateRef,
  };
}
