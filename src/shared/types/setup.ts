export interface SetupRecord {
  id: number;
  carId: number;
  carName: string;
  trackId: number;
  trackName: string;
  tag: string;
  parentSetupId: number | null;
  notes: string | null;
  paramsJson: string;
  createdAt: string;
}

export interface SetupDiffField {
  component: string;
  parameter: string;
  valueA: number | string;
  valueB: number | string;
  unit: string;
}

export type SetupComponentKey =
  | "tyres"
  | "suspension"
  | "dampers"
  | "brakes"
  | "drivetrain"
  | "aerodynamics"
  | "electronics";

export type SetupParams = Record<SetupComponentKey, Record<string, number>>;

export interface SetupFieldDef {
  component: SetupComponentKey;
  key: string;
  label: string;
  unit: string;
  step: number;
  min?: number;
  max?: number;
}

export const SETUP_SECTION_LABELS: Record<SetupComponentKey, string> = {
  tyres: "Neumáticos (Frío / Geometría)",
  suspension: "Suspensión (Muelles / ARBs / Altura)",
  dampers: "Amortiguación (Slow / Fast)",
  brakes: "Frenos",
  drivetrain: "Transmisión y Diferencial",
  aerodynamics: "Aerodinámica",
  electronics: "Electrónica",
};

export const SETUP_FIELDS: SetupFieldDef[] = [
  { component: "tyres", key: "pressure_cold_fl", label: "Presión FL", unit: "psi", step: 0.1 },
  { component: "tyres", key: "pressure_cold_fr", label: "Presión FR", unit: "psi", step: 0.1 },
  { component: "tyres", key: "pressure_cold_rl", label: "Presión RL", unit: "psi", step: 0.1 },
  { component: "tyres", key: "pressure_cold_rr", label: "Presión RR", unit: "psi", step: 0.1 },
  { component: "tyres", key: "camber_fl", label: "Camber FL", unit: "deg", step: 0.1 },
  { component: "tyres", key: "camber_fr", label: "Camber FR", unit: "deg", step: 0.1 },
  { component: "tyres", key: "camber_rl", label: "Camber RL", unit: "deg", step: 0.1 },
  { component: "tyres", key: "camber_rr", label: "Camber RR", unit: "deg", step: 0.1 },
  { component: "tyres", key: "toe_front", label: "Convergencia Del.", unit: "deg", step: 0.05 },
  { component: "tyres", key: "toe_rear", label: "Convergencia Tras.", unit: "deg", step: 0.05 },

  { component: "suspension", key: "spring_rate_front", label: "Muelles Del.", unit: "N/mm", step: 5 },
  { component: "suspension", key: "spring_rate_rear", label: "Muelles Tras.", unit: "N/mm", step: 5 },
  { component: "suspension", key: "arb_front", label: "Estabilizadora Del.", unit: "clicks", step: 1 },
  { component: "suspension", key: "arb_rear", label: "Estabilizadora Tras.", unit: "clicks", step: 1 },
  { component: "suspension", key: "ride_height_front", label: "Altura Del.", unit: "mm", step: 1 },
  { component: "suspension", key: "ride_height_rear", label: "Altura Tras.", unit: "mm", step: 1 },

  { component: "dampers", key: "bump_slow_front", label: "Comp. Lenta Del.", unit: "clicks", step: 1 },
  { component: "dampers", key: "bump_slow_rear", label: "Comp. Lenta Tras.", unit: "clicks", step: 1 },
  { component: "dampers", key: "rebound_slow_front", label: "Rebote Lento Del.", unit: "clicks", step: 1 },
  { component: "dampers", key: "rebound_slow_rear", label: "Rebote Lento Tras.", unit: "clicks", step: 1 },
  { component: "dampers", key: "bump_fast_front", label: "Comp. Rápida Del.", unit: "clicks", step: 1 },
  { component: "dampers", key: "bump_fast_rear", label: "Comp. Rápida Tras.", unit: "clicks", step: 1 },
  { component: "dampers", key: "rebound_fast_front", label: "Rebote Rápido Del.", unit: "clicks", step: 1 },
  { component: "dampers", key: "rebound_fast_rear", label: "Rebote Rápido Tras.", unit: "clicks", step: 1 },

  { component: "brakes", key: "brake_bias_front", label: "Reparto Frenada (Del.)", unit: "pct", step: 0.5 },
  { component: "brakes", key: "brake_max_pressure", label: "Presión Máxima", unit: "pct", step: 1 },

  { component: "drivetrain", key: "diff_power", label: "Dif. Potencia", unit: "pct", step: 5 },
  { component: "drivetrain", key: "diff_coast", label: "Dif. Retención", unit: "pct", step: 5 },
  { component: "drivetrain", key: "diff_preload", label: "Dif. Precarga", unit: "clicks", step: 1 },

  { component: "aerodynamics", key: "front_splitter", label: "Splitter Del.", unit: "clicks", step: 1 },
  { component: "aerodynamics", key: "rear_wing_angle", label: "Alerón Tras.", unit: "clicks", step: 1 },

  { component: "electronics", key: "engine_map", label: "Mapa Motor", unit: "level", step: 1 },
  { component: "electronics", key: "tc_level", label: "Nivel TC", unit: "level", step: 1 },
  { component: "electronics", key: "abs_level", label: "Nivel ABS", unit: "level", step: 1 },
];

export function createDefaultSetupParams(): SetupParams {
  return {
    tyres: {
      pressure_cold_fl: 24.5,
      pressure_cold_fr: 24.5,
      pressure_cold_rl: 24.2,
      pressure_cold_rr: 24.2,
      camber_fl: -3.2,
      camber_fr: -3.2,
      camber_rl: -2.4,
      camber_rr: -2.4,
      toe_front: -0.1,
      toe_rear: 0.15,
    },
    suspension: {
      spring_rate_front: 165,
      spring_rate_rear: 175,
      arb_front: 6,
      arb_rear: 4,
      ride_height_front: 58,
      ride_height_rear: 64,
    },
    dampers: {
      bump_slow_front: 6,
      bump_slow_rear: 6,
      rebound_slow_front: 8,
      rebound_slow_rear: 7,
      bump_fast_front: 5,
      bump_fast_rear: 5,
      rebound_fast_front: 7,
      rebound_fast_rear: 6,
    },
    brakes: {
      brake_bias_front: 56.5,
      brake_max_pressure: 95,
    },
    drivetrain: {
      diff_power: 45,
      diff_coast: 55,
      diff_preload: 4,
    },
    aerodynamics: {
      front_splitter: 3,
      rear_wing_angle: 9,
    },
    electronics: {
      engine_map: 1,
      tc_level: 3,
      abs_level: 2,
    },
  };
}

export function parseSetupParams(json: string): SetupParams {
  const defaults = createDefaultSetupParams();
  try {
    const raw = JSON.parse(json) as Partial<SetupParams>;
    for (const key of Object.keys(defaults) as SetupComponentKey[]) {
      if (raw[key] && typeof raw[key] === "object") {
        defaults[key] = { ...defaults[key], ...raw[key] };
      }
    }
  } catch {
    // Fallback to defaults if malformed JSON
  }
  return defaults;
}
