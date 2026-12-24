import {
    FLIGHT_RECORDER_BYTE_LENGTH,
    FLIGHT_RECORDER_BYTE_OFFSET,
    FLIGHT_RECORDER_CAPACITY,
    FLIGHT_RECORDER_EVENT_WORDS,
    FlightSeverity,
    createReusableFlightEvent,
    type FlightRecorderEvent,
} from "./flight_recorder_scrubber.js";

const FNV_OFFSET_BASIS = 0x811c9dc5;
const FNV_PRIME = 0x01000193;
const MAX_U32 = 0xffffffff;
const MAX_SUBSYSTEM_ID = 63;

function hashWord(hash: number, value: number): number {
    const w = value >>> 0;
    let h = hash ^ (w & 0xff);
    h = Math.imul(h, FNV_PRIME) >>> 0;
    h ^= (w >>> 8) & 0xff;
    h = Math.imul(h, FNV_PRIME) >>> 0;
    h ^= (w >>> 16) & 0xff;
    h = Math.imul(h, FNV_PRIME) >>> 0;
    h ^= (w >>> 24) & 0xff;
    return Math.imul(h, FNV_PRIME) >>> 0;
}

export interface UnwrappedRingWindow {
    startSlot: number;
    frameCount: number;
    totalWritten: number;
    wrapped: boolean;
}

export interface AnomalyDelta {
    slotIndex: number;
    frameSeq: number;
    severity: number;
    subsystem: number;
    gpuUsDelta: number;
    agentCountDelta: number;
    checksumValid: boolean;
}

export class ForensicReplayEngine {
    private readonly sabI32: Int32Array;
    private readonly atomic: boolean;
    private readonly baseWord: number;
    private readonly scratchEvent: FlightRecorderEvent;

    public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
        if (sab.byteLength < FLIGHT_RECORDER_BYTE_OFFSET + FLIGHT_RECORDER_BYTE_LENGTH) {
            throw new RangeError("SAB smaller than Flight Recorder region");
        }
        this.sabI32 = new Int32Array(sab);
        this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
        this.baseWord = FLIGHT_RECORDER_BYTE_OFFSET >> 2;
        this.scratchEvent = createReusableFlightEvent();
    }

    private loadI32(idx: number): number {
        return this.atomic ? Atomics.load(this.sabI32, idx) : this.sabI32[idx];
    }

    private loadU32(idx: number): number {
        return this.loadI32(idx) >>> 0;
    }

    public unwrapRingCursor(writeHeadSlot: number, wrapCount: number): UnwrappedRingWindow {
        const head = this.wrapSlot(writeHeadSlot);
        const wraps = wrapCount > 0 ? Math.floor(wrapCount) : 0;
        const wrapped = wraps > 0;
        return {
            startSlot: wrapped ? head : 0,
            frameCount: wrapped ? FLIGHT_RECORDER_CAPACITY : head,
            totalWritten: wraps * FLIGHT_RECORDER_CAPACITY + head,
            wrapped,
        };
    }

    public seekSlot(slot: number): FlightRecorderEvent {
        return this.readSlotInto(slot, createReusableFlightEvent());
    }

    public seekByFrameSeq(targetSeq: number): FlightRecorderEvent | null {
        const target = targetSeq >>> 0;
        if (target === 0) {
            return null;
        }
        for (let slot = 0; slot < FLIGHT_RECORDER_CAPACITY; slot += 1) {
            const w = this.baseWord + slot * FLIGHT_RECORDER_EVENT_WORDS;
            const seq = this.loadU32(w);
            if (seq === target) {
                return this.readSlotInto(slot, createReusableFlightEvent());
            }
        }
        return null;
    }

    public computeFrameChecksum(ev: FlightRecorderEvent): number {
        let h = FNV_OFFSET_BASIS;
        h = hashWord(h, ev.frameSeq);
        h = hashWord(h, ev.timestampUsLo);
        h = hashWord(h, ev.timestampUsHi);
        h = hashWord(h, ev.subsystem);
        h = hashWord(h, ev.severity);
        h = hashWord(h, ev.epoch);
        h = hashWord(h, ev.nodeId);
        h = hashWord(h, ev.errorCode);
        h = hashWord(h, ev.metricA);
        h = hashWord(h, ev.metricB);
        h = hashWord(h, ev.gpuUs);
        h = hashWord(h, ev.agentCount);
        return h >>> 0;
    }

    public verifyDigestNonZero(ev: FlightRecorderEvent): boolean {
        return ((ev.digest0 | ev.digest1 | ev.digest2 | ev.digest3) >>> 0) !== 0;
    }

    public verifyFrameIntegrity(ev: FlightRecorderEvent): boolean {
        const validSeq = ev.frameSeq > 0 && ev.frameSeq <= MAX_U32;
        const validSlot = ev.slotIndex >= 0 && ev.slotIndex < FLIGHT_RECORDER_CAPACITY;
        const validTime =
            ev.timestampUsLo >= 0 &&
            ev.timestampUsLo <= MAX_U32 &&
            ev.timestampUsHi >= 0 &&
            ev.timestampUsHi <= MAX_U32;
        const validMeta =
            ev.subsystem >= 0 &&
            ev.subsystem <= MAX_SUBSYSTEM_ID &&
            ev.severity >= FlightSeverity.Info &&
            ev.severity <= FlightSeverity.Critical;
        const validBounds =
            ev.epoch >= 0 &&
            ev.epoch <= MAX_U32 &&
            ev.nodeId >= 0 &&
            ev.nodeId <= MAX_U32 &&
            ev.errorCode >= 0 &&
            ev.errorCode <= MAX_U32 &&
            ev.gpuUs >= 0 &&
            ev.gpuUs <= MAX_U32 &&
            ev.agentCount >= 0 &&
            ev.agentCount <= MAX_U32 &&
            Number.isFinite(ev.metricA) &&
            Number.isFinite(ev.metricB);
        return (
            validSeq &&
            validSlot &&
            validTime &&
            validMeta &&
            validBounds &&
            this.verifyDigestNonZero(ev)
        );
    }

    public extractAnomalyDeltas(
        startSlot: number,
        count: number,
        minSeverity: number,
    ): AnomalyDelta[] {
        const bounded =
            count <= 0
                ? 0
                : count > FLIGHT_RECORDER_CAPACITY
                  ? FLIGHT_RECORDER_CAPACITY
                  : Math.floor(count);
        const deltas: AnomalyDelta[] = [];
        let prevGpuUs = 0;
        let prevAgentCount = 0;
        let hasPrev = false;
        for (let i = 0; i < bounded; i += 1) {
            const ev = this.readSlotInto(startSlot + i, this.scratchEvent);
            if (ev.frameSeq === 0) {
                continue;
            }
            const gpuUsDelta = hasPrev ? ev.gpuUs - prevGpuUs : 0;
            const agentCountDelta = hasPrev ? ev.agentCount - prevAgentCount : 0;
            prevGpuUs = ev.gpuUs;
            prevAgentCount = ev.agentCount;
            hasPrev = true;
            if (ev.severity >= minSeverity) {
                deltas.push({
                    slotIndex: ev.slotIndex,
                    frameSeq: ev.frameSeq,
                    severity: ev.severity,
                    subsystem: ev.subsystem,
                    gpuUsDelta,
                    agentCountDelta,
                    checksumValid: this.verifyFrameIntegrity(ev),
                });
            }
        }
        return deltas;
    }

    private readSlotInto(slot: number, dst: FlightRecorderEvent): FlightRecorderEvent {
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

    private wrapSlot(slot: number): number {
        const m = Math.floor(slot) % FLIGHT_RECORDER_CAPACITY;
        return m < 0 ? m + FLIGHT_RECORDER_CAPACITY : m;
    }
}
