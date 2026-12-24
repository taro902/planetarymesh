export interface DeviceSafetyCaps {
  maxVramMiB: number;
  maxThermalDutyPct: number;
  maxBandwidthMbps: number;
  maxOpfsMiB: number;
  computePaused: boolean;
}

export const SAFETY_LIMITS = {
  vramMinMiB: 128, vramMaxMiB: 4096, thermalMinPct: 20, thermalMaxPct: 85,
  bwMinMbps: 1, bwMaxMbps: 100, opfsMinMiB: 64, opfsMaxMiB: 2048,
} as const;

export const SPSC_CMD_SET_SAFETY_CAPS = 0x504d_0001;
const clp = (v: number, lo: number, hi: number): number => Math.max(lo, Math.min(hi, Math.round(v)));

export function createDefaultSafetyCaps(): DeviceSafetyCaps {
  return { maxVramMiB: 512, maxThermalDutyPct: 60, maxBandwidthMbps: 15, maxOpfsMiB: 256, computePaused: false };
}

export function clampSafetyCaps(c: DeviceSafetyCaps): DeviceSafetyCaps {
  const L = SAFETY_LIMITS;
  return {
    maxVramMiB: clp(c.maxVramMiB, L.vramMinMiB, L.vramMaxMiB),
    maxThermalDutyPct: clp(c.maxThermalDutyPct, L.thermalMinPct, L.thermalMaxPct),
    maxBandwidthMbps: clp(c.maxBandwidthMbps, L.bwMinMbps, L.bwMaxMbps),
    maxOpfsMiB: clp(c.maxOpfsMiB, L.opfsMinMiB, L.opfsMaxMiB),
    computePaused: Boolean(c.computePaused),
  };
}

export function encodeSafetyCapsSpscCommand(caps: DeviceSafetyCaps): [number, number, number, number] {
  const c = clampSafetyCaps(caps);
  return [
    SPSC_CMD_SET_SAFETY_CAPS,
    ((c.maxVramMiB & 0xffff) | ((c.maxThermalDutyPct & 0xffff) << 16)) >>> 0,
    ((c.maxBandwidthMbps & 0xffff) | ((c.maxOpfsMiB & 0xffff) << 16)) >>> 0,
    c.computePaused ? 1 : 0,
  ];
}
