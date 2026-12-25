import type {
  GpuBufferLike, GpuCommandEncoderLike, GpuDeviceLike,
  GpuPassTimestampWrites, GpuQuerySetLike, PassTimingMicros,
} from "./webgpu_types.js";

export const PASS_COUNT = 6, TIMESTAMP_QUERY_COUNT = 12, READBACK_RING_SIZE = 3, TARGET_BUDGET_US = 300;
export const GOVERNOR_TRIGGER_US = 285, GOVERNOR_SETPOINT_US = 270, GOVERNOR_RECOVERY_US = 245, MIN_AGENT_COUNT = 1024, MAX_AGENT_COUNT = 16384;
export const PASS_BUDGETS_US: readonly number[] = [18, 34, 68, 74, 58, 48];

export interface GovernorSnapshot {
  readonly hardwareTimestampsActive: boolean; readonly agentCount: number; readonly totalGpuUs: number;
  readonly frameBudgetPctX10000: number; readonly within300UsBudget: boolean; readonly throttleEvents: number;
  readonly readbackFramesCompleted: number; readonly hardwareReadbacksCompleted: number;
  readonly budgetCapUs: number; readonly maxAgentCap: number; readonly passes: PassTimingMicros;
}

const M = Math, clp = (v: number, a: number, b: number) => (Number.isFinite(v) ? M.max(a, M.min(b, v)) : a);
export const clampAgentCount = (v: number, m = MAX_AGENT_COUNT): number => clp(v, MIN_AGENT_COUNT, clp(m, MIN_AGENT_COUNT, MAX_AGENT_COUNT));
export function computeNextAgentCount(cur: number, gpu: number, ig: number, cap = TARGET_BUDGET_US, mc = MAX_AGENT_COUNT): { readonly nextAgents: number; readonly nextIntegral: number; readonly throttled: boolean } {
  const g = Number.isFinite(gpu) && gpu >= 0 ? gpu : 0, sc = clp(cap, 100, 300) / 300, cl = clp(mc, MIN_AGENT_COUNT, MAX_AGENT_COUNT);
  const tr = M.max(80, M.round(285 * sc)), sp = M.max(70, M.round(270 * sc)), rc = M.max(60, M.round(245 * sc));
  if (g > tr) return { nextAgents: clampAgentCount(M.floor((cur * sp) / g), cl), nextIntegral: 0, throttled: true };
  if (g > 0 && g < rc && cur < cl) { const ni = M.min((Number.isFinite(ig) ? ig : 0) + sp - g, 4096); return { nextAgents: clampAgentCount(cur + M.max(64, M.floor(ni / 8)), cl), nextIntegral: ni, throttled: false }; }
  return { nextAgents: clampAgentCount(cur, cl), nextIntegral: Number.isFinite(ig) ? ig : 0, throttled: false };
}

export class TimestampGovernor {
  private readonly qs: GpuQuerySetLike | null = null; private readonly rb: GpuBufferLike | null = null;
  private readonly ring: readonly (GpuBufferLike | null)[] = [null, null, null];
  private readonly busy = [false, false, false]; private readonly sub = [false, false, false];
  private readonly ps = [...PASS_BUDGETS_US]; private readonly hw: boolean;
  private fi = 0; private ag: number; private mc = MAX_AGENT_COUNT; private bc = 300;
  private ig = 0; private tu = 0; private te = 0; private rf = 0; private hr = 0; private dead = false;
  public constructor(dv: GpuDeviceLike | null, ia = MAX_AGENT_COUNT) {
    this.ag = clampAgentCount(ia, this.mc);
    if ((this.hw = Boolean(dv?.features?.has("timestamp-query") && dv?.createQuerySet)) && dv?.createQuerySet) {
      this.qs = dv.createQuerySet({ type: "timestamp", count: 12 }); this.rb = dv.createBuffer({ size: 96, usage: 0x204 });
      this.ring = [0, 1, 2].map(() => dv.createBuffer({ size: 96, usage: 9 }));
    }
  }
  public setLimits(bc: number, mc: number): void {
    this.bc = clp(M.round(Number.isFinite(bc) ? bc : 300), 100, 300); this.mc = clampAgentCount(M.round(Number.isFinite(mc) ? mc : MAX_AGENT_COUNT), MAX_AGENT_COUNT); this.ag = clampAgentCount(this.ag, this.mc);
  }
  public isHardwareEnabled(): boolean { return this.hw; }
  public currentAgentCount(): number { return this.ag; }
  public timestampWritesForPass(i: number): GpuPassTimestampWrites | undefined {
    return this.hw && !this.dead && this.qs && i >= 0 && i < 6 ? { querySet: this.qs, beginningOfPassWriteIndex: i * 2, endOfPassWriteIndex: i * 2 + 1 } : undefined;
  }
  public encodeResolve(enc: GpuCommandEncoderLike): number {
    const sl = this.fi % 3, st = this.ring[sl];
    if (this.hw && !this.dead && this.qs && this.rb && enc.resolveQuerySet && st && !this.busy[sl]) { enc.resolveQuerySet(this.qs, 0, 12, this.rb, 0); enc.copyBufferToBuffer(this.rb, 0, st, 0, 96); this.sub[sl] = true; }
    return sl;
  }
  public scheduleReadbackNMinus2(): void {
    const c = this.fi++, sl = (c - 2) % 3, st = this.ring[sl];
    if (!this.hw || this.dead || c < 2 || !st || this.busy[sl] || !this.sub[sl]) return;
    this.busy[sl] = true; this.sub[sl] = false;
    void st.mapAsync(1).then(() => {
      if (this.dead) { this.busy[sl] = false; return; }
      try { this.ingestHardwareTimestampsNs(new BigUint64Array(st.getMappedRange(0, 96))); }
      finally { try { st.unmap(); } catch { void 0; } this.busy[sl] = false; }
    }, () => { this.busy[sl] = false; });
  }
  public ingestHardwareTimestampsNs(ts: BigUint64Array): GovernorSnapshot {
    let s = 0; for (let p = 0; p < 6; p++) { const a = ts[p * 2] ?? 0n, b = ts[p * 2 + 1] ?? a; s += this.ps[p] = Number(b >= a ? b - a : 0n) / 1000; }
    this.hr++; return this.step(s);
  }
  public ingestSyntheticPassUs(pm: readonly number[]): GovernorSnapshot {
    let s = 0; for (let p = 0; p < 6; p++) s += this.ps[p] = Number.isFinite(pm[p]) ? M.max(0, pm[p]) : 0;
    return this.step(s);
  }
  private step(s: number): GovernorSnapshot {
    this.tu = s; this.rf++; const nx = computeNextAgentCount(this.ag, s, this.ig, this.bc, this.mc);
    this.ag = nx.nextAgents; this.ig = nx.nextIntegral; if (nx.throttled) this.te++; return this.snapshot();
  }
  public snapshot(): GovernorSnapshot {
    const p = this.ps;
    return { hardwareTimestampsActive: this.hw && this.hr > 0, agentCount: this.ag, totalGpuUs: this.tu, frameBudgetPctX10000: M.round((this.tu / 16666.6667) * 1e6), within300UsBudget: this.tu <= this.bc, throttleEvents: this.te, readbackFramesCompleted: this.rf, hardwareReadbacksCompleted: this.hr, budgetCapUs: this.bc, maxAgentCap: this.mc, passes: { pass1Us: p[0] ?? 0, pass2Us: p[1] ?? 0, pass3Us: p[2] ?? 0, pass4Us: p[3] ?? 0, pass5Us: p[4] ?? 0, pass6Us: p[5] ?? 0 } };
  }
  public destroy(): void { this.dead = true; this.qs?.destroy(); this.rb?.destroy(); for (const b of this.ring) b?.destroy(); }
}