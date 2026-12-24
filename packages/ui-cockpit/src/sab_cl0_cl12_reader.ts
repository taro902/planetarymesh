export const SAB_TOTAL_BYTES = 5_115_904;
export const SAB_CONTROL_PAGE_BYTES = 4_096;
export const SAB_SPSC_OFFSET = 4_096;
export const SAB_SPSC_CAPACITY = 4_096;
export const SAB_SPSC_MASK = 4_095;
export const SAB_SPSC_RECORD_BYTES = 32;
export const SAB_SPSC_RECORD_WORDS = 8;
export const SAB_SPSC_BYTES = 131_072;
export const SAB_FLIGHT_RECORDER_OFFSET = 135_168;
export const SAB_PLANE_OFFSETS: readonly [number, number, number] = [1_183_744, 2_494_464, 3_805_184];
export const SAB_PLANE_BYTES = 1_310_720;
export const SAB_MAX_NODES = 65_536;
export const SAB_MAX_ARCS = 16_384;
export const SAB_PLANE_ARCS_BYTE_OFFSET = SAB_MAX_NODES * 16;

export const SAB_MAGIC_BASE = 0x504d5342;
export const SAB_MAGIC_CL5 = 0x504d4532;
export const SAB_MAGIC_CL9 = 0x504d4533;
export const SAB_ABI_VERSION = 1;

export const CL0_MAGIC = 0;
export const CL0_ABI_VERSION = 1;
export const CL0_PLANE_STATE_WORD = 2;
export const CL1_SPSC_WRITE_HEAD = 32;
export const CL1_SPSC_DROPPED_COUNT = 33;
export const CL2_SPSC_READ_TAIL = 64;
export const CL3_FR_WRITE_HEAD = 96;
export const CL3_FR_WRAP_COUNT = 97;
export const CL3_FR_ANOMALY_FLAG = 98;
export const CL4_HIST_ACTIVE_SLOT = 128;
export const CL4_HIST_READY_SEQ = 129;
export const CL4_COMPUTE_QUANTUM_US = 130;
export const CL5_EXT_MAGIC = 160;
export const CL5_FEATURE_MASK = 161;
export const CL5_ZK_PROOF_EPOCH = 162;
export const CL5_ZK_LAST_VERDICT = 163;
export const CL5_ZK_PROOF_BYTES = 164;
export const CL5_ZK_LOGUP_QUERIES = 165;
export const CL6_JIT_CACHE_KEY_LO = 192;
export const CL6_JIT_CACHE_KEY_HI = 193;
export const CL6_JIT_COMPILE_US = 194;
export const CL6_JIT_CACHE_HITS = 195;
export const CL6_JIT_CACHE_MISSES = 196;
export const CL6_JIT_ACTIVE_TILE_K = 197;
export const CL7_DAG_EPOCH = 224;
export const CL7_DAG_COMMITTED_WAVE = 225;
export const CL7_DAG_COMMITTED_VERTICES = 226;
export const CL7_FROST_QUORUM_SIGNERS = 227;
export const CL7_DAG_EQUIVOCATIONS_SLASHED = 228;
export const CL8_SPEC_ACCEPT_RATE_Q824 = 256;
export const CL8_SPEC_TOKENS_COMMITTED = 257;
export const CL8_OLIA_ACTIVE_PATH = 258;
export const CL8_OLIA_CWND_BYTES = 259;
export const CL8_REMAT_SLABS_USED = 260;
export const CL8_LRC_REPAIRS_LOCAL = 261;
export const CL9_EXT_MAGIC = 288;
export const CL9_EXT_VERSION = 289;
export const CL9_MPC_ACTIVE_SESSIONS = 290;
export const CL9_MPC_RESHARE_ROUNDS = 291;
export const CL9_MPC_MATMULS_AUTH = 292;
export const CL9_MPC_MAC_CHECKS_PASSED = 293;
export const CL9_MPC_MAC_FORGERIES = 294;
export const CL9_MPC_REPLICATION_MISMATCH = 295;
export const CL9_MPC_TX_BYTES_LO = 296;
export const CL9_MPC_TX_BYTES_HI = 297;
export const CL9_MPC_BEAVER_SAVINGS_X = 298;
export const CL10_IVC_LEAF_PROOFS = 320;
export const CL10_IVC_TREE_FOLDS = 321;
export const CL10_IVC_VERIF_PASSED = 322;
export const CL10_IVC_VERIF_FAILED = 323;
export const CL10_IVC_HIGHEST_EPOCH_LO = 324;
export const CL10_IVC_HIGHEST_EPOCH_HI = 325;
export const CL10_IVC_LAST_PROOF_BYTES = 326;
export const CL10_IVC_LAST_TREE_DEPTH = 327;
export const CL11_MOE_BATCHES_ROUTED = 352;
export const CL11_MOE_TOKENS_DISPATCHED = 353;
export const CL11_MOE_DROPPED_SLOTS = 354;
export const CL11_MOE_HEDGES_FIRED = 355;
export const CL11_MOE_FAILOVER_RECOVERIES = 356;
export const CL11_MOE_BYZ_SLASHES = 357;
export const CL11_MOE_LATE_DUPS_IGNORED = 358;
export const CL11_MOE_MAX_EXPERT_LOAD = 359;
export const CL11_MOE_AVG_VIVALDI_RTT_US = 360;
export const CL12_INDIRECT_HEAD = 384;
export const CL12_INDIRECT_TAIL = 385;
export const CL12_INDIRECT_DISPATCHED = 386;
export const CL12_INDIRECT_COMPLETED = 387;
export const CL12_INDIRECT_FULL_DROPS = 388;
export const CL12_INDIRECT_ACTIVE_WG = 389;
export const CL12_POST_PASSED = 390;
export const CL12_POST_FAILED = 391;
export const CL12_POST_LAST_LATENCY_US = 392;
export const CL12_POST_SLASHED_PEERS = 393;
export const CL12_POST_CONSECUTIVE_OK = 394;
export const CL12_POST_LRC_REPAIRS = 395;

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

const BASE_KEYS = "planeStateRaw|epoch|spscWriteHead|spscReadTail|spscDroppedCount|frWriteHead|frWrapCount|frAnomalyFlag|histActiveSlot|histReadySeq|computeQuantumUs|mpcTxBytes|ivcHighestEpoch".split("|");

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
const ALL_KEYS = [...BASE_KEYS, ...CL5_MAP.flatMap((x) => x[1]), ...CL9_MAP.flatMap((x) => x[1])];

export function createEmptyTelemetryFrame(): TelemetryFrame {
  const o: Record<string, number | boolean> = {
    validBase: false, validCl5: false, validCl9: false,
    activePlane: 0, readyPlane: 1, writePlane: 2, planeDirty: false, jitActiveTileK: 16,
  };
  for (let i = 0; i < ALL_KEYS.length; i += 1) o[ALL_KEYS[i]] = 0;
  return o as unknown as TelemetryFrame;
}

const clampPlane = (raw: number): 0 | 1 | 2 => { const v = raw & 3; return v === 1 ? 1 : v === 2 ? 2 : 0; };

const BASE_MAP: readonly [number, readonly string[]][] = [
  [32, ["spscWriteHead", "spscDroppedCount"]], [64, ["spscReadTail"]],
  [96, ["frWriteHead", "frWrapCount", "frAnomalyFlag"]], [128, ["histActiveSlot", "histReadySeq", "computeQuantumUs"]],
];
export class SabTelemetryReader {
  private readonly ctrlI32: Int32Array;
  private readonly spscU32: Uint32Array;
  private readonly atomic: boolean;
  private readonly planeNodes: readonly [Uint32Array, Uint32Array, Uint32Array];
  private readonly planeArcs: readonly [Uint32Array, Uint32Array, Uint32Array];

  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < SAB_TOTAL_BYTES) throw new RangeError("SAB byte length below 5115904");
    this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
    this.ctrlI32 = new Int32Array(sab, 0, SAB_CONTROL_PAGE_BYTES / 4);
    this.spscU32 = new Uint32Array(sab, SAB_SPSC_OFFSET, SAB_SPSC_BYTES / 4);
    this.planeNodes = [0, 1, 2].map((p) => new Uint32Array(sab, SAB_PLANE_OFFSETS[p], SAB_MAX_NODES * 4)) as [Uint32Array, Uint32Array, Uint32Array];
    this.planeArcs = [0, 1, 2].map((p) => new Uint32Array(sab, SAB_PLANE_OFFSETS[p] + SAB_PLANE_ARCS_BYTE_OFFSET, SAB_MAX_ARCS * 4)) as [Uint32Array, Uint32Array, Uint32Array];
  }

  private loadU32(i: number): number { return (this.atomic ? Atomics.load(this.ctrlI32, i) : this.ctrlI32[i]) >>> 0; }
  private storeI32(i: number, v: number): void { if (this.atomic) Atomics.store(this.ctrlI32, i, v | 0); else this.ctrlI32[i] = v | 0; }
  private fill(r: Record<string, number | boolean>, mp: readonly [number, readonly string[]][]): void {
    for (const [b, ks] of mp) for (let i = 0; i < ks.length; i += 1) r[ks[i]] = this.loadU32(b + i);
  }

  public readInto(out: TelemetryFrame): boolean {
    out.validBase = this.loadU32(CL0_MAGIC) === SAB_MAGIC_BASE && this.loadU32(CL0_ABI_VERSION) === SAB_ABI_VERSION;
    if (!out.validBase) return false;
    const psw = this.loadU32(CL0_PLANE_STATE_WORD), r = out as unknown as Record<string, number | boolean>;
    out.planeStateRaw = psw; out.activePlane = clampPlane(psw); out.readyPlane = clampPlane(psw >>> 2);
    out.writePlane = clampPlane(psw >>> 4); out.planeDirty = ((psw >>> 6) & 1) !== 0; out.epoch = (psw >>> 7) & 0x01ffffff;
    this.fill(r, BASE_MAP);
    out.validCl5 = this.loadU32(CL5_EXT_MAGIC) === SAB_MAGIC_CL5;
    if (out.validCl5) this.fill(r, CL5_MAP);
    out.validCl9 = this.loadU32(CL9_EXT_MAGIC) === SAB_MAGIC_CL9 && this.loadU32(CL9_EXT_VERSION) === SAB_ABI_VERSION;
    if (out.validCl9) {
      this.fill(r, CL9_MAP);
      out.mpcTxBytes = this.loadU32(CL9_MPC_TX_BYTES_HI) * 4_294_967_296 + this.loadU32(CL9_MPC_TX_BYTES_LO);
      out.ivcHighestEpoch = this.loadU32(CL10_IVC_HIGHEST_EPOCH_HI) * 4_294_967_296 + this.loadU32(CL10_IVC_HIGHEST_EPOCH_LO);
    }
    return true;
  }

  public getPlaneNodesView(plane: 0 | 1 | 2): Uint32Array { return this.planeNodes[plane]; }
  public getPlaneArcsView(plane: 0 | 1 | 2): Uint32Array { return this.planeArcs[plane]; }

  public readNodeRecord(plane: 0 | 1 | 2, nodeIdx: number, dst: Uint32Array): boolean {
    if (nodeIdx < 0 || nodeIdx >= SAB_MAX_NODES || dst.length < 4) return false;
    const base = nodeIdx * 4, v = this.planeNodes[plane];
    for (let i = 0; i < 4; i += 1) dst[i] = v[base + i];
    return true;
  }

  public enqueueSpscCommand(words: readonly [number, number, number, number]): boolean {
    const wh = this.loadU32(CL1_SPSC_WRITE_HEAD), rt = this.loadU32(CL2_SPSC_READ_TAIL);
    if (((wh - rt) >>> 0) >= SAB_SPSC_CAPACITY) {
      this.storeI32(CL1_SPSC_DROPPED_COUNT, ((this.loadU32(CL1_SPSC_DROPPED_COUNT) + 1) >>> 0) | 0);
      return false;
    }
    const base = (wh & SAB_SPSC_MASK) * SAB_SPSC_RECORD_WORDS;
    this.spscU32[base] = 1;
    this.spscU32[base + 1] = 4 | (1 << 16);
    this.spscU32[base + 2] = Math.floor(performance.now() * 1000) >>> 0;
    this.spscU32[base + 3] = 0;
    for (let i = 0; i < 4; i += 1) this.spscU32[base + 4 + i] = words[i] >>> 0;
    this.storeI32(CL1_SPSC_WRITE_HEAD, ((wh + 1) >>> 0) | 0);
    return true;
  }
}
