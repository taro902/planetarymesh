import {
  FLIGHT_RECORDER_BYTE_LENGTH, FLIGHT_RECORDER_BYTE_OFFSET, FLIGHT_RECORDER_CAPACITY,
  FLIGHT_RECORDER_EVENT_WORDS, FlightSeverity, createReusableFlightEvent, readFlightSlot,
  wrapFlightSlot, type FlightRecorderEvent,
} from "./flight_recorder_scrubber.js";
import { FNV_OFFSET_BASIS, hashFnvWord } from "./sab_cl17_cl24_reader.js";

const MAX_U32 = 0xffffffff;

export interface UnwrappedRingWindow { startSlot: number; frameCount: number; totalWritten: number; wrapped: boolean; }
export interface AnomalyDelta {
  slotIndex: number; frameSeq: number; severity: number; subsystem: number;
  gpuUsDelta: number; agentCountDelta: number; checksumValid: boolean;
}

export class ForensicReplayEngine {
  private readonly sabI32: Int32Array;
  private readonly atomic: boolean;
  private readonly baseWord = FLIGHT_RECORDER_BYTE_OFFSET >> 2;
  private readonly scratch = createReusableFlightEvent();

  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < FLIGHT_RECORDER_BYTE_OFFSET + FLIGHT_RECORDER_BYTE_LENGTH) throw new RangeError("SAB smaller than Flight Recorder region");
    this.sabI32 = new Int32Array(sab);
    this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
  }

  public unwrapRingCursor(writeHeadSlot: number, wrapCount: number): UnwrappedRingWindow {
    const head = wrapFlightSlot(writeHeadSlot), wraps = wrapCount > 0 ? Math.floor(wrapCount) : 0, wrapped = wraps > 0;
    return { startSlot: wrapped ? head : 0, frameCount: wrapped ? FLIGHT_RECORDER_CAPACITY : head, totalWritten: wraps * FLIGHT_RECORDER_CAPACITY + head, wrapped };
  }

  public seekSlot(slot: number): FlightRecorderEvent {
    return readFlightSlot(this.sabI32, this.atomic, this.baseWord, slot, createReusableFlightEvent());
  }

  public seekByFrameSeq(targetSeq: number): FlightRecorderEvent | null {
    const target = targetSeq >>> 0;
    if (target === 0) return null;
    for (let slot = 0; slot < FLIGHT_RECORDER_CAPACITY; slot += 1) {
      const w = this.baseWord + slot * FLIGHT_RECORDER_EVENT_WORDS;
      const seq = (this.atomic ? Atomics.load(this.sabI32, w) : this.sabI32[w]) >>> 0;
      if (seq === target) return this.seekSlot(slot);
    }
    return null;
  }

  public computeFrameChecksum(ev: FlightRecorderEvent): number {
    let h = FNV_OFFSET_BASIS;
    for (const v of [ev.frameSeq, ev.timestampUsLo, ev.timestampUsHi, ev.subsystem, ev.severity, ev.epoch, ev.nodeId, ev.errorCode, ev.metricA, ev.metricB, ev.gpuUs, ev.agentCount]) h = hashFnvWord(h, v >>> 0);
    return h >>> 0;
  }

  public verifyDigestNonZero(ev: FlightRecorderEvent): boolean {
    return ((ev.digest0 | ev.digest1 | ev.digest2 | ev.digest3) >>> 0) !== 0;
  }

  public verifyFrameIntegrity(ev: FlightRecorderEvent): boolean {
    const u32 = (v: number): boolean => v >= 0 && v <= MAX_U32;
    return ev.frameSeq > 0 && ev.slotIndex >= 0 && ev.slotIndex < FLIGHT_RECORDER_CAPACITY &&
      ev.subsystem >= 0 && ev.subsystem <= 63 && ev.severity >= FlightSeverity.Info && ev.severity <= FlightSeverity.Critical &&
      [ev.frameSeq, ev.timestampUsLo, ev.timestampUsHi, ev.epoch, ev.nodeId, ev.errorCode, ev.gpuUs, ev.agentCount].every(u32) &&
      Number.isFinite(ev.metricA) && Number.isFinite(ev.metricB) && this.verifyDigestNonZero(ev);
  }

  public extractAnomalyDeltas(startSlot: number, count: number, minSeverity: number): AnomalyDelta[] {
    const lim = Math.max(0, Math.min(FLIGHT_RECORDER_CAPACITY, Math.floor(count)));
    const deltas: AnomalyDelta[] = [];
    let pGpu = 0, pAg = 0, hasPrev = false;
    for (let i = 0; i < lim; i += 1) {
      const ev = readFlightSlot(this.sabI32, this.atomic, this.baseWord, startSlot + i, this.scratch);
      if (ev.frameSeq === 0) continue;
      const gD = hasPrev ? ev.gpuUs - pGpu : 0, aD = hasPrev ? ev.agentCount - pAg : 0;
      pGpu = ev.gpuUs; pAg = ev.agentCount; hasPrev = true;
      if (ev.severity >= minSeverity) {
        deltas.push({ slotIndex: ev.slotIndex, frameSeq: ev.frameSeq, severity: ev.severity, subsystem: ev.subsystem, gpuUsDelta: gD, agentCountDelta: aD, checksumValid: this.verifyFrameIntegrity(ev) });
      }
    }
    return deltas;
  }
}
