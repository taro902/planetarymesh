export const FLIGHT_RECORDER_BYTE_OFFSET = 135168, FLIGHT_RECORDER_BYTE_LENGTH = 1048576, FLIGHT_RECORDER_BYTE_END = 1183743;
export const FLIGHT_RECORDER_EVENT_BYTES = 64, FLIGHT_RECORDER_EVENT_WORDS = 16, FLIGHT_RECORDER_CAPACITY = 16384, FLIGHT_RECORDER_WINDOW_SEC_X100 = 27307;
export const FlightSubsystem = { None: 0, DagBft: 1, MpcPcg: 2, SparseMoe: 3, OpfsPost: 4, WhirPcd: 5, PagedKv: 6, PqOnion: 7 } as const;
export const FlightSeverity = { Info: 0, Warn: 1, Abort: 2, Critical: 3 } as const;
export interface FlightRecorderEvent {
  slotIndex: number; frameSeq: number; timestampUsLo: number; timestampUsHi: number;
  subsystem: number; severity: number; epoch: number; nodeId: number; errorCode: number;
  metricA: number; metricB: number; gpuUs: number; agentCount: number;
  digest0: number; digest1: number; digest2: number; digest3: number;
}
const F = "frameSeq|timestampUsLo|timestampUsHi|subsystem|severity|epoch|nodeId|errorCode|metricA|metricB|gpuUs|agentCount|digest0|digest1|digest2|digest3".split("|"), M = Math;
export function createReusableFlightEvent(): FlightRecorderEvent {
  const o: Record<string, number> = { slotIndex: 0 }; for (let i = 0; i < 16; i++) o[F[i]] = 0; return o as unknown as FlightRecorderEvent;
}
export function wrapFlightSlot(s: number): number { if (!Number.isFinite(s)) return 0; const m = M.floor(s) % 16384; return m < 0 ? m + 16384 : m; }
export function readFlightSlot(a: Int32Array, at: boolean, bw: number, s: number, d: FlightRecorderEvent): FlightRecorderEvent {
  const wr = wrapFlightSlot(s), w = bw + wr * 16, r = d as unknown as Record<string, number>; r.slotIndex = wr;
  for (let t = 0; t < (at ? 3 : 1); t++) {
    const q = (at ? Atomics.load(a, w) : a[w]) >>> 0; r[F[0]] = q;
    for (let i = 1; i < 16; i++) { const v = at ? Atomics.load(a, w + i) : a[w + i]; r[F[i]] = i === 8 || i === 9 ? v : v >>> 0; }
    if (!at || ((Atomics.load(a, w) >>> 0) === q)) break;
  }
  return d;
}
export class FlightRecorderScrubber {
  private readonly a: Int32Array; private readonly at: boolean; private readonly bw = 33792;
  private readonly sc = createReusableFlightEvent(); private pz = false; private cu = 0; private lw = 0;
  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < 1183744) throw new RangeError("SAB smaller than Flight Recorder region");
    this.a = new Int32Array(sab); this.at = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
  }
  private st(i: number, v: number): void { if (this.at) Atomics.store(this.a, i, v | 0); else this.a[i] = v | 0; }
  public writeSlot(s: number, ev: Omit<FlightRecorderEvent, "slotIndex">): number {
    const wr = wrapFlightSlot(s), w = this.bw + wr * 16, r = ev as unknown as Record<string, number>;
    for (let i = 1; i < 16; i++) this.st(w + i, r[F[i]]); this.st(w, ev.frameSeq); return wr;
  }
  public isPaused(): boolean { return this.pz; }
  public currentCursor(): number { return this.cu; }
  public pauseAt(s: number): void { this.pz = true; this.cu = wrapFlightSlot(s); }
  public pause(): void { this.pz = true; }
  public resume(): void { this.pz = false; this.cu = this.lw; }
  public syncHead(h: number): void { this.lw = wrapFlightSlot(h); if (!this.pz) this.cu = this.lw; }
  public stepBackward(n = 1): FlightRecorderEvent { return this.scrubTo(this.cu - (Number.isFinite(n) && n > 0 ? n : 1)); }
  public stepForward(n = 1): FlightRecorderEvent { return this.scrubTo(this.cu + (Number.isFinite(n) && n > 0 ? n : 1)); }
  public scrubTo(s: number): FlightRecorderEvent { this.pz = true; this.cu = wrapFlightSlot(s); return this.readSlotZeroAlloc(this.cu, this.sc); }
  public readCurrentZeroAlloc(): FlightRecorderEvent { return this.readSlotZeroAlloc(this.cu, this.sc); }
  public readSlotZeroAlloc(s: number, d: FlightRecorderEvent): FlightRecorderEvent { return readFlightSlot(this.a, this.at, this.bw, s, d); }
  public findPreviousIncident(mk: number, ms: number, mx = 16384): FlightRecorderEvent | null {
    const lm = Number.isFinite(mx) && mx > 0 ? M.min(M.floor(mx), 16384) : 0;
    for (let k = 1; k <= lm; k++) {
      const c = wrapFlightSlot(this.cu - k), e = this.readSlotZeroAlloc(c, this.sc);
      if (e.frameSeq > 0 && (mk & (e.subsystem < 31 ? 1 << e.subsystem : 0)) && e.severity >= ms) { this.pz = true; this.cu = c; return e; }
    }
    return null;
  }
  public collectWindowCopy(st: number, n: number): FlightRecorderEvent[] {
    const lm = Number.isFinite(n) ? M.max(0, M.min(16384, M.floor(n))) : 0, o: FlightRecorderEvent[] = [];
    for (let i = 0; i < lm; i++) { const e = createReusableFlightEvent(); this.readSlotZeroAlloc(st + i, e); if (e.frameSeq > 0) o.push(e); }
    return o;
  }
}