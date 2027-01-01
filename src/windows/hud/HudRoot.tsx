import React, { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CollectorState } from "../../shared/constants/memory_flags";
import type {
  DeltaReferenceMode,
  PressureUnit,
  WidgetId,
  WidgetLayout,
  WidgetsMap,
} from "../../shared/types/hud";
import { BrakeAlertWidget } from "./components/BrakeAlertWidget";
import { DamageAeroWidget } from "./components/DamageAeroWidget";
import { DeltaWidget } from "./components/DeltaWidget";
import { FuelWidget } from "./components/FuelWidget";
import { GearRpmWidget } from "./components/GearRpmWidget";
import { PedalWidget } from "./components/PedalWidget";
import { RadarWidget } from "./components/RadarWidget";
import { RelativeWidget } from "./components/RelativeWidget";
import { ReplayOverlayCard } from "./components/ReplayOverlayCard";
import { TyreBrakeWidget } from "./components/TyreBrakeWidget";
import { useHudTelemetry } from "./hooks/useHudTelemetry";

const WIDGET_LABELS: Record<WidgetId, string> = {
  pedals: "Pedales",
  gear_rpm: "Marcha / RPM",
  delta: "Delta",
  tyres: "Neumáticos",
  fuel: "Combustible",
  relative: "Relativo",
  radar: "Radar",
  brake_alert: "Alerta Frenada / Grip",
  damage_diag: "Daños / Control Aero",
  replay_card: "Replay (Piloto / Pista / Auto)",
};

interface WidgetFrameProps {
  id: WidgetId;
  layout: WidgetLayout;
  editMode: boolean;
  onChange: (id: WidgetId, next: WidgetLayout) => void;
  onCommit: (id: WidgetId, next: WidgetLayout) => void;
  children: React.ReactNode;
}

function HudWidgetFrame({
  id,
  layout,
  editMode,
  onChange,
  onCommit,
  children,
}: WidgetFrameProps) {
  const dragRef = useRef<{
    startMouseX: number;
    startMouseY: number;
    startX: number;
    startY: number;
    latest: WidgetLayout;
  } | null>(null);

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!editMode) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = {
      startMouseX: e.clientX,
      startMouseY: e.clientY,
      startX: layout.x,
      startY: layout.y,
      latest: layout,
    };
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current) return;
    const dx = e.clientX - dragRef.current.startMouseX;
    const dy = e.clientY - dragRef.current.startMouseY;
    const next: WidgetLayout = {
      ...dragRef.current.latest,
      x: Math.max(0, Math.round(dragRef.current.startX + dx)),
      y: Math.max(0, Math.round(dragRef.current.startY + dy)),
    };
    dragRef.current.latest = next;
    onChange(id, next);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current) return;
    e.currentTarget.releasePointerCapture(e.pointerId);
    const finalLayout = dragRef.current.latest;
    dragRef.current = null;
    onCommit(id, finalLayout);
  };

  if (!layout.visible && !editMode) {
    return null;
  }

  return (
    <div
      className="fixed"
      style={{
        left: `${layout.x}px`,
        top: `${layout.y}px`,
        transform: `scale(${layout.scale})`,
        transformOrigin: "top left",
        opacity: layout.visible ? 1 : 0.35,
        border: editMode ? "1px dashed #64748B" : "1px solid transparent",
        borderRadius: "4px",
        pointerEvents: editMode ? "auto" : "none",
      }}
    >
      {editMode && (
        <div
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          className="mb-0.5 flex cursor-grab items-center justify-between gap-2 rounded-t-[3px] bg-slate-900/95 px-2 py-0.5 text-[9px] text-slate-200 active:cursor-grabbing select-none"
        >
          <span className="font-semibold text-emerald-300">{WIDGET_LABELS[id]}</span>
          <span className="text-slate-400 tabular-nums">
            X:{Math.round(layout.x)} Y:{Math.round(layout.y)} ({Math.round(layout.scale * 100)}%)
          </span>
          <div className="flex items-center gap-0.5">
            <button
              type="button"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={() => {
                const next = {
                  ...layout,
                  scale: Math.max(0.6, Math.round((layout.scale - 0.05) * 100) / 100),
                };
                onCommit(id, next);
              }}
              className="rounded bg-slate-700 px-1 hover:bg-slate-600"
            >
              -
            </button>
            <button
              type="button"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={() => {
                const next = {
                  ...layout,
                  scale: Math.min(1.8, Math.round((layout.scale + 0.05) * 100) / 100),
                };
                onCommit(id, next);
              }}
              className="rounded bg-slate-700 px-1 hover:bg-slate-600"
            >
              +
            </button>
            <button
              type="button"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={() => onCommit(id, { ...layout, visible: !layout.visible })}
              className="rounded bg-slate-700 px-1 hover:bg-slate-600"
            >
              {layout.visible ? "Ocultar" : "Mostrar"}
            </button>
          </div>
        </div>
      )}
      {children}
    </div>
  );
}

export function HudRoot() {
  const {
    collectorState,
    snapshot,
    hudState,
    setHudState,
    pedalHistoryRef,
    radarStateRef,
  } = useHudTelemetry();
  const [draftWidgets, setDraftWidgets] = useState<WidgetsMap | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (hudState) {
      setDraftWidgets(hudState.config.widgets);
    }
  }, [hudState]);

  const persistWidgets = useCallback(
    async (widgets: WidgetsMap, pressureUnit?: PressureUnit) => {
      try {
        const updated = await invoke("save_hud_layout_cmd", {
          widgets,
          pressureUnit: pressureUnit ?? null,
        });
        setHudState(updated as typeof hudState);
      } catch {
        // Ignore transient save error
      }
    },
    [setHudState]
  );

  const handleWidgetChange = useCallback((id: WidgetId, next: WidgetLayout) => {
    setDraftWidgets((prev) => (prev ? { ...prev, [id]: next } : prev));
  }, []);

  const handleWidgetCommit = useCallback(
    (id: WidgetId, next: WidgetLayout) => {
      setDraftWidgets((prev) => {
        if (!prev) return prev;
        const merged = { ...prev, [id]: next };
        void persistWidgets(merged);
        return merged;
      });
    },
    [persistWidgets]
  );

  const handleChangeDeltaMode = useCallback(async (mode: DeltaReferenceMode) => {
    try {
      await invoke("set_delta_reference_mode_cmd", { mode });
    } catch {
      // Handled via state update
    }
  }, []);

  const handleImportRefFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      await invoke("load_reference_lap_json_cmd", { jsonContent: text });
    } catch {
      // Ignore invalid file in overlay toolbar
    } finally {
      e.target.value = "";
    }
  };

  if (!hudState || !draftWidgets || !hudState.masterVisible) {
    return null;
  }

  const editMode = hudState.editMode;
  const showWidgets =
    editMode ||
    collectorState === CollectorState.ON_TRACK ||
    collectorState === CollectorState.PAUSED;

  if (!showWidgets) {
    return <div className="h-screen w-screen overflow-hidden bg-transparent pointer-events-none" />;
  }

  const replayCardLayout: WidgetLayout = draftWidgets.replay_card ?? {
    x: Math.max(40, Math.round((hudState.monitorWidth - 520) / 2)),
    y: Math.max(40, hudState.monitorHeight - 150),
    scale: 1.0,
    visible: true,
  };

  // Dedicated minimal Replay overlay card (keeps all 9 live race widgets untouched)
  if (!editMode && snapshot?.inReplay) {
    return (
      <div className="h-screen w-screen overflow-hidden bg-transparent pointer-events-none">
        <HudWidgetFrame
          id="replay_card"
          layout={replayCardLayout}
          editMode={false}
          onChange={handleWidgetChange}
          onCommit={handleWidgetCommit}
        >
          <ReplayOverlayCard
            playerName={snapshot.playerName}
            driverAvatar={hudState.config.driver_avatar ?? null}
            trackName={snapshot.trackName}
            layoutName={snapshot.layoutName}
            carName={snapshot.carName}
          />
        </HudWidgetFrame>
      </div>
    );
  }

  // Fallback preview data when editing layout offline (no simulator connected)
  const throttlePct = snapshot?.throttlePct ?? (editMode ? 72 : 0);
  const brakePct = snapshot?.brakePct ?? (editMode ? 18 : 0);
  const clutchPct = snapshot?.clutchPct ?? 0;
  const steerAngleDeg = snapshot?.steerAngleDeg ?? (editMode ? -28 : 0);
  const steerWheelRangeDeg = snapshot?.steerWheelRangeDeg ?? 540;
  const gear = snapshot?.gear ?? (editMode ? 4 : 0);
  const speedKmh = snapshot?.speedKmh ?? (editMode ? 186 : 0);
  const rpm = snapshot?.rpm ?? (editMode ? 7200 : 0);
  const maxRpm = snapshot?.maxRpm ?? 8400;
  const upshiftRpm = snapshot?.upshiftRpm ?? 7950;
  const tcActive = snapshot?.tcActive ?? false;
  const absActive = snapshot?.absActive ?? false;
  const tcSetting = snapshot?.tcSetting ?? 3;
  const absSetting = snapshot?.absSetting ?? 2;
  const liveDeltaSec = snapshot?.liveDeltaSec ?? (editMode ? -0.18 : null);
  const tyreTempZonesC = snapshot?.tyreTempZonesC ?? [
    [88, 90, 86],
    [85, 86, 84],
    [79, 80, 78],
    [98, 97, 96],
  ];
  const tyrePressureKpa = snapshot?.tyrePressureKpa ?? [185, 184, 182, 183];
  const tyreWearPct = snapshot?.tyreWearPct ?? [92, 94, 91, 89];
  const brakeTempC = snapshot?.brakeTempC ?? [540, 520, 410, 405];
  const fuelStrategy = snapshot?.fuelStrategy ?? {
    fuelLeftL: editMode ? 48.2 : 0,
    fuelCapacityL: 100,
    consecutiveCleanLaps: editMode ? 3 : 0,
    estimateSource: editMode ? ("HISTORICAL_DB" as const) : ("NONE" as const),
    avgFuelPerLapL: editMode ? 2.84 : null,
    lapsRemaining: editMode ? 16 : null,
    lapsRemainingExact: editMode ? 16.97 : null,
    timeRemainingSec: editMode ? 1558 : null,
    refLapTimeSec: editMode ? 91.8 : null,
    suggestedRefuelL: editMode ? 8.5 : null,
    raceTargetLabel: editMode ? "Carrera 30m+1v" : null,
    raceTargetLaps: editMode ? 21 : null,
    raceFuelRequiredL: editMode ? 59.6 : null,
    fuelDeltaVsTargetL: editMode ? -11.4 : null,
    fuelExtraWeightKg: 0,
    loadAlert: editMode ? ("SHORT" as const) : ("UNKNOWN" as const),
  };
  const relativeEntries = snapshot?.relativeEntries ?? (editMode
    ? [
        { place: 1, carNumber: 11, driverName: "M. Götz", classId: 1703, timeDeltaSec: 3.4, lapsDiff: 0, inPitlane: false, isSelf: false, rating: 4800, reputation: 91, lastLapSec: 90.15, bestLapSec: 90.1, sectorStates: [3, 2, 0] as [number, number, number], tyreSubtype: 0 },
        { place: 2, carNumber: 24, driverName: "L. Vanthoor", classId: 1703, timeDeltaSec: 1.5, lapsDiff: 0, inPitlane: false, isSelf: false, rating: 4200, reputation: 88, lastLapSec: 90.85, bestLapSec: 90.6, sectorStates: [2, 2, 0] as [number, number, number], tyreSubtype: 1 },
        { place: 3, carNumber: 7, driverName: "C. Engelhart", classId: 1703, timeDeltaSec: 0.62, lapsDiff: 0, inPitlane: false, isSelf: false, rating: 4820, reputation: 85, lastLapSec: 90.15, bestLapSec: 90.1, sectorStates: [3, 2, 2] as [number, number, number], tyreSubtype: 0 },
        { place: 4, carNumber: 92, driverName: "Erich Mock", classId: 1703, timeDeltaSec: 0.0, lapsDiff: 0, inPitlane: false, isSelf: true, rating: 1850, reputation: 82, lastLapSec: 91.60, bestLapSec: 90.7, sectorStates: [2, 1, 0] as [number, number, number], tyreSubtype: 2 },
        { place: 5, carNumber: 33, driverName: "D. Juncadell", classId: 1703, timeDeltaSec: -0.44, lapsDiff: 0, inPitlane: false, isSelf: false, rating: 5600, reputation: 89, lastLapSec: 91.95, bestLapSec: 91.0, sectorStates: [1, 0, 0] as [number, number, number], tyreSubtype: 1 },
        { place: 6, carNumber: 48, driverName: "S. Mueller", classId: 2104, timeDeltaSec: -1.9, lapsDiff: -1, inPitlane: false, isSelf: false, rating: 2100, reputation: 79, lastLapSec: 94.10, bestLapSec: 93.4, sectorStates: [1, 0, 0] as [number, number, number], tyreSubtype: 2 },
        { place: 7, carNumber: 19, driverName: "A. Estre", classId: 1703, timeDeltaSec: -2.8, lapsDiff: 0, inPitlane: true, isSelf: false, rating: 3400, reputation: 84, lastLapSec: 92.20, bestLapSec: 91.3, sectorStates: [2, 1, 0] as [number, number, number], tyreSubtype: 1 },
      ]
    : []);
  const brakeAlert = snapshot?.brakingAlert ?? {
    level: editMode ? "BRAKE_NOW" : "IDLE",
    effectiveGripPct: editMode ? 86 : 100,
    wheelGripPct: editMode ? [84, 82, 95, 87] : [100, 100, 100, 100],
    wheels: editMode
      ? [
          { gripPct: 84, cause: "LOW_PRESSURE" as const, badge: "PSI ↓", pressureState: "LOW" as const, slipRatio: 0, dirtPct: 0 },
          { gripPct: 82, cause: "DIRTY_TREAD" as const, badge: "SUCIO", pressureState: "OPTIMAL" as const, slipRatio: 0, dirtPct: 12 },
          { gripPct: 95, cause: "OPTIMAL" as const, badge: "OK", pressureState: "OPTIMAL" as const, slipRatio: 0, dirtPct: 0 },
          { gripPct: 87, cause: "CORNER_OVERSPEED" as const, badge: "VEL/SLIP", pressureState: "OPTIMAL" as const, slipRatio: 0.04, dirtPct: 0 },
        ]
      : [
          { gripPct: 100, cause: "OPTIMAL" as const, badge: "OK", pressureState: "OPTIMAL" as const, slipRatio: 0, dirtPct: 0 },
          { gripPct: 100, cause: "OPTIMAL" as const, badge: "OK", pressureState: "OPTIMAL" as const, slipRatio: 0, dirtPct: 0 },
          { gripPct: 100, cause: "OPTIMAL" as const, badge: "OK", pressureState: "OPTIMAL" as const, slipRatio: 0, dirtPct: 0 },
          { gripPct: 100, cause: "OPTIMAL" as const, badge: "OK", pressureState: "OPTIMAL" as const, slipRatio: 0, dirtPct: 0 },
        ],
    primaryCauseLabel: editMode ? "FR SUCIO" : null,
    offTrackWheels: 0,
    zonesLearned: editMode ? 6 : 0,
    cornerLabel: editMode ? "T1" : null,
    distToBrakeM: editMode ? 12 : null,
    earlyShiftM: editMode ? 11.5 : 0,
    speedDeltaKmh: editMode ? 8.4 : 0,
    targetApexKmh: editMode ? 76 : null,
    urgencyNorm: editMode ? 0.82 : 0,
  };
  const brakeAlertLayout = draftWidgets.brake_alert ?? {
    x: 1132,
    y: 360,
    scale: 1.0,
    visible: true,
  };
  const damageDiag = snapshot?.damageDiag ?? {
    overallSeverity: editMode ? ("MODERATE" as const) : ("OPTIMAL" as const),
    totalMaxDamagePct: editMode ? 18 : 0,
    repairRecommended: editMode,
    primarySummary: editMode
      ? "Alerón / Splitter Del. -18% · Susp. FL -11%"
      : "Vehículo íntegro — sin daños relevantes",
    aero: {
      available: true,
      integrityPct: editMode ? 82 : 100,
      damagePct: editMode ? 18 : 0,
      severity: editMode ? ("MODERATE" as const) : ("OPTIMAL" as const),
    },
    suspension: {
      available: true,
      integrityPct: editMode ? 89 : 100,
      damagePct: editMode ? 11 : 0,
      severity: editMode ? ("MODERATE" as const) : ("OPTIMAL" as const),
    },
    engine: {
      available: true,
      integrityPct: 100,
      damagePct: 0,
      severity: "OPTIMAL" as const,
    },
    transmission: {
      available: true,
      integrityPct: 100,
      damagePct: 0,
      severity: "OPTIMAL" as const,
    },
    aeroControl: {
      zone: editMode ? ("FRONT_AERO" as const) : ("NONE" as const),
      zoneLabel: editMode ? "Alerón / Splitter Del." : "Aero OK",
      tendency: editMode ? ("HIGH_SPEED_UNDERSTEER" as const) : ("NEUTRAL" as const),
      tendencyLabel: editMode ? "Subviraje en alta vel." : "Balance neutral",
      currentDownforceN: editMode ? 2680 : null,
      frontLoadSharePct: editMode ? 43.2 : null,
      aeroBalanceShiftPct: editMode ? -3.4 : 0,
      downforceLossPct: editMode ? 16 : 0,
      frontLossPct: editMode ? 22 : 0,
      rearLossPct: editMode ? 5 : 0,
      estTopSpeedLossKmh: editMode ? 4.7 : 0,
      estFastCornerLossKmh: editMode ? 5.1 : 0,
      estHighSpeedBrakeExtendM: editMode ? 7.2 : 0,
    },
    corners: editMode
      ? [
          { damageScorePct: 14, severity: "MODERATE" as const, hasFlatspot: false, rideHeightDeltaMm: -2.1, camberDeltaDeg: -0.45, badge: "TOQUE" },
          { damageScorePct: 4, severity: "LIGHT" as const, hasFlatspot: false, rideHeightDeltaMm: 2.1, camberDeltaDeg: 0.45, badge: "LEVE" },
          { damageScorePct: 0, severity: "OPTIMAL" as const, hasFlatspot: false, rideHeightDeltaMm: 0, camberDeltaDeg: 0, badge: "OK" },
          { damageScorePct: 0, severity: "OPTIMAL" as const, hasFlatspot: false, rideHeightDeltaMm: 0, camberDeltaDeg: 0, badge: "OK" },
        ]
      : [
          { damageScorePct: 0, severity: "OPTIMAL" as const, hasFlatspot: false, rideHeightDeltaMm: 0, camberDeltaDeg: 0, badge: "OK" },
          { damageScorePct: 0, severity: "OPTIMAL" as const, hasFlatspot: false, rideHeightDeltaMm: 0, camberDeltaDeg: 0, badge: "OK" },
          { damageScorePct: 0, severity: "OPTIMAL" as const, hasFlatspot: false, rideHeightDeltaMm: 0, camberDeltaDeg: 0, badge: "OK" },
          { damageScorePct: 0, severity: "OPTIMAL" as const, hasFlatspot: false, rideHeightDeltaMm: 0, camberDeltaDeg: 0, badge: "OK" },
        ],
    mostDamagedCorner: editMode ? "FL" : null,
    steeringPullDeg: editMode ? 2.4 : 0,
    recentImpacts: editMode
      ? [
          {
            lapNumber: 3,
            lapDistanceM: 412,
            directionLabel: "Frontal-Izq",
            aeroDeltaPct: 18,
            suspensionDeltaPct: 11,
            summary: "V3 · 412m · Frontal-Izq (Aero +18% / Susp +11%)",
          },
        ]
      : [],
  };
  const damageDiagLayout = draftWidgets.damage_diag ?? {
    x: 40,
    y: 830,
    scale: 0.95,
    visible: true,
  };
  const pressureUnit: PressureUnit =
    hudState.config.pressure_unit === "bar" ? "bar" : "psi";

  return (
    <div
      className={`relative h-screen w-screen overflow-hidden ${
        editMode ? "bg-slate-950/25" : "bg-transparent pointer-events-none"
      }`}
    >
      {/* Edit Mode Floating Toolbar */}
      {editMode && (
        <div className="fixed left-1/2 top-4 z-50 flex -translate-x-1/2 items-center gap-2 rounded border border-slate-600 bg-slate-900/95 px-3 py-1.5 text-xs text-slate-100 shadow-lg">
          <span className="font-semibold text-emerald-300">
            MODO EDICIÓN ({hudState.resolution})
          </span>
          <span className="text-slate-500">|</span>
          <button
            type="button"
            onClick={() => {
              const nextUnit: PressureUnit = pressureUnit === "psi" ? "bar" : "psi";
              void persistWidgets(draftWidgets, nextUnit);
            }}
            className="rounded border border-slate-600 bg-slate-800 px-2 py-0.5 hover:bg-slate-700"
          >
            Unidad: {pressureUnit.toUpperCase()}
          </button>
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            className="rounded border border-slate-600 bg-slate-800 px-2 py-0.5 hover:bg-slate-700"
          >
            Importar Ref JSON
          </button>
          <input
            ref={fileInputRef}
            type="file"
            accept=".json"
            onChange={handleImportRefFile}
            className="hidden"
          />
          <button
            type="button"
            onClick={() => void invoke("reset_hud_layout_cmd")}
            className="rounded border border-amber-500/40 bg-amber-950/60 px-2 py-0.5 text-amber-200 hover:bg-amber-900/60"
          >
            Reset Layout
          </button>
          <button
            type="button"
            onClick={() => void invoke("set_hud_edit_mode", { enable: false })}
            className="rounded bg-emerald-600 px-2.5 py-0.5 font-medium text-white hover:bg-emerald-500"
          >
            Bloquear (Ctrl+Shift+H)
          </button>
        </div>
      )}

      {/* Widget 1: Pedales y Ángulo de Dirección */}
      <HudWidgetFrame
        id="pedals"
        layout={draftWidgets.pedals}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <PedalWidget
          throttlePct={throttlePct}
          brakePct={brakePct}
          clutchPct={clutchPct}
          steerAngleDeg={steerAngleDeg}
          steerWheelRangeDeg={steerWheelRangeDeg}
          historyRef={pedalHistoryRef}
        />
      </HudWidgetFrame>

      {/* Widget 2: Marcha, Velocidad y Shift Lights (Track Impulse Cluster) */}
      <HudWidgetFrame
        id="gear_rpm"
        layout={draftWidgets.gear_rpm}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <GearRpmWidget
          gear={gear}
          speedKmh={speedKmh}
          rpm={rpm}
          maxRpm={maxRpm}
          upshiftRpm={upshiftRpm}
          tcActive={tcActive}
          absActive={absActive}
          tcSetting={tcSetting}
          absSetting={absSetting}
          position={snapshot?.position ?? (editMode ? 4 : 0)}
          completedLaps={snapshot?.completedLaps ?? (editMode ? 1 : 0)}
          lapDistanceM={snapshot?.lapDistanceM ?? (editMode ? 420 : 0)}
          trackLengthM={snapshot?.trackLengthM ?? (editMode ? 3629 : 0)}
          lapTimeCurrentSec={snapshot?.lapTimeCurrentSec ?? (editMode ? 4.0 : 0)}
          lapTimePreviousSec={snapshot?.lapTimePreviousSec ?? (editMode ? 91.6 : 0)}
          lapTimeBestSec={snapshot?.lapTimeBestSec ?? (editMode ? 90.7 : 0)}
          sessionTimeRemainingSec={snapshot?.sessionTimeRemainingSec ?? (editMode ? 2670 : -1)}
          incidentPoints={snapshot?.incidentPoints ?? (editMode ? 2 : 0)}
          liveDeltaSec={liveDeltaSec}
          relativeEntries={relativeEntries}
          fuelStrategy={fuelStrategy}
          brakingAlert={brakeAlert}
          damageDiag={damageDiag}
          playerName={snapshot?.playerName || (editMode ? "Erich Mock" : "")}
          carName={snapshot?.carName || (editMode ? "Porsche 911 GT3 R (992)" : "")}
          driverAvatar={hudState.config.driver_avatar ?? null}
          flagBlack={snapshot?.flagBlack ?? false}
          flagYellow={snapshot?.flagYellow ?? editMode}
          flagBlue={snapshot?.flagBlue ?? false}
          flagWhite={snapshot?.flagWhite ?? false}
          flagCheckered={snapshot?.flagCheckered ?? false}
          flagBlackAndWhite={snapshot?.flagBlackAndWhite ?? false}
          flagGreen={snapshot?.flagGreen ?? false}
        />
      </HudWidgetFrame>

      {/* Widget 3: Delta de Tiempo en Vivo */}
      <HudWidgetFrame
        id="delta"
        layout={draftWidgets.delta}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <DeltaWidget
          deltaSec={liveDeltaSec}
          referenceMode={hudState.deltaReferenceMode}
          referenceLabel={hudState.deltaReferenceLabel}
          editMode={editMode}
          onChangeMode={handleChangeDeltaMode}
        />
      </HudWidgetFrame>

      {/* Widget 4: Neumáticos y Frenos */}
      <HudWidgetFrame
        id="tyres"
        layout={draftWidgets.tyres}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <TyreBrakeWidget
          tyreTempZonesC={tyreTempZonesC}
          tyrePressureKpa={tyrePressureKpa}
          tyreWearPct={tyreWearPct}
          brakeTempC={brakeTempC}
          pressureUnit={pressureUnit}
          wheelDiagnostics={brakeAlert.wheels}
        />
      </HudWidgetFrame>

      {/* Widget 5: Combustible y Gestión de Parada */}
      <HudWidgetFrame
        id="fuel"
        layout={draftWidgets.fuel}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <FuelWidget strategy={fuelStrategy} />
      </HudWidgetFrame>

      {/* Widget 6: Relativo / Battle Bar (Track Impulse) */}
      <HudWidgetFrame
        id="relative"
        layout={draftWidgets.relative}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <RelativeWidget
          entries={relativeEntries}
          completedLaps={snapshot?.completedLaps ?? (editMode ? 1 : 0)}
          selfLastLapSec={snapshot?.lapTimePreviousSec ?? (editMode ? 91.6 : 0)}
          sessionBestLapSec={snapshot?.sessionBestLapSec ?? (editMode ? 90.1 : null)}
        />
      </HudWidgetFrame>

      {/* Widget 7: Radar de Proximidad (< 12 m) */}
      <HudWidgetFrame
        id="radar"
        layout={draftWidgets.radar}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <RadarWidget radarStateRef={radarStateRef} editMode={editMode} />
      </HudWidgetFrame>

      {/* Widget 8: Alerta Dinámica de Frenada + Adherencia (Grip) */}
      <HudWidgetFrame
        id="brake_alert"
        layout={brakeAlertLayout}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <BrakeAlertWidget alert={brakeAlert} editMode={editMode} />
      </HudWidgetFrame>

      {/* Widget 9: Daños & Control Aerodinámico */}
      <HudWidgetFrame
        id="damage_diag"
        layout={damageDiagLayout}
        editMode={editMode}
        onChange={handleWidgetChange}
        onCommit={handleWidgetCommit}
      >
        <DamageAeroWidget diag={damageDiag} />
      </HudWidgetFrame>

      {/* Widget 10 (Solo en Replay o en Modo Edición): Tarjeta Replay */}
      {editMode && (
        <HudWidgetFrame
          id="replay_card"
          layout={replayCardLayout}
          editMode={editMode}
          onChange={handleWidgetChange}
          onCommit={handleWidgetCommit}
        >
          <ReplayOverlayCard
            playerName={snapshot?.playerName || "Piloto Replay"}
            driverAvatar={hudState.config.driver_avatar ?? null}
            trackName={snapshot?.trackName || "Hockenheimring"}
            layoutName={snapshot?.layoutName || "Grand Prix"}
            carName={snapshot?.carName || "Porsche 911 GT3 R (992)"}
          />
        </HudWidgetFrame>
      )}
    </div>
  );
}
