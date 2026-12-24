export const SAB_TOTAL_BYTES = 5_115_904;
export const SAB_CONTROL_PAGE_BYTES = 4_096;
export const SAB_SPSC_OFFSET = 4_096;
export const SAB_SPSC_CAPACITY = 4_096;
export const SAB_SPSC_MASK = 4_095;
export const SAB_SPSC_RECORD_BYTES = 32;
export const SAB_SPSC_RECORD_WORDS = 8;
export const SAB_SPSC_BYTES = 131_072;
export const SAB_FLIGHT_RECORDER_OFFSET = 135_168;
export const SAB_PLANE_OFFSETS: readonly [number, number, number] = [
  1_183_744,
  2_494_464,
  3_805_184,
];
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
  validBase: boolean;
  validCl5: boolean;
  validCl9: boolean;
  activePlane: 0 | 1 | 2;
  readyPlane: 0 | 1 | 2;
  writePlane: 0 | 1 | 2;
  planeDirty: boolean;
  planeStateRaw: number;
  epoch: number;
  spscWriteHead: number;
  spscReadTail: number;
  spscDroppedCount: number;
  frWriteHead: number;
  frWrapCount: number;
  frAnomalyFlag: number;
  histActiveSlot: number;
  histReadySeq: number;
  computeQuantumUs: number;
  featureMask: number;
  zkProofEpoch: number;
  zkLastVerdict: number;
  zkProofBytes: number;
  zkLogupQueries: number;
  jitCacheKeyLo: number;
  jitCacheKeyHi: number;
  jitCompileUs: number;
  jitCacheHits: number;
  jitCacheMisses: number;
  jitActiveTileK: number;
  dagEpoch: number;
  dagCommittedWave: number;
  dagCommittedVertices: number;
  frostQuorumSigners: number;
  dagEquivocationsSlashed: number;
  specAcceptRateQ824: number;
  specTokensCommitted: number;
  oliaActivePath: number;
  oliaCwndBytes: number;
  rematSlabsUsed: number;
  lrcRepairsLocal: number;
  mpcActiveSessions: number;
  mpcReshareRounds: number;
  mpcMatmulsAuth: number;
  mpcMacChecksPassed: number;
  mpcMacForgeries: number;
  mpcReplicationMismatch: number;
  mpcTxBytes: number;
  mpcBeaverSavingsX: number;
  ivcLeafProofs: number;
  ivcTreeFolds: number;
  ivcVerifPassed: number;
  ivcVerifFailed: number;
  ivcHighestEpoch: number;
  ivcLastProofBytes: number;
  ivcLastTreeDepth: number;
  moeBatchesRouted: number;
  moeTokensDispatched: number;
  moeDroppedSlots: number;
  moeHedgesFired: number;
  moeFailoverRecoveries: number;
  moeByzSlashes: number;
  moeLateDupsIgnored: number;
  moeMaxExpertLoad: number;
  moeAvgVivaldiRttUs: number;
  indirectHead: number;
  indirectTail: number;
  indirectDispatched: number;
  indirectCompleted: number;
  indirectFullDrops: number;
  indirectActiveWg: number;
  postPassed: number;
  postFailed: number;
  postLastLatencyUs: number;
  postSlashedPeers: number;
  postConsecutiveOk: number;
  postLrcRepairs: number;
}

export function createEmptyTelemetryFrame(): TelemetryFrame {
  return {
    validBase: false,
    validCl5: false,
    validCl9: false,
    activePlane: 0,
    readyPlane: 1,
    writePlane: 2,
    planeDirty: false,
    planeStateRaw: 0,
    epoch: 0,
    spscWriteHead: 0,
    spscReadTail: 0,
    spscDroppedCount: 0,
    frWriteHead: 0,
    frWrapCount: 0,
    frAnomalyFlag: 0,
    histActiveSlot: 0,
    histReadySeq: 0,
    computeQuantumUs: 0,
    featureMask: 0,
    zkProofEpoch: 0,
    zkLastVerdict: 0,
    zkProofBytes: 0,
    zkLogupQueries: 0,
    jitCacheKeyLo: 0,
    jitCacheKeyHi: 0,
    jitCompileUs: 0,
    jitCacheHits: 0,
    jitCacheMisses: 0,
    jitActiveTileK: 16,
    dagEpoch: 0,
    dagCommittedWave: 0,
    dagCommittedVertices: 0,
    frostQuorumSigners: 0,
    dagEquivocationsSlashed: 0,
    specAcceptRateQ824: 0,
    specTokensCommitted: 0,
    oliaActivePath: 0,
    oliaCwndBytes: 0,
    rematSlabsUsed: 0,
    lrcRepairsLocal: 0,
    mpcActiveSessions: 0,
    mpcReshareRounds: 0,
    mpcMatmulsAuth: 0,
    mpcMacChecksPassed: 0,
    mpcMacForgeries: 0,
    mpcReplicationMismatch: 0,
    mpcTxBytes: 0,
    mpcBeaverSavingsX: 0,
    ivcLeafProofs: 0,
    ivcTreeFolds: 0,
    ivcVerifPassed: 0,
    ivcVerifFailed: 0,
    ivcHighestEpoch: 0,
    ivcLastProofBytes: 0,
    ivcLastTreeDepth: 0,
    moeBatchesRouted: 0,
    moeTokensDispatched: 0,
    moeDroppedSlots: 0,
    moeHedgesFired: 0,
    moeFailoverRecoveries: 0,
    moeByzSlashes: 0,
    moeLateDupsIgnored: 0,
    moeMaxExpertLoad: 0,
    moeAvgVivaldiRttUs: 0,
    indirectHead: 0,
    indirectTail: 0,
    indirectDispatched: 0,
    indirectCompleted: 0,
    indirectFullDrops: 0,
    indirectActiveWg: 0,
    postPassed: 0,
    postFailed: 0,
    postLastLatencyUs: 0,
    postSlashedPeers: 0,
    postConsecutiveOk: 0,
    postLrcRepairs: 0,
  };
}

function clampPlane(raw: number): 0 | 1 | 2 {
  const v = raw & 3;
  return v === 1 ? 1 : v === 2 ? 2 : 0;
}

export class SabTelemetryReader {
  private readonly ctrlI32: Int32Array;
  private readonly spscU32: Uint32Array;
  private readonly atomic: boolean;
  private readonly planeNodes: readonly [Uint32Array, Uint32Array, Uint32Array];
  private readonly planeArcs: readonly [Uint32Array, Uint32Array, Uint32Array];

  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < SAB_TOTAL_BYTES) {
      throw new RangeError("SAB byte length below 5115904");
    }
    this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
    this.ctrlI32 = new Int32Array(sab, 0, SAB_CONTROL_PAGE_BYTES / 4);
    this.spscU32 = new Uint32Array(sab, SAB_SPSC_OFFSET, SAB_SPSC_BYTES / 4);
    this.planeNodes = [
      new Uint32Array(sab, SAB_PLANE_OFFSETS[0], SAB_MAX_NODES * 4),
      new Uint32Array(sab, SAB_PLANE_OFFSETS[1], SAB_MAX_NODES * 4),
      new Uint32Array(sab, SAB_PLANE_OFFSETS[2], SAB_MAX_NODES * 4),
    ];
    this.planeArcs = [
      new Uint32Array(sab, SAB_PLANE_OFFSETS[0] + SAB_PLANE_ARCS_BYTE_OFFSET, SAB_MAX_ARCS * 4),
      new Uint32Array(sab, SAB_PLANE_OFFSETS[1] + SAB_PLANE_ARCS_BYTE_OFFSET, SAB_MAX_ARCS * 4),
      new Uint32Array(sab, SAB_PLANE_OFFSETS[2] + SAB_PLANE_ARCS_BYTE_OFFSET, SAB_MAX_ARCS * 4),
    ];
  }

  private loadU32(wordIdx: number): number {
    const raw = this.atomic ? Atomics.load(this.ctrlI32, wordIdx) : this.ctrlI32[wordIdx];
    return raw >>> 0;
  }

  private storeI32(wordIdx: number, val: number): void {
    if (this.atomic) {
      Atomics.store(this.ctrlI32, wordIdx, val | 0);
    } else {
      this.ctrlI32[wordIdx] = val | 0;
    }
  }

  public readInto(out: TelemetryFrame): boolean {
    const baseMagic = this.loadU32(CL0_MAGIC);
    out.validBase = baseMagic === SAB_MAGIC_BASE && this.loadU32(CL0_ABI_VERSION) === SAB_ABI_VERSION;
    if (!out.validBase) {
      return false;
    }

    const psw = this.loadU32(CL0_PLANE_STATE_WORD);
    out.planeStateRaw = psw;
    out.activePlane = clampPlane(psw);
    out.readyPlane = clampPlane(psw >>> 2);
    out.writePlane = clampPlane(psw >>> 4);
    out.planeDirty = ((psw >>> 6) & 1) !== 0;
    out.epoch = (psw >>> 7) & 0x01ffffff;

    out.spscWriteHead = this.loadU32(CL1_SPSC_WRITE_HEAD);
    out.spscDroppedCount = this.loadU32(CL1_SPSC_DROPPED_COUNT);
    out.spscReadTail = this.loadU32(CL2_SPSC_READ_TAIL);

    out.frWriteHead = this.loadU32(CL3_FR_WRITE_HEAD);
    out.frWrapCount = this.loadU32(CL3_FR_WRAP_COUNT);
    out.frAnomalyFlag = this.loadU32(CL3_FR_ANOMALY_FLAG);

    out.histActiveSlot = this.loadU32(CL4_HIST_ACTIVE_SLOT);
    out.histReadySeq = this.loadU32(CL4_HIST_READY_SEQ);
    out.computeQuantumUs = this.loadU32(CL4_COMPUTE_QUANTUM_US);

    out.validCl5 = this.loadU32(CL5_EXT_MAGIC) === SAB_MAGIC_CL5;
    if (out.validCl5) {
      out.featureMask = this.loadU32(CL5_FEATURE_MASK);
      out.zkProofEpoch = this.loadU32(CL5_ZK_PROOF_EPOCH);
      out.zkLastVerdict = this.loadU32(CL5_ZK_LAST_VERDICT);
      out.zkProofBytes = this.loadU32(CL5_ZK_PROOF_BYTES);
      out.zkLogupQueries = this.loadU32(CL5_ZK_LOGUP_QUERIES);

      out.jitCacheKeyLo = this.loadU32(CL6_JIT_CACHE_KEY_LO);
      out.jitCacheKeyHi = this.loadU32(CL6_JIT_CACHE_KEY_HI);
      out.jitCompileUs = this.loadU32(CL6_JIT_COMPILE_US);
      out.jitCacheHits = this.loadU32(CL6_JIT_CACHE_HITS);
      out.jitCacheMisses = this.loadU32(CL6_JIT_CACHE_MISSES);
      out.jitActiveTileK = this.loadU32(CL6_JIT_ACTIVE_TILE_K);

      out.dagEpoch = this.loadU32(CL7_DAG_EPOCH);
      out.dagCommittedWave = this.loadU32(CL7_DAG_COMMITTED_WAVE);
      out.dagCommittedVertices = this.loadU32(CL7_DAG_COMMITTED_VERTICES);
      out.frostQuorumSigners = this.loadU32(CL7_FROST_QUORUM_SIGNERS);
      out.dagEquivocationsSlashed = this.loadU32(CL7_DAG_EQUIVOCATIONS_SLASHED);

      out.specAcceptRateQ824 = this.loadU32(CL8_SPEC_ACCEPT_RATE_Q824);
      out.specTokensCommitted = this.loadU32(CL8_SPEC_TOKENS_COMMITTED);
      out.oliaActivePath = this.loadU32(CL8_OLIA_ACTIVE_PATH);
      out.oliaCwndBytes = this.loadU32(CL8_OLIA_CWND_BYTES);
      out.rematSlabsUsed = this.loadU32(CL8_REMAT_SLABS_USED);
      out.lrcRepairsLocal = this.loadU32(CL8_LRC_REPAIRS_LOCAL);
    }

    out.validCl9 =
      this.loadU32(CL9_EXT_MAGIC) === SAB_MAGIC_CL9 &&
      this.loadU32(CL9_EXT_VERSION) === SAB_ABI_VERSION;
    if (out.validCl9) {
      out.mpcActiveSessions = this.loadU32(CL9_MPC_ACTIVE_SESSIONS);
      out.mpcReshareRounds = this.loadU32(CL9_MPC_RESHARE_ROUNDS);
      out.mpcMatmulsAuth = this.loadU32(CL9_MPC_MATMULS_AUTH);
      out.mpcMacChecksPassed = this.loadU32(CL9_MPC_MAC_CHECKS_PASSED);
      out.mpcMacForgeries = this.loadU32(CL9_MPC_MAC_FORGERIES);
      out.mpcReplicationMismatch = this.loadU32(CL9_MPC_REPLICATION_MISMATCH);
      const txLo = this.loadU32(CL9_MPC_TX_BYTES_LO);
      const txHi = this.loadU32(CL9_MPC_TX_BYTES_HI);
      out.mpcTxBytes = txHi * 4_294_967_296 + txLo;
      out.mpcBeaverSavingsX = this.loadU32(CL9_MPC_BEAVER_SAVINGS_X);

      out.ivcLeafProofs = this.loadU32(CL10_IVC_LEAF_PROOFS);
      out.ivcTreeFolds = this.loadU32(CL10_IVC_TREE_FOLDS);
      out.ivcVerifPassed = this.loadU32(CL10_IVC_VERIF_PASSED);
      out.ivcVerifFailed = this.loadU32(CL10_IVC_VERIF_FAILED);
      const ivcLo = this.loadU32(CL10_IVC_HIGHEST_EPOCH_LO);
      const ivcHi = this.loadU32(CL10_IVC_HIGHEST_EPOCH_HI);
      out.ivcHighestEpoch = ivcHi * 4_294_967_296 + ivcLo;
      out.ivcLastProofBytes = this.loadU32(CL10_IVC_LAST_PROOF_BYTES);
      out.ivcLastTreeDepth = this.loadU32(CL10_IVC_LAST_TREE_DEPTH);

      out.moeBatchesRouted = this.loadU32(CL11_MOE_BATCHES_ROUTED);
      out.moeTokensDispatched = this.loadU32(CL11_MOE_TOKENS_DISPATCHED);
      out.moeDroppedSlots = this.loadU32(CL11_MOE_DROPPED_SLOTS);
      out.moeHedgesFired = this.loadU32(CL11_MOE_HEDGES_FIRED);
      out.moeFailoverRecoveries = this.loadU32(CL11_MOE_FAILOVER_RECOVERIES);
      out.moeByzSlashes = this.loadU32(CL11_MOE_BYZ_SLASHES);
      out.moeLateDupsIgnored = this.loadU32(CL11_MOE_LATE_DUPS_IGNORED);
      out.moeMaxExpertLoad = this.loadU32(CL11_MOE_MAX_EXPERT_LOAD);
      out.moeAvgVivaldiRttUs = this.loadU32(CL11_MOE_AVG_VIVALDI_RTT_US);

      out.indirectHead = this.loadU32(CL12_INDIRECT_HEAD);
      out.indirectTail = this.loadU32(CL12_INDIRECT_TAIL);
      out.indirectDispatched = this.loadU32(CL12_INDIRECT_DISPATCHED);
      out.indirectCompleted = this.loadU32(CL12_INDIRECT_COMPLETED);
      out.indirectFullDrops = this.loadU32(CL12_INDIRECT_FULL_DROPS);
      out.indirectActiveWg = this.loadU32(CL12_INDIRECT_ACTIVE_WG);
      out.postPassed = this.loadU32(CL12_POST_PASSED);
      out.postFailed = this.loadU32(CL12_POST_FAILED);
      out.postLastLatencyUs = this.loadU32(CL12_POST_LAST_LATENCY_US);
      out.postSlashedPeers = this.loadU32(CL12_POST_SLASHED_PEERS);
      out.postConsecutiveOk = this.loadU32(CL12_POST_CONSECUTIVE_OK);
      out.postLrcRepairs = this.loadU32(CL12_POST_LRC_REPAIRS);
    }
    return true;
  }

  public getPlaneNodesView(plane: 0 | 1 | 2): Uint32Array {
    return this.planeNodes[plane];
  }

  public getPlaneArcsView(plane: 0 | 1 | 2): Uint32Array {
    return this.planeArcs[plane];
  }

  public readNodeRecord(plane: 0 | 1 | 2, nodeIdx: number, dst: Uint32Array): boolean {
    if (nodeIdx < 0 || nodeIdx >= SAB_MAX_NODES || dst.length < 4) {
      return false;
    }
    const base = nodeIdx * 4;
    const view = this.planeNodes[plane];
    dst[0] = view[base];
    dst[1] = view[base + 1];
    dst[2] = view[base + 2];
    dst[3] = view[base + 3];
    return true;
  }

  public enqueueSpscCommand(words: readonly [number, number, number, number]): boolean {
    const writeHead = this.loadU32(CL1_SPSC_WRITE_HEAD);
    const readTail = this.loadU32(CL2_SPSC_READ_TAIL);
    if (((writeHead - readTail) >>> 0) >= SAB_SPSC_CAPACITY) {
      const dropped = this.loadU32(CL1_SPSC_DROPPED_COUNT);
      this.storeI32(CL1_SPSC_DROPPED_COUNT, ((dropped + 1) >>> 0) | 0);
      return false;
    }
    const slot = writeHead & SAB_SPSC_MASK;
    const base = slot * SAB_SPSC_RECORD_WORDS;
    const nowUs = Math.floor(performance.now() * 1000) >>> 0;
    this.spscU32[base] = 1 | 0;
    this.spscU32[base + 1] = 4 | (1 << 16);
    this.spscU32[base + 2] = nowUs;
    this.spscU32[base + 3] = 0;
    this.spscU32[base + 4] = words[0] >>> 0;
    this.spscU32[base + 5] = words[1] >>> 0;
    this.spscU32[base + 6] = words[2] >>> 0;
    this.spscU32[base + 7] = words[3] >>> 0;
    this.storeI32(CL1_SPSC_WRITE_HEAD, ((writeHead + 1) >>> 0) | 0);
    return true;
  }
}
