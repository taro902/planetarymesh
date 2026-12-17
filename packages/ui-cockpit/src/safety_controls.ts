export interface DeviceSafetyCaps {
  maxVramMiB: number;
  maxThermalDutyPct: number;
  maxBandwidthMbps: number;
  maxOpfsMiB: number;
  computePaused: boolean;
}

export const SAFETY_LIMITS = {
  vramMinMiB: 128,
  vramMaxMiB: 4096,
  thermalMinPct: 20,
  thermalMaxPct: 85,
  bwMinMbps: 1,
  bwMaxMbps: 100,
  opfsMinMiB: 64,
  opfsMaxMiB: 2048,
} as const;

export const SPSC_CMD_SET_SAFETY_CAPS = 0x504d_0001;

export function createDefaultSafetyCaps(): DeviceSafetyCaps {
  return {
    maxVramMiB: 512,
    maxThermalDutyPct: 60,
    maxBandwidthMbps: 15,
    maxOpfsMiB: 256,
    computePaused: false,
  };
}

export function clampSafetyCaps(caps: DeviceSafetyCaps): DeviceSafetyCaps {
  return {
    maxVramMiB: Math.max(
      SAFETY_LIMITS.vramMinMiB,
      Math.min(SAFETY_LIMITS.vramMaxMiB, Math.round(caps.maxVramMiB)),
    ),
    maxThermalDutyPct: Math.max(
      SAFETY_LIMITS.thermalMinPct,
      Math.min(SAFETY_LIMITS.thermalMaxPct, Math.round(caps.maxThermalDutyPct)),
    ),
    maxBandwidthMbps: Math.max(
      SAFETY_LIMITS.bwMinMbps,
      Math.min(SAFETY_LIMITS.bwMaxMbps, Math.round(caps.maxBandwidthMbps)),
    ),
    maxOpfsMiB: Math.max(
      SAFETY_LIMITS.opfsMinMiB,
      Math.min(SAFETY_LIMITS.opfsMaxMiB, Math.round(caps.maxOpfsMiB)),
    ),
    computePaused: Boolean(caps.computePaused),
  };
}

export function encodeSafetyCapsSpscCommand(
  caps: DeviceSafetyCaps,
): [number, number, number, number] {
  const c = clampSafetyCaps(caps);
  const w1 = ((c.maxVramMiB & 0xffff) | ((c.maxThermalDutyPct & 0xffff) << 16)) >>> 0;
  const w2 = ((c.maxBandwidthMbps & 0xffff) | ((c.maxOpfsMiB & 0xffff) << 16)) >>> 0;
  const w3 = c.computePaused ? 1 : 0;
  return [SPSC_CMD_SET_SAFETY_CAPS, w1, w2, w3];
}
