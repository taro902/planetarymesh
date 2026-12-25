export const SAB_MAGIC = 0x504d5342;
export const SAB_ABI_VERSION = 1;
export const SAB_PAGE_SIZE = 4096;
export const SAB_TOTAL_PAGES = 1249;
export const SAB_TOTAL_BYTES = 5115904;

export const CTRL_WORD_MAGIC = 0;
export const CTRL_WORD_ABI_VERSION = 1;
export const CTRL_WORD_PLANE_STATE = 2;
export const CTRL_WORD_SPSC_WRITE_HEAD = 32;
export const CTRL_WORD_SPSC_DROPPED = 33;
export const CTRL_WORD_SPSC_READ_TAIL = 64;
export const CTRL_WORD_FR_WRITE_HEAD = 96;
export const CTRL_WORD_FR_WRAP_COUNT = 97;
export const CTRL_WORD_FR_ANOMALY_FLAG = 98;
export const CTRL_WORD_HIST_ACTIVE_SLOT = 128;
export const CTRL_WORD_HIST_READY_SEQ = 129;
export const CTRL_WORD_COMPUTE_QUANTUM_US = 130;

export const SAB_SPSC_OFFSET = 4096;
export const SAB_FLIGHT_RECORDER_OFFSET = 135168;
export const SAB_PLANE0_OFFSET = 1183744;
export const SAB_PLANE1_OFFSET = 2494464;
export const SAB_PLANE2_OFFSET = 3805184;
export const SAB_PLANE_SIZE = 1310720;

export const INITIAL_PLANE_STATE_WORD = (0) | (1 << 2) | (2 << 4);

export type SabTransportMode = "shared_array_buffer" | "message_channel_fallback";

export interface SabBootstrapHandle {
  readonly mode: SabTransportMode;
  readonly buffer: SharedArrayBuffer | ArrayBuffer;
  readonly ctrlI32: Int32Array;
  readonly bytes: Uint8Array;
}

export interface DecodedPlaneState {
  readonly readPlane: number;
  readonly readyPlane: number;
  readonly writePlane: number;
  readonly dirty: boolean;
  readonly epochSeq: number;
}

export function isSharedArrayBufferAvailable(): boolean {
  const g = globalThis as Record<string, unknown>;
  const isolated = g["crossOriginIsolated"] === true;
  return isolated && typeof SharedArrayBuffer === "function" && typeof Atomics === "object" && Atomics !== null;
}

export function decodePlaneStateWord(raw: number): DecodedPlaneState {
  const u = raw >>> 0;
  return {
    readPlane: u & 3,
    readyPlane: (u >>> 2) & 3,
    writePlane: (u >>> 4) & 3,
    dirty: ((u >>> 6) & 1) !== 0,
    epochSeq: (u >>> 7) & 0x01ffffff,
  };
}

export function isValidPlaneStateWord(raw: number): boolean {
  const s = decodePlaneStateWord(raw);
  return (
    s.readPlane < 3 &&
    s.readyPlane < 3 &&
    s.writePlane < 3 &&
    s.readPlane !== s.readyPlane &&
    s.readPlane !== s.writePlane &&
    s.readyPlane !== s.writePlane
  );
}

export function nextPublishPlaneStateWord(raw: number): number {
  const s = decodePlaneStateWord(raw);
  const nextEpoch = (s.epochSeq + 1) & 0x01ffffff;
  return (
    (s.readPlane) |
    (s.writePlane << 2) |
    (s.readyPlane << 4) |
    (1 << 6) |
    (nextEpoch << 7)
  ) >>> 0;
}

export function nextAcquirePlaneStateWord(raw: number): { next: number; swapped: boolean } {
  const s = decodePlaneStateWord(raw);
  if (!s.dirty) {
    return { next: raw >>> 0, swapped: false };
  }
  const next = (
    (s.readyPlane) |
    (s.readPlane << 2) |
    (s.writePlane << 4) |
    (s.epochSeq << 7)
  ) >>> 0;
  return { next, swapped: true };
}

export function planeByteOffset(planeIndex: number): number {
  if (planeIndex === 0) return SAB_PLANE0_OFFSET;
  if (planeIndex === 1) return SAB_PLANE1_OFFSET;
  return SAB_PLANE2_OFFSET;
}

export function bootstrapSabMemory(forceFallback = false): SabBootstrapHandle {
  const useSab = !forceFallback && isSharedArrayBufferAvailable();
  const buffer: SharedArrayBuffer | ArrayBuffer = useSab
    ? new SharedArrayBuffer(SAB_TOTAL_BYTES)
    : new ArrayBuffer(SAB_TOTAL_BYTES);
  const ctrlI32 = new Int32Array(buffer, 0, SAB_PAGE_SIZE / 4);
  const bytes = new Uint8Array(buffer);
  initializeSabControlWords(ctrlI32, useSab);
  return {
    mode: useSab ? "shared_array_buffer" : "message_channel_fallback",
    buffer,
    ctrlI32,
    bytes,
  };
}

export function attachExistingSab(buffer: SharedArrayBuffer | ArrayBuffer): SabBootstrapHandle {
  if (buffer.byteLength < SAB_TOTAL_BYTES) {
    throw new RangeError(`SAB buffer too small: ${buffer.byteLength} < ${SAB_TOTAL_BYTES}`);
  }
  const isSab = typeof SharedArrayBuffer === "function" && buffer instanceof SharedArrayBuffer;
  return {
    mode: isSab ? "shared_array_buffer" : "message_channel_fallback",
    buffer,
    ctrlI32: new Int32Array(buffer, 0, SAB_PAGE_SIZE / 4),
    bytes: new Uint8Array(buffer),
  };
}

export function initializeSabControlWords(ctrlI32: Int32Array, atomic: boolean): void {
  ctrlI32.fill(0);
  if (atomic) {
    Atomics.store(ctrlI32, CTRL_WORD_PLANE_STATE, INITIAL_PLANE_STATE_WORD | 0);
    Atomics.store(ctrlI32, CTRL_WORD_ABI_VERSION, SAB_ABI_VERSION | 0);
    Atomics.store(ctrlI32, CTRL_WORD_MAGIC, SAB_MAGIC | 0);
  } else {
    ctrlI32[CTRL_WORD_PLANE_STATE] = INITIAL_PLANE_STATE_WORD | 0;
    ctrlI32[CTRL_WORD_ABI_VERSION] = SAB_ABI_VERSION | 0;
    ctrlI32[CTRL_WORD_MAGIC] = SAB_MAGIC | 0;
  }
}

export function validateSabControlWords(ctrlI32: Int32Array, atomic: boolean): boolean {
  const magic = (atomic ? Atomics.load(ctrlI32, CTRL_WORD_MAGIC) : (ctrlI32[CTRL_WORD_MAGIC] ?? 0)) >>> 0;
  const ver = (atomic ? Atomics.load(ctrlI32, CTRL_WORD_ABI_VERSION) : (ctrlI32[CTRL_WORD_ABI_VERSION] ?? 0)) >>> 0;
  const psw = (atomic ? Atomics.load(ctrlI32, CTRL_WORD_PLANE_STATE) : (ctrlI32[CTRL_WORD_PLANE_STATE] ?? 0)) >>> 0;
  return magic === SAB_MAGIC && ver === SAB_ABI_VERSION && isValidPlaneStateWord(psw);
}

export function waitFreeAcquireReadPlane(handle: SabBootstrapHandle): {
  readPlane: number;
  swapped: boolean;
  epochSeq: number;
} {
  const atomic = handle.mode === "shared_array_buffer";
  if (!atomic) {
    const raw = (handle.ctrlI32[CTRL_WORD_PLANE_STATE] ?? INITIAL_PLANE_STATE_WORD) >>> 0;
    const cur = isValidPlaneStateWord(raw) ? raw : INITIAL_PLANE_STATE_WORD;
    const { next, swapped } = nextAcquirePlaneStateWord(cur);
    if (swapped || cur !== raw) {
      handle.ctrlI32[CTRL_WORD_PLANE_STATE] = next | 0;
    }
    const decoded = decodePlaneStateWord(next);
    return { readPlane: decoded.readPlane, swapped, epochSeq: decoded.epochSeq };
  }

  let cur = Atomics.load(handle.ctrlI32, CTRL_WORD_PLANE_STATE) >>> 0;
  for (let attempt = 0; attempt < 8; attempt += 1) {
    const safeCur = isValidPlaneStateWord(cur) ? cur : INITIAL_PLANE_STATE_WORD;
    const { next, swapped } = nextAcquirePlaneStateWord(safeCur);
    if (!swapped && safeCur === cur) {
      const dec = decodePlaneStateWord(safeCur);
      return { readPlane: dec.readPlane, swapped: false, epochSeq: dec.epochSeq };
    }
    const prev = Atomics.compareExchange(handle.ctrlI32, CTRL_WORD_PLANE_STATE, cur | 0, next | 0) >>> 0;
    if (prev === cur) {
      const dec = decodePlaneStateWord(next);
      return { readPlane: dec.readPlane, swapped, epochSeq: dec.epochSeq };
    }
    cur = prev;
  }
  const latest = Atomics.load(handle.ctrlI32, CTRL_WORD_PLANE_STATE) >>> 0;
  const fallback = decodePlaneStateWord(isValidPlaneStateWord(latest) ? latest : INITIAL_PLANE_STATE_WORD);
  return { readPlane: fallback.readPlane, swapped: false, epochSeq: fallback.epochSeq };
}

export function waitFreePublishWritePlane(handle: SabBootstrapHandle): DecodedPlaneState {
  const atomic = handle.mode === "shared_array_buffer";
  if (!atomic) {
    const raw = (handle.ctrlI32[CTRL_WORD_PLANE_STATE] ?? INITIAL_PLANE_STATE_WORD) >>> 0;
    const next = nextPublishPlaneStateWord(isValidPlaneStateWord(raw) ? raw : INITIAL_PLANE_STATE_WORD);
    handle.ctrlI32[CTRL_WORD_PLANE_STATE] = next | 0;
    return decodePlaneStateWord(next);
  }

  let cur = Atomics.load(handle.ctrlI32, CTRL_WORD_PLANE_STATE) >>> 0;
  for (let attempt = 0; attempt < 8; attempt += 1) {
    const next = nextPublishPlaneStateWord(isValidPlaneStateWord(cur) ? cur : INITIAL_PLANE_STATE_WORD);
    const prev = Atomics.compareExchange(handle.ctrlI32, CTRL_WORD_PLANE_STATE, cur | 0, next | 0) >>> 0;
    if (prev === cur) {
      return decodePlaneStateWord(next);
    }
    cur = prev;
  }
  const latest = Atomics.load(handle.ctrlI32, CTRL_WORD_PLANE_STATE) >>> 0;
  return decodePlaneStateWord(isValidPlaneStateWord(latest) ? latest : INITIAL_PLANE_STATE_WORD);
}