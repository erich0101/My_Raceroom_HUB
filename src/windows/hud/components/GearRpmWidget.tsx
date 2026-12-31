interface GearRpmWidgetProps {
  gear: number;
  speedKmh: number;
  rpm: number;
  maxRpm: number;
  upshiftRpm: number;
  tcActive: boolean;
  absActive: boolean;
  tcSetting: number;
  absSetting: number;
}

const LED_COUNT = 10;

function formatGear(gear: number): { label: string; color: string } {
  if (gear === -1) return { label: "R", color: "#EF4444" };
  if (gear === 0) return { label: "N", color: "#EAB308" };
  if (gear < -1) return { label: "-", color: "#94A3B8" };
  return { label: String(gear), color: "#F8FAFC" };
}

function ledBaseColor(index: number): string {
  if (index < 4) return "#22C55E"; // 4 green (60-80%)
  if (index < 7) return "#EAB308"; // 3 yellow (80-92%)
  return "#EF4444"; // 3 red (92-98%)
}

export function GearRpmWidget({
  gear,
  speedKmh,
  rpm,
  maxRpm,
  upshiftRpm,
  tcActive,
  absActive,
  tcSetting,
  absSetting,
}: GearRpmWidgetProps) {
  const effectiveCeiling = upshiftRpm > 500 ? upshiftRpm : maxRpm > 500 ? maxRpm : 8500;
  const rpmRatio = Math.max(0, Math.min(1.1, rpm / effectiveCeiling));
  const atUpshift = upshiftRpm > 500 && rpm >= upshiftRpm;
  const blinkOn = atUpshift && Math.floor(Date.now() / 75) % 2 === 0;

  // Map 60%-98% onto LEDs 0..9
  const activeLeds =
    rpmRatio < 0.6
      ? 0
      : Math.min(LED_COUNT, Math.ceil(((rpmRatio - 0.6) / 0.38) * LED_COUNT));

  const gearDisplay = formatGear(gear);

  return (
    <div className="cmrt-panel flex w-[172px] flex-col items-center px-3 py-2.5 text-white select-none">
      {/* 10-LED Shift Light Matrix (Section 6.3 Widget 2) */}
      <div className="mb-2 grid w-full grid-cols-10 gap-1">
        {Array.from({ length: LED_COUNT }).map((_, i) => {
          const isLit = atUpshift ? blinkOn : i < activeLeds;
          const color = atUpshift ? "#3B82F6" : ledBaseColor(i);
          return (
            <div
              key={i}
              className="h-2.5 rounded-[2px] transition-colors duration-[20ms]"
              style={{
                backgroundColor: isLit ? color : "rgba(255, 255, 255, 0.10)",
                boxShadow: isLit ? `0 0 6px ${color}` : "none",
              }}
            />
          );
        })}
      </div>

      {/* Main 48pt Gear Indicator */}
      <div
        className="font-bold leading-none tracking-tight tabular-nums"
        style={{ fontSize: "48pt", color: gearDisplay.color }}
      >
        {gearDisplay.label}
      </div>

      {/* Speed 18pt tabular-nums + RPM */}
      <div className="mt-1 flex items-baseline gap-1">
        <span
          className="font-semibold leading-none text-slate-100 tabular-nums"
          style={{ fontSize: "18pt" }}
        >
          {Math.round(speedKmh)}
        </span>
        <span className="text-[10px] font-medium uppercase text-slate-400">km/h</span>
      </div>
      <div className="mt-0.5 text-[10px] text-slate-400 tabular-nums">
        {Math.round(rpm)} RPM
      </div>

      {/* TC & ABS Active Intervention Badges */}
      <div className="mt-2 flex w-full items-center justify-between gap-2">
        <div
          className="flex flex-1 items-center justify-center rounded-[2px] border px-1.5 py-0.5 text-[10px] font-semibold tracking-wide"
          style={{
            backgroundColor: tcActive ? "#EAB308" : "rgba(255, 255, 255, 0.05)",
            borderColor: tcActive ? "#FACC15" : "rgba(255, 255, 255, 0.12)",
            color: tcActive ? "#0F172A" : "#94A3B8",
            boxShadow: tcActive ? "0 0 8px rgba(234, 179, 8, 0.7)" : "none",
          }}
        >
          TC{tcSetting >= 0 ? ` ${tcSetting}` : ""}
        </div>
        <div
          className="flex flex-1 items-center justify-center rounded-[2px] border px-1.5 py-0.5 text-[10px] font-semibold tracking-wide"
          style={{
            backgroundColor: absActive ? "#EAB308" : "rgba(255, 255, 255, 0.05)",
            borderColor: absActive ? "#FACC15" : "rgba(255, 255, 255, 0.12)",
            color: absActive ? "#0F172A" : "#94A3B8",
            boxShadow: absActive ? "0 0 8px rgba(234, 179, 8, 0.7)" : "none",
          }}
        >
          ABS{absSetting >= 0 ? ` ${absSetting}` : ""}
        </div>
      </div>
    </div>
  );
}
