export const FLIGHT_RECORDER_BYTE_OFFSET = 135168;
export const FLIGHT_RECORDER_BYTE_LENGTH = 1048576;
export const FLIGHT_RECORDER_BYTE_END = 1183743;
export const FLIGHT_RECORDER_EVENT_BYTES = 64;
export const FLIGHT_RECORDER_EVENT_WORDS = 16;
export const FLIGHT_RECORDER_CAPACITY = 16384;
export const FLIGHT_RECORDER_WINDOW_SEC_X100 = 27307;

export const FlightSubsystem = {
    None: 0,
    DagBft: 1,
    MpcPcg: 2,
    SparseMoe: 3,
    OpfsPost: 4,
    WhirPcd: 5,
    PagedKv: 6,
    PqOnion: 7,
} as const;

export const FlightSeverity = {
    Info: 0,
    Warn: 1,
    Abort: 2,
    Critical: 3,
} as const;

export interface FlightRecorderEvent {
    slotIndex: number;
    frameSeq: number;
    timestampUsLo: number;
    timestampUsHi: number;
    subsystem: number;
    severity: number;
    epoch: number;
    nodeId: number;
    errorCode: number;
    metricA: number;
    metricB: number;
    gpuUs: number;
    agentCount: number;
    digest0: number;
    digest1: number;
    digest2: number;
    digest3: number;
}

export function createReusableFlightEvent(): FlightRecorderEvent {
    return {
        slotIndex: 0,
        frameSeq: 0,
        timestampUsLo: 0,
        timestampUsHi: 0,
        subsystem: 0,
        severity: 0,
        epoch: 0,
        nodeId: 0,
        errorCode: 0,
        metricA: 0,
        metricB: 0,
        gpuUs: 0,
        agentCount: 0,
        digest0: 0,
        digest1: 0,
        digest2: 0,
        digest3: 0,
    };
}

export class FlightRecorderScrubber {
    private readonly sabI32: Int32Array;
    private readonly atomic: boolean;
    private readonly baseWord: number;
    private readonly scratchEvent: FlightRecorderEvent;
    private paused: boolean;
    private cursorSlot: number;
    private latestWriteSlot: number;

    public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
        const minBytes = FLIGHT_RECORDER_BYTE_OFFSET + FLIGHT_RECORDER_BYTE_LENGTH;
        if (sab.byteLength < minBytes) {
            throw new RangeError("SAB smaller than Flight Recorder region");
        }
        this.sabI32 = new Int32Array(sab);
        this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
        this.baseWord = FLIGHT_RECORDER_BYTE_OFFSET >> 2;
        this.scratchEvent = createReusableFlightEvent();
        this.paused = false;
        this.cursorSlot = 0;
        this.latestWriteSlot = 0;
    }

    private loadI32(idx: number): number {
        return this.atomic ? Atomics.load(this.sabI32, idx) : this.sabI32[idx];
    }

    private loadU32(idx: number): number {
        return this.loadI32(idx) >>> 0;
    }

    private storeI32(idx: number, val: number): void {
        if (this.atomic) {
            Atomics.store(this.sabI32, idx, val | 0);
        } else {
            this.sabI32[idx] = val | 0;
        }
    }

    public writeSlot(slot: number, ev: Omit<FlightRecorderEvent, "slotIndex">): number {
        const wrapped = this.wrapSlot(slot);
        const w = this.baseWord + wrapped * FLIGHT_RECORDER_EVENT_WORDS;
        this.storeI32(w + 1, ev.timestampUsLo);
        this.storeI32(w + 2, ev.timestampUsHi);
        this.storeI32(w + 3, ev.subsystem);
        this.storeI32(w + 4, ev.severity);
        this.storeI32(w + 5, ev.epoch);
        this.storeI32(w + 6, ev.nodeId);
        this.storeI32(w + 7, ev.errorCode);
        this.storeI32(w + 8, ev.metricA);
        this.storeI32(w + 9, ev.metricB);
        this.storeI32(w + 10, ev.gpuUs);
        this.storeI32(w + 11, ev.agentCount);
        this.storeI32(w + 12, ev.digest0);
        this.storeI32(w + 13, ev.digest1);
        this.storeI32(w + 14, ev.digest2);
        this.storeI32(w + 15, ev.digest3);
        this.storeI32(w, ev.frameSeq);
        return wrapped;
    }

    public isPaused(): boolean {
        return this.paused;
    }

    public currentCursor(): number {
        return this.cursorSlot;
    }

    public pauseAt(slot: number): void {
        this.paused = true;
        this.cursorSlot = this.wrapSlot(slot);
    }

    public pause(): void {
        this.paused = true;
    }

    public resume(): void {
        this.paused = false;
        this.cursorSlot = this.latestWriteSlot;
    }

    public syncHead(writeHeadSlot: number): void {
        this.latestWriteSlot = this.wrapSlot(writeHeadSlot);
        if (!this.paused) {
            this.cursorSlot = this.latestWriteSlot;
        }
    }

    public stepBackward(frames = 1): FlightRecorderEvent {
        this.paused = true;
        const delta = frames > 0 ? frames : 1;
        this.cursorSlot = this.wrapSlot(this.cursorSlot - delta);
        return this.readSlotZeroAlloc(this.cursorSlot, this.scratchEvent);
    }

    public stepForward(frames = 1): FlightRecorderEvent {
        this.paused = true;
        const delta = frames > 0 ? frames : 1;
        this.cursorSlot = this.wrapSlot(this.cursorSlot + delta);
        return this.readSlotZeroAlloc(this.cursorSlot, this.scratchEvent);
    }

    public scrubTo(slot: number): FlightRecorderEvent {
        this.paused = true;
        this.cursorSlot = this.wrapSlot(slot);
        return this.readSlotZeroAlloc(this.cursorSlot, this.scratchEvent);
    }

    public readCurrentZeroAlloc(): FlightRecorderEvent {
        return this.readSlotZeroAlloc(this.cursorSlot, this.scratchEvent);
    }

    public readSlotZeroAlloc(slot: number, dst: FlightRecorderEvent): FlightRecorderEvent {
        const wrapped = this.wrapSlot(slot);
        const w = this.baseWord + wrapped * FLIGHT_RECORDER_EVENT_WORDS;
        dst.slotIndex = wrapped;
        dst.frameSeq = this.loadU32(w);
        dst.timestampUsLo = this.loadU32(w + 1);
        dst.timestampUsHi = this.loadU32(w + 2);
        dst.subsystem = this.loadU32(w + 3);
        dst.severity = this.loadU32(w + 4);
        dst.epoch = this.loadU32(w + 5);
        dst.nodeId = this.loadU32(w + 6);
        dst.errorCode = this.loadU32(w + 7);
        dst.metricA = this.loadI32(w + 8);
        dst.metricB = this.loadI32(w + 9);
        dst.gpuUs = this.loadU32(w + 10);
        dst.agentCount = this.loadU32(w + 11);
        dst.digest0 = this.loadU32(w + 12);
        dst.digest1 = this.loadU32(w + 13);
        dst.digest2 = this.loadU32(w + 14);
        dst.digest3 = this.loadU32(w + 15);
        return dst;
    }

    public findPreviousIncident(
        subsystemMask: number,
        minSeverity: number,
        maxScan = FLIGHT_RECORDER_CAPACITY,
    ): FlightRecorderEvent | null {
        const limit = maxScan < FLIGHT_RECORDER_CAPACITY ? maxScan : FLIGHT_RECORDER_CAPACITY;
        for (let step = 1; step <= limit; step += 1) {
            const candidate = this.wrapSlot(this.cursorSlot - step);
            const ev = this.readSlotZeroAlloc(candidate, this.scratchEvent);
            const bit = ev.subsystem < 31 ? 1 << ev.subsystem : 0;
            if (ev.frameSeq > 0 && (subsystemMask & bit) !== 0 && ev.severity >= minSeverity) {
                this.paused = true;
                this.cursorSlot = candidate;
                return ev;
            }
        }
        return null;
    }

    public collectWindowCopy(startSlot: number, count: number): FlightRecorderEvent[] {
        const bounded =
            count < 0 ? 0 : count > FLIGHT_RECORDER_CAPACITY ? FLIGHT_RECORDER_CAPACITY : count;
        const out: FlightRecorderEvent[] = [];
        for (let i = 0; i < bounded; i += 1) {
            const ev = createReusableFlightEvent();
            this.readSlotZeroAlloc(startSlot + i, ev);
            if (ev.frameSeq > 0) {
                out.push(ev);
            }
        }
        return out;
    }

    private wrapSlot(slot: number): number {
        const m = slot % FLIGHT_RECORDER_CAPACITY;
        return m < 0 ? m + FLIGHT_RECORDER_CAPACITY : m;
    }
}