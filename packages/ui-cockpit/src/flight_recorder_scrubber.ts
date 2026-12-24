export const FLIGHT_RECORDER_BYTE_OFFSET = 135168;
export const FLIGHT_RECORDER_BYTE_LENGTH = 1048576;
export const FLIGHT_RECORDER_BYTE_END = 1183743;
export const FLIGHT_RECORDER_EVENT_BYTES = 64;
export const FLIGHT_RECORDER_EVENT_WORDS = 16;
export const FLIGHT_RECORDER_CAPACITY = 16384;
export const FLIGHT_RECORDER_WINDOW_SEC_X100 = 27307;

export const FlightSubsystem = { None: 0, DagBft: 1, MpcPcg: 2, SparseMoe: 3, OpfsPost: 4, WhirPcd: 5, PagedKv: 6, PqOnion: 7 } as const;
export const FlightSeverity = { Info: 0, Warn: 1, Abort: 2, Critical: 3 } as const;

export interface FlightRecorderEvent {
  slotIndex: number; frameSeq: number; timestampUsLo: number; timestampUsHi: number;
  subsystem: number; severity: number; epoch: number; nodeId: number; errorCode: number;
  metricA: number; metricB: number; gpuUs: number; agentCount: number;
  digest0: number; digest1: number; digest2: number; digest3: number;
}

const F = "frameSeq|timestampUsLo|timestampUsHi|subsystem|severity|epoch|nodeId|errorCode|metricA|metricB|gpuUs|agentCount|digest0|digest1|digest2|digest3".split("|");

export function createReusableFlightEvent(): FlightRecorderEvent {
  const o: Record<string, number> = { slotIndex: 0 };
  for (let i = 0; i < 16; i += 1) o[F[i]] = 0;
  return o as unknown as FlightRecorderEvent;
}

export function wrapFlightSlot(slot: number): number {
  const m = Math.floor(slot) % FLIGHT_RECORDER_CAPACITY;
  return m < 0 ? m + FLIGHT_RECORDER_CAPACITY : m;
}

export function readFlightSlot(sabI32: Int32Array, atomic: boolean, baseWord: number, slot: number, dst: FlightRecorderEvent): FlightRecorderEvent {
  const wr = wrapFlightSlot(slot), w = baseWord + wr * FLIGHT_RECORDER_EVENT_WORDS;
  const r = dst as unknown as Record<string, number>;
  r.slotIndex = wr;
  for (let i = 0; i < 16; i += 1) {
    const v = atomic ? Atomics.load(sabI32, w + i) : sabI32[w + i];
    r[F[i]] = i === 8 || i === 9 ? v : v >>> 0;
  }
  return dst;
}

export class FlightRecorderScrubber {
  private readonly sabI32: Int32Array;
  private readonly atomic: boolean;
  private readonly baseWord = FLIGHT_RECORDER_BYTE_OFFSET >> 2;
  private readonly scratch = createReusableFlightEvent();
  private paused = false;
  private cursorSlot = 0;
  private latestWriteSlot = 0;

  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < FLIGHT_RECORDER_BYTE_OFFSET + FLIGHT_RECORDER_BYTE_LENGTH) throw new RangeError("SAB smaller than Flight Recorder region");
    this.sabI32 = new Int32Array(sab);
    this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
  }

  private st(i: number, v: number): void { if (this.atomic) Atomics.store(this.sabI32, i, v | 0); else this.sabI32[i] = v | 0; }

  public writeSlot(slot: number, ev: Omit<FlightRecorderEvent, "slotIndex">): number {
    const wr = wrapFlightSlot(slot), w = this.baseWord + wr * FLIGHT_RECORDER_EVENT_WORDS;
    const r = ev as unknown as Record<string, number>;
    for (let i = 1; i < 16; i += 1) this.st(w + i, r[F[i]]);
    this.st(w, ev.frameSeq);
    return wr;
  }

  public isPaused(): boolean { return this.paused; }
  public currentCursor(): number { return this.cursorSlot; }
  public pauseAt(slot: number): void { this.paused = true; this.cursorSlot = wrapFlightSlot(slot); }
  public pause(): void { this.paused = true; }
  public resume(): void { this.paused = false; this.cursorSlot = this.latestWriteSlot; }
  public syncHead(head: number): void { this.latestWriteSlot = wrapFlightSlot(head); if (!this.paused) this.cursorSlot = this.latestWriteSlot; }

  public stepBackward(frames = 1): FlightRecorderEvent { return this.scrubTo(this.cursorSlot - (frames > 0 ? frames : 1)); }
  public stepForward(frames = 1): FlightRecorderEvent { return this.scrubTo(this.cursorSlot + (frames > 0 ? frames : 1)); }
  public scrubTo(slot: number): FlightRecorderEvent {
    this.paused = true;
    this.cursorSlot = wrapFlightSlot(slot);
    return this.readSlotZeroAlloc(this.cursorSlot, this.scratch);
  }
  public readCurrentZeroAlloc(): FlightRecorderEvent { return this.readSlotZeroAlloc(this.cursorSlot, this.scratch); }
  public readSlotZeroAlloc(slot: number, dst: FlightRecorderEvent): FlightRecorderEvent {
    return readFlightSlot(this.sabI32, this.atomic, this.baseWord, slot, dst);
  }

  public findPreviousIncident(mask: number, minSev: number, maxScan = FLIGHT_RECORDER_CAPACITY): FlightRecorderEvent | null {
    const lim = Math.min(maxScan, FLIGHT_RECORDER_CAPACITY);
    for (let step = 1; step <= lim; step += 1) {
      const cand = wrapFlightSlot(this.cursorSlot - step);
      const ev = this.readSlotZeroAlloc(cand, this.scratch);
      const bit = ev.subsystem < 31 ? 1 << ev.subsystem : 0;
      if (ev.frameSeq > 0 && (mask & bit) !== 0 && ev.severity >= minSev) {
        this.paused = true;
        this.cursorSlot = cand;
        return ev;
      }
    }
    return null;
  }

  public collectWindowCopy(startSlot: number, count: number): FlightRecorderEvent[] {
    const lim = Math.max(0, Math.min(FLIGHT_RECORDER_CAPACITY, count)), out: FlightRecorderEvent[] = [];
    for (let i = 0; i < lim; i += 1) {
      const ev = createReusableFlightEvent();
      this.readSlotZeroAlloc(startSlot + i, ev);
      if (ev.frameSeq > 0) out.push(ev);
    }
    return out;
  }
}