import { createReusableFlightEvent, readFlightSlot, wrapFlightSlot, type FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import { FNV_OFFSET_BASIS, hashFnvWord } from "./sab_cl17_cl24_reader.js";
export interface UnwrappedRingWindow { startSlot: number; frameCount: number; totalWritten: number; wrapped: boolean; }
export interface AnomalyDelta { slotIndex: number; frameSeq: number; severity: number; subsystem: number; gpuUsDelta: number; agentCountDelta: number; checksumValid: boolean; }
export class ForensicReplayEngine {
  private readonly a: Int32Array; private readonly at: boolean; private readonly bw = 33792; private readonly sc = createReusableFlightEvent();
  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < 1183744) throw new RangeError("SAB smaller than Flight Recorder region");
    this.a = new Int32Array(sab); this.at = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
  }
  public unwrapRingCursor(wh: number, wc: number): UnwrappedRingWindow {
    const h = wrapFlightSlot(wh), w = Number.isFinite(wc) && wc > 0 ? Math.floor(wc) : 0;
    return { startSlot: w ? h : 0, frameCount: w ? 16384 : h, totalWritten: w * 16384 + h, wrapped: w > 0 };
  }
  public seekSlot(s: number): FlightRecorderEvent { return readFlightSlot(this.a, this.at, this.bw, s, createReusableFlightEvent()); }
  public seekByFrameSeq(tq: number): FlightRecorderEvent | null {
    const t = tq >>> 0; if (!t) return null;
    for (let s = 0; s < 16384; s++) { const w = this.bw + s * 16; if (((this.at ? Atomics.load(this.a, w) : this.a[w]) >>> 0) === t) { const e = this.seekSlot(s); if (e.frameSeq === t) return e; } }
    return null;
  }
  public computeFrameChecksum(e: FlightRecorderEvent): number {
    let h = FNV_OFFSET_BASIS;
    for (const v of [e.frameSeq, e.timestampUsLo, e.timestampUsHi, e.subsystem, e.severity, e.epoch, e.nodeId, e.errorCode, e.metricA, e.metricB, e.gpuUs, e.agentCount]) h = hashFnvWord(h, v >>> 0);
    return h >>> 0;
  }
  public verifyDigestNonZero(e: FlightRecorderEvent): boolean { return ((e.digest0 | e.digest1 | e.digest2 | e.digest3) >>> 0) !== 0; }
  public verifyFrameIntegrity(e: FlightRecorderEvent): boolean {
    return e.frameSeq > 0 && e.slotIndex >= 0 && e.slotIndex < 16384 && e.subsystem >= 0 && e.subsystem <= 63 && e.severity >= 0 && e.severity <= 3 &&
      [e.frameSeq, e.timestampUsLo, e.timestampUsHi, e.epoch, e.nodeId, e.errorCode, e.gpuUs, e.agentCount].every((v) => v >= 0 && v <= 0xffffffff) &&
      Number.isFinite(e.metricA) && Number.isFinite(e.metricB) && this.verifyDigestNonZero(e);
  }
  public extractAnomalyDeltas(st: number, n: number, ms: number): AnomalyDelta[] {
    const lm = Number.isFinite(n) ? Math.max(0, Math.min(16384, Math.floor(n))) : 0, o: AnomalyDelta[] = [];
    for (let i = 0, pg = 0, pa = 0, hp = false; i < lm; i++) {
      const e = readFlightSlot(this.a, this.at, this.bw, st + i, this.sc); if (!e.frameSeq) continue;
      const gd = hp ? e.gpuUs - pg : 0, ad = hp ? e.agentCount - pa : 0; pg = e.gpuUs; pa = e.agentCount; hp = true;
      if (e.severity >= ms) o.push({ slotIndex: e.slotIndex, frameSeq: e.frameSeq, severity: e.severity, subsystem: e.subsystem, gpuUsDelta: gd, agentCountDelta: ad, checksumValid: this.verifyFrameIntegrity(e) });
    }
    return o;
  }
}
