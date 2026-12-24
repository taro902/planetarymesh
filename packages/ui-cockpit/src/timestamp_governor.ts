import type {
  GpuBufferLike, GpuCommandEncoderLike, GpuDeviceLike,
  GpuPassTimestampWrites, GpuQuerySetLike, PassTimingMicros,
} from "./webgpu_types.js";

export const PASS_COUNT = 6;
export const TIMESTAMP_QUERY_COUNT = 12;
export const READBACK_RING_SIZE = 3;
export const TARGET_BUDGET_US = 300;
export const GOVERNOR_TRIGGER_US = 285;
export const GOVERNOR_SETPOINT_US = 270;
export const GOVERNOR_RECOVERY_US = 245;
export const MIN_AGENT_COUNT = 1024;
export const MAX_AGENT_COUNT = 16384;
export const PASS_BUDGETS_US: readonly number[] = [18, 34, 68, 74, 58, 48];

export interface GovernorSnapshot {
  readonly hardwareTimestampsActive: boolean;
  readonly agentCount: number;
  readonly totalGpuUs: number;
  readonly frameBudgetPctX10000: number;
  readonly within300UsBudget: boolean;
  readonly throttleEvents: number;
  readonly readbackFramesCompleted: number;
  readonly hardwareReadbacksCompleted: number;
  readonly budgetCapUs: number;
  readonly maxAgentCap: number;
  readonly passes: PassTimingMicros;
}

const clp = (v: number, lo: number, hi: number): number => Math.max(lo, Math.min(hi, v));

export function clampAgentCount(value: number, maxCap = MAX_AGENT_COUNT): number {
  return clp(value, MIN_AGENT_COUNT, clp(maxCap, MIN_AGENT_COUNT, MAX_AGENT_COUNT));
}

export function computeNextAgentCount(
  cur: number,
  totalGpuUs: number,
  integ: number,
  budgetCapUs = TARGET_BUDGET_US,
  maxCap = MAX_AGENT_COUNT,
): { readonly nextAgents: number; readonly nextIntegral: number; readonly throttled: boolean } {
  const sc = budgetCapUs / TARGET_BUDGET_US, ceil = clp(maxCap, MIN_AGENT_COUNT, MAX_AGENT_COUNT);
  const trig = Math.max(80, Math.round(GOVERNOR_TRIGGER_US * sc));
  const setp = Math.max(70, Math.round(GOVERNOR_SETPOINT_US * sc));
  const recv = Math.max(60, Math.round(GOVERNOR_RECOVERY_US * sc));
  if (totalGpuUs > trig) return { nextAgents: clampAgentCount(Math.floor((cur * setp) / totalGpuUs), ceil), nextIntegral: 0, throttled: true };
  if (totalGpuUs > 0 && totalGpuUs < recv && cur < ceil) {
    const ni = Math.min(integ + setp - totalGpuUs, 4096);
    return { nextAgents: clampAgentCount(cur + Math.max(64, Math.floor(ni / 8)), ceil), nextIntegral: ni, throttled: false };
  }
  return { nextAgents: clampAgentCount(cur, ceil), nextIntegral: integ, throttled: false };
}

export class TimestampGovernor {
  private readonly qs: GpuQuerySetLike | null = null;
  private readonly rb: GpuBufferLike | null = null;
  private readonly ring: readonly (GpuBufferLike | null)[] = [null, null, null];
  private readonly busy = [false, false, false];
  private readonly sub = [false, false, false];
  private readonly ps = [...PASS_BUDGETS_US];
  private readonly hw: boolean;
  private fi = 0;
  private ag: number;
  private mc = MAX_AGENT_COUNT;
  private bc = TARGET_BUDGET_US;
  private ig = 0;
  private tu = 0;
  private te = 0;
  private rf = 0;
  private hr = 0;

  public constructor(device: GpuDeviceLike | null, initialAgents = MAX_AGENT_COUNT) {
    this.ag = clampAgentCount(initialAgents, this.mc);
    const ok = Boolean(device?.features?.has("timestamp-query") && device?.createQuerySet);
    this.hw = ok;
    if (ok && device?.createQuerySet) {
      const sz = TIMESTAMP_QUERY_COUNT * 8;
      this.qs = device.createQuerySet({ type: "timestamp", count: TIMESTAMP_QUERY_COUNT });
      this.rb = device.createBuffer({ size: sz, usage: 0x0204 });
      this.ring = [0, 1, 2].map(() => device.createBuffer({ size: sz, usage: 0x0009 }));
    }
  }

  public setLimits(budgetCapUs: number, maxAgentCap: number): void {
    this.bc = clp(Math.round(budgetCapUs), 100, TARGET_BUDGET_US);
    this.mc = clampAgentCount(Math.round(maxAgentCap), MAX_AGENT_COUNT);
    this.ag = clampAgentCount(this.ag, this.mc);
  }

  public isHardwareEnabled(): boolean { return this.hw; }
  public currentAgentCount(): number { return this.ag; }

  public timestampWritesForPass(i: number): GpuPassTimestampWrites | undefined {
    if (!this.hw || !this.qs || i < 0 || i >= PASS_COUNT) return undefined;
    return { querySet: this.qs, beginningOfPassWriteIndex: i * 2, endOfPassWriteIndex: i * 2 + 1 };
  }

  public encodeResolve(enc: GpuCommandEncoderLike): number {
    const sl = this.fi % READBACK_RING_SIZE, stg = this.ring[sl];
    if (this.hw && this.qs && this.rb && enc.resolveQuerySet && stg && !this.busy[sl]) {
      enc.resolveQuerySet(this.qs, 0, TIMESTAMP_QUERY_COUNT, this.rb, 0);
      enc.copyBufferToBuffer(this.rb, 0, stg, 0, TIMESTAMP_QUERY_COUNT * 8);
      this.sub[sl] = true;
    }
    return sl;
  }

  public scheduleReadbackNMinus2(): void {
    const cur = this.fi++;
    if (!this.hw || cur < 2) return;
    const sl = (cur - 2) % READBACK_RING_SIZE, stg = this.ring[sl];
    if (!stg || this.busy[sl] || !this.sub[sl]) return;
    this.busy[sl] = true; this.sub[sl] = false;
    void stg.mapAsync(1).then(() => {
      try { this.ingestHardwareTimestampsNs(new BigUint64Array(stg.getMappedRange(0, TIMESTAMP_QUERY_COUNT * 8))); }
      finally { stg.unmap(); this.busy[sl] = false; }
    }, () => { this.busy[sl] = false; });
  }

  public ingestHardwareTimestampsNs(ts: BigUint64Array): GovernorSnapshot {
    let sum = 0;
    for (let p = 0; p < PASS_COUNT; p += 1) {
      const a = ts[p * 2] ?? 0n, b = ts[p * 2 + 1] ?? a;
      const us = Number(b >= a ? b - a : 0n) / 1000;
      this.ps[p] = us; sum += us;
    }
    this.hr += 1;
    return this.step(sum);
  }

  public ingestSyntheticPassUs(pm: readonly number[]): GovernorSnapshot {
    let sum = 0;
    for (let p = 0; p < PASS_COUNT; p += 1) { const s = Math.max(0, pm[p] ?? 0); this.ps[p] = s; sum += s; }
    return this.step(sum);
  }

  private step(sum: number): GovernorSnapshot {
    this.tu = sum; this.rf += 1;
    const nx = computeNextAgentCount(this.ag, sum, this.ig, this.bc, this.mc);
    this.ag = nx.nextAgents; this.ig = nx.nextIntegral;
    if (nx.throttled) this.te += 1;
    return this.snapshot();
  }

  public snapshot(): GovernorSnapshot {
    const p = this.ps;
    return {
      hardwareTimestampsActive: this.hw && this.hr > 0,
      agentCount: this.ag, totalGpuUs: this.tu,
      frameBudgetPctX10000: Math.round((this.tu / 16666.6667) * 1000000),
      within300UsBudget: this.tu <= this.bc,
      throttleEvents: this.te, readbackFramesCompleted: this.rf,
      hardwareReadbacksCompleted: this.hr,
      budgetCapUs: this.bc, maxAgentCap: this.mc,
      passes: { pass1Us: p[0] ?? 0, pass2Us: p[1] ?? 0, pass3Us: p[2] ?? 0, pass4Us: p[3] ?? 0, pass5Us: p[4] ?? 0, pass6Us: p[5] ?? 0 },
    };
  }

  public destroy(): void {
    this.qs?.destroy(); this.rb?.destroy();
    for (const b of this.ring) b?.destroy();
  }
}