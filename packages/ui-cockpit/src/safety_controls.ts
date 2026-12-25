export interface DeviceSafetyCaps {
  maxVramMiB: number;
  maxThermalDutyPct: number;
  maxBandwidthMbps: number;
  maxOpfsMiB: number;
  computePaused: boolean;
}

export const SAFETY_LIMITS = { vramMinMiB: 128, vramMaxMiB: 4096, thermalMinPct: 20, thermalMaxPct: 85, bwMinMbps: 1, bwMaxMbps: 100, opfsMinMiB: 64, opfsMaxMiB: 2048 } as const;
export const SPSC_CMD_SET_SAFETY_CAPS = 0x504d_0001;
const c = (v: number, a: number, b: number) => (Number.isFinite(v) ? Math.max(a, Math.min(b, Math.round(v))) : a);
export const createDefaultSafetyCaps = (): DeviceSafetyCaps => ({ maxVramMiB: 512, maxThermalDutyPct: 60, maxBandwidthMbps: 15, maxOpfsMiB: 256, computePaused: false });
export const clampSafetyCaps = (x: DeviceSafetyCaps): DeviceSafetyCaps => ({ maxVramMiB: c(x.maxVramMiB, 128, 4096), maxThermalDutyPct: c(x.maxThermalDutyPct, 20, 85), maxBandwidthMbps: c(x.maxBandwidthMbps, 1, 100), maxOpfsMiB: c(x.maxOpfsMiB, 64, 2048), computePaused: Boolean(x.computePaused) });
export const encodeSafetyCapsSpscCommand = (caps: DeviceSafetyCaps): [number, number, number, number] => {
  const x = clampSafetyCaps(caps);
  return [SPSC_CMD_SET_SAFETY_CAPS, ((x.maxVramMiB & 65535) | ((x.maxThermalDutyPct & 65535) << 16)) >>> 0, ((x.maxBandwidthMbps & 65535) | ((x.maxOpfsMiB & 65535) << 16)) >>> 0, x.computePaused ? 1 : 0];
};
