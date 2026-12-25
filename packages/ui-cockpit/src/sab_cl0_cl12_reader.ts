export const SAB_TOTAL_BYTES = 5_115_904, SAB_CONTROL_PAGE_BYTES = 4_096, SAB_SPSC_OFFSET = 4_096, SAB_SPSC_CAPACITY = 4_096, SAB_SPSC_MASK = 4_095;
export const SAB_SPSC_RECORD_BYTES = 32, SAB_SPSC_RECORD_WORDS = 8, SAB_SPSC_BYTES = 131_072, SAB_FLIGHT_RECORDER_OFFSET = 135_168;
export const SAB_PLANE_OFFSETS: readonly [number, number, number] = [1_183_744, 2_494_464, 3_805_184];
export const SAB_PLANE_BYTES = 1_310_720, SAB_MAX_NODES = 65_536, SAB_MAX_ARCS = 16_384, SAB_PLANE_ARCS_BYTE_OFFSET = 1_048_576;
export const SAB_MAGIC_BASE = 0x504d5342, SAB_MAGIC_CL5 = 0x504d4532, SAB_MAGIC_CL9 = 0x504d4533, SAB_ABI_VERSION = 1;
export const CL0_MAGIC = 0, CL0_ABI_VERSION = 1, CL0_PLANE_STATE_WORD = 2, CL1_SPSC_WRITE_HEAD = 32, CL1_SPSC_DROPPED_COUNT = 33, CL2_SPSC_READ_TAIL = 64;
export const CL3_FR_WRITE_HEAD = 96, CL3_FR_WRAP_COUNT = 97, CL3_FR_ANOMALY_FLAG = 98, CL4_HIST_ACTIVE_SLOT = 128, CL4_HIST_READY_SEQ = 129, CL4_COMPUTE_QUANTUM_US = 130;
export const CL5_EXT_MAGIC = 160, CL5_FEATURE_MASK = 161, CL5_ZK_PROOF_EPOCH = 162, CL5_ZK_LAST_VERDICT = 163, CL5_ZK_PROOF_BYTES = 164, CL5_ZK_LOGUP_QUERIES = 165;
export const CL6_JIT_CACHE_KEY_LO = 192, CL6_JIT_CACHE_KEY_HI = 193, CL6_JIT_COMPILE_US = 194, CL6_JIT_CACHE_HITS = 195, CL6_JIT_CACHE_MISSES = 196, CL6_JIT_ACTIVE_TILE_K = 197;
export const CL7_DAG_EPOCH = 224, CL7_DAG_COMMITTED_WAVE = 225, CL7_DAG_COMMITTED_VERTICES = 226, CL7_FROST_QUORUM_SIGNERS = 227, CL7_DAG_EQUIVOCATIONS_SLASHED = 228;
export const CL8_SPEC_ACCEPT_RATE_Q824 = 256, CL8_SPEC_TOKENS_COMMITTED = 257, CL8_OLIA_ACTIVE_PATH = 258, CL8_OLIA_CWND_BYTES = 259, CL8_REMAT_SLABS_USED = 260, CL8_LRC_REPAIRS_LOCAL = 261;
export const CL9_EXT_MAGIC = 288, CL9_EXT_VERSION = 289;

export interface TelemetryFrame {
  validBase: boolean; validCl5: boolean; validCl9: boolean;
  activePlane: 0 | 1 | 2; readyPlane: 0 | 1 | 2; writePlane: 0 | 1 | 2;
  planeDirty: boolean; planeStateRaw: number; epoch: number;
  spscWriteHead: number; spscReadTail: number; spscDroppedCount: number;
  frWriteHead: number; frWrapCount: number; frAnomalyFlag: number;
  histActiveSlot: number; histReadySeq: number; computeQuantumUs: number;
  featureMask: number; zkProofEpoch: number; zkLastVerdict: number; zkProofBytes: number; zkLogupQueries: number;
  jitCacheKeyLo: number; jitCacheKeyHi: number; jitCompileUs: number; jitCacheHits: number; jitCacheMisses: number; jitActiveTileK: number;
  dagEpoch: number; dagCommittedWave: number; dagCommittedVertices: number; frostQuorumSigners: number; dagEquivocationsSlashed: number;
  specAcceptRateQ824: number; specTokensCommitted: number; oliaActivePath: number; oliaCwndBytes: number; rematSlabsUsed: number; lrcRepairsLocal: number;
  mpcActiveSessions: number; mpcReshareRounds: number; mpcMatmulsAuth: number; mpcMacChecksPassed: number; mpcMacForgeries: number; mpcReplicationMismatch: number; mpcTxBytes: number; mpcBeaverSavingsX: number;
  ivcLeafProofs: number; ivcTreeFolds: number; ivcVerifPassed: number; ivcVerifFailed: number; ivcHighestEpoch: number; ivcLastProofBytes: number; ivcLastTreeDepth: number;
  moeBatchesRouted: number; moeTokensDispatched: number; moeDroppedSlots: number; moeHedgesFired: number; moeFailoverRecoveries: number; moeByzSlashes: number; moeLateDupsIgnored: number; moeMaxExpertLoad: number; moeAvgVivaldiRttUs: number;
  indirectHead: number; indirectTail: number; indirectDispatched: number; indirectCompleted: number; indirectFullDrops: number; indirectActiveWg: number;
  postPassed: number; postFailed: number; postLastLatencyUs: number; postSlashedPeers: number; postConsecutiveOk: number; postLrcRepairs: number;
}

const CL5_MAP: readonly [number, readonly string[]][] = [
  [161, "featureMask|zkProofEpoch|zkLastVerdict|zkProofBytes|zkLogupQueries".split("|")],
  [192, "jitCacheKeyLo|jitCacheKeyHi|jitCompileUs|jitCacheHits|jitCacheMisses|jitActiveTileK".split("|")],
  [224, "dagEpoch|dagCommittedWave|dagCommittedVertices|frostQuorumSigners|dagEquivocationsSlashed".split("|")],
  [256, "specAcceptRateQ824|specTokensCommitted|oliaActivePath|oliaCwndBytes|rematSlabsUsed|lrcRepairsLocal".split("|")],
];
const CL9_MAP: readonly [number, readonly string[]][] = [
  [290, "mpcActiveSessions|mpcReshareRounds|mpcMatmulsAuth|mpcMacChecksPassed|mpcMacForgeries|mpcReplicationMismatch".split("|")],
  [298, ["mpcBeaverSavingsX"]],
  [320, "ivcLeafProofs|ivcTreeFolds|ivcVerifPassed|ivcVerifFailed".split("|")],
  [326, "ivcLastProofBytes|ivcLastTreeDepth".split("|")],
  [352, "moeBatchesRouted|moeTokensDispatched|moeDroppedSlots|moeHedgesFired|moeFailoverRecoveries|moeByzSlashes|moeLateDupsIgnored|moeMaxExpertLoad|moeAvgVivaldiRttUs".split("|")],
  [384, "indirectHead|indirectTail|indirectDispatched|indirectCompleted|indirectFullDrops|indirectActiveWg|postPassed|postFailed|postLastLatencyUs|postSlashedPeers|postConsecutiveOk|postLrcRepairs".split("|")],
];
const BASE_MAP: readonly [number, readonly string[]][] = [[32, ["spscWriteHead", "spscDroppedCount"]], [64, ["spscReadTail"]], [96, ["frWriteHead", "frWrapCount", "frAnomalyFlag"]], [128, ["histActiveSlot", "histReadySeq", "computeQuantumUs"]]];
const cp = (r: number): 0 | 1 | 2 => { const v = r & 3; return v === 1 ? 1 : v === 2 ? 2 : 0; };
export function createEmptyTelemetryFrame(): TelemetryFrame {
  const o: Record<string, number | boolean> = { validBase: false, validCl5: false, validCl9: false, activePlane: 0, readyPlane: 1, writePlane: 2, planeDirty: false, planeStateRaw: 0, epoch: 0, mpcTxBytes: 0, ivcHighestEpoch: 0 };
  for (const [, ks] of [...BASE_MAP, ...CL5_MAP, ...CL9_MAP]) for (const k of ks) o[k] = 0;
  o.jitActiveTileK = 16; return o as unknown as TelemetryFrame;
}
export class SabTelemetryReader {
  private readonly c: Int32Array; private readonly q: Uint32Array; private readonly at: boolean;
  private readonly pn: readonly [Uint32Array, Uint32Array, Uint32Array]; private readonly pa: readonly [Uint32Array, Uint32Array, Uint32Array];
  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < 5115904) throw new RangeError("SAB byte length below 5115904");
    this.at = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
    this.c = new Int32Array(sab, 0, 1024); this.q = new Uint32Array(sab, 4096, 32768);
    this.pn = [0, 1, 2].map((p) => new Uint32Array(sab, SAB_PLANE_OFFSETS[p], 262144)) as [Uint32Array, Uint32Array, Uint32Array];
    this.pa = [0, 1, 2].map((p) => new Uint32Array(sab, SAB_PLANE_OFFSETS[p] + 1048576, 65536)) as [Uint32Array, Uint32Array, Uint32Array];
  }
  private ld(i: number): number { return (this.at ? Atomics.load(this.c, i) : this.c[i]) >>> 0; }
  private l64(lo: number, hi: number): number {
    let h = this.ld(hi), l = this.ld(lo);
    if (this.at) { const h2 = this.ld(hi); if (h2 !== h) { h = h2; l = this.ld(lo); } }
    return h * 4294967296 + l;
  }
  private fl(r: Record<string, number | boolean>, mp: readonly [number, readonly string[]][]): void {
    for (const [b, ks] of mp) for (let i = 0; i < ks.length; i++) r[ks[i]] = this.ld(b + i);
  }
  public readInto(out: TelemetryFrame): boolean {
    if (!(out.validBase = this.ld(0) === 0x504d5342 && this.ld(1) === 1)) return false;
    const p = this.ld(2), r = out as unknown as Record<string, number | boolean>;
    out.planeStateRaw = p; out.activePlane = cp(p); out.readyPlane = cp(p >>> 2); out.writePlane = cp(p >>> 4); out.planeDirty = ((p >>> 6) & 1) !== 0; out.epoch = (p >>> 7) & 0x1ffffff;
    this.fl(r, BASE_MAP);
    if ((out.validCl5 = this.ld(160) === 0x504d4532)) this.fl(r, CL5_MAP);
    if ((out.validCl9 = this.ld(288) === 0x504d4533 && this.ld(289) === 1)) { this.fl(r, CL9_MAP); out.mpcTxBytes = this.l64(296, 297); out.ivcHighestEpoch = this.l64(324, 325); }
    return true;
  }
  public getPlaneNodesView(p: 0 | 1 | 2): Uint32Array { return this.pn[p]; }
  public getPlaneArcsView(p: 0 | 1 | 2): Uint32Array { return this.pa[p]; }
  public readNodeRecord(p: 0 | 1 | 2, n: number, d: Uint32Array): boolean {
    if (n < 0 || n >= 65536 || d.length < 4) return false;
    for (let i = 0, b = n * 4, v = this.pn[p]; i < 4; i++) d[i] = v[b + i]; return true;
  }
  public enqueueSpscCommand(w: readonly [number, number, number, number]): boolean {
    const wh = this.ld(32), rt = this.ld(64);
    if (((wh - rt) >>> 0) >= 4096) { if (this.at) Atomics.add(this.c, 33, 1); else this.c[33] = ((this.c[33] + 1) >>> 0) | 0; return false; }
    const b = (wh & 4095) * 8, q = this.q; q[b] = 1; q[b + 1] = 65540; q[b + 2] = Math.floor(performance.now() * 1000) >>> 0; q[b + 3] = 0;
    for (let i = 0; i < 4; i++) q[b + 4 + i] = w[i] >>> 0;
    const nw = ((wh + 1) >>> 0) | 0; if (this.at) Atomics.store(this.c, 32, nw); else this.c[32] = nw; return true;
  }
}
