export const SAB_TOTAL_BYTES = 5_115_904;
export const SAB_CONTROL_PAGE_BYTES = 4_096;
export const SAB_SPSC_OFFSET = 4_096;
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

export const CL0_MAGIC = 0;
export const CL0_ABI_VERSION = 1;
export const CL0_ACTIVE_PLANE = 2;
export const CL0_ACTIVE_NODES = 3;
export const CL0_ACTIVE_ARCS = 4;
export const CL0_EPOCH_LO = 5;
export const CL0_EPOCH_HI = 6;
export const CL0_TIMER_QUANTUM_US = 7;

export const CL1_SPSC_HEAD = 32;
export const CL1_SPSC_TAIL = 33;

export const CL2_FR_WRITE_CURSOR = 64;

export const CL5_EXT_MAGIC = 160;
export const CL5_ZK_SUMCHECK_PASS = 162;
export const CL5_ZK_LOGUP_PASS = 163;
export const CL5_ZK_FRI_QUERIES = 164;

export const CL6_JIT_KERNELS_COMPILED = 192;
export const CL6_JIT_CACHE_HITS = 193;

export const CL7_DAG_ROUND = 224;
export const CL7_FROST_QUORUM_CERTS = 225;
export const CL7_DAG_EQUIVOCATIONS = 226;

export const CL8_SPEC_ACCEPT_PCT = 256;
export const CL8_OLIA_CWND_KB = 257;
export const CL8_TLSF_FRAG_BPS = 258;
export const CL8_LRC_REPAIRS = 259;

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
  activeNodes: number;
  activeArcs: number;
  epoch: number;
  timerQuantumUs: number;
  zkSumcheckPass: number;
  zkLogupPass: number;
  jitKernelsCompiled: number;
  jitCacheHits: number;
  dagRound: number;
  frostQuorumCerts: number;
  dagEquivocations: number;
  specAcceptPct: number;
  oliaCwndKb: number;
  tlsfFragBps: number;
  lrcRepairs: number;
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
    activeNodes: 0,
    activeArcs: 0,
    epoch: 0,
    timerQuantumUs: 100,
    zkSumcheckPass: 0,
    zkLogupPass: 0,
    jitKernelsCompiled: 0,
    jitCacheHits: 0,
    dagRound: 0,
    frostQuorumCerts: 0,
    dagEquivocations: 0,
    specAcceptPct: 0,
    oliaCwndKb: 0,
    tlsfFragBps: 0,
    lrcRepairs: 0,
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

export class SabTelemetryReader {
  private readonly ctrlI32: Int32Array;
  private readonly spscU32: Uint32Array;
  private readonly planeNodes: readonly [Uint32Array, Uint32Array, Uint32Array];
  private readonly planeArcs: readonly [Uint32Array, Uint32Array, Uint32Array];

  constructor(sab: SharedArrayBuffer) {
    if (sab.byteLength < SAB_TOTAL_BYTES) {
      throw new RangeError("SAB byte length below 5115904");
    }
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

  readInto(out: TelemetryFrame): boolean {
    const c = this.ctrlI32;
    const baseMagic = Atomics.load(c, CL0_MAGIC);
    out.validBase = baseMagic === SAB_MAGIC_BASE && Atomics.load(c, CL0_ABI_VERSION) === 1;
    if (!out.validBase) {
      return false;
    }

    const rawPlane = Atomics.load(c, CL0_ACTIVE_PLANE);
    out.activePlane = rawPlane === 1 ? 1 : rawPlane === 2 ? 2 : 0;
    out.activeNodes = Math.max(0, Math.min(SAB_MAX_NODES, Atomics.load(c, CL0_ACTIVE_NODES)));
    out.activeArcs = Math.max(0, Math.min(SAB_MAX_ARCS, Atomics.load(c, CL0_ACTIVE_ARCS)));
    const epLo = Atomics.load(c, CL0_EPOCH_LO) >>> 0;
    const epHi = Atomics.load(c, CL0_EPOCH_HI) >>> 0;
    out.epoch = epHi * 4_294_967_296 + epLo;
    out.timerQuantumUs = Atomics.load(c, CL0_TIMER_QUANTUM_US) >>> 0;

    out.validCl5 = Atomics.load(c, CL5_EXT_MAGIC) === SAB_MAGIC_CL5;
    if (out.validCl5) {
      out.zkSumcheckPass = Atomics.load(c, CL5_ZK_SUMCHECK_PASS) >>> 0;
      out.zkLogupPass = Atomics.load(c, CL5_ZK_LOGUP_PASS) >>> 0;
      out.jitKernelsCompiled = Atomics.load(c, CL6_JIT_KERNELS_COMPILED) >>> 0;
      out.jitCacheHits = Atomics.load(c, CL6_JIT_CACHE_HITS) >>> 0;
      out.dagRound = Atomics.load(c, CL7_DAG_ROUND) >>> 0;
      out.frostQuorumCerts = Atomics.load(c, CL7_FROST_QUORUM_CERTS) >>> 0;
      out.dagEquivocations = Atomics.load(c, CL7_DAG_EQUIVOCATIONS) >>> 0;
      out.specAcceptPct = Atomics.load(c, CL8_SPEC_ACCEPT_PCT) >>> 0;
      out.oliaCwndKb = Atomics.load(c, CL8_OLIA_CWND_KB) >>> 0;
      out.tlsfFragBps = Atomics.load(c, CL8_TLSF_FRAG_BPS) >>> 0;
      out.lrcRepairs = Atomics.load(c, CL8_LRC_REPAIRS) >>> 0;
    }

    out.validCl9 =
      Atomics.load(c, CL9_EXT_MAGIC) === SAB_MAGIC_CL9 &&
      Atomics.load(c, CL9_EXT_VERSION) === 1;
    if (out.validCl9) {
      out.mpcActiveSessions = Atomics.load(c, CL9_MPC_ACTIVE_SESSIONS) >>> 0;
      out.mpcReshareRounds = Atomics.load(c, CL9_MPC_RESHARE_ROUNDS) >>> 0;
      out.mpcMatmulsAuth = Atomics.load(c, CL9_MPC_MATMULS_AUTH) >>> 0;
      out.mpcMacChecksPassed = Atomics.load(c, CL9_MPC_MAC_CHECKS_PASSED) >>> 0;
      out.mpcMacForgeries = Atomics.load(c, CL9_MPC_MAC_FORGERIES) >>> 0;
      out.mpcReplicationMismatch = Atomics.load(c, CL9_MPC_REPLICATION_MISMATCH) >>> 0;
      const txLo = Atomics.load(c, CL9_MPC_TX_BYTES_LO) >>> 0;
      const txHi = Atomics.load(c, CL9_MPC_TX_BYTES_HI) >>> 0;
      out.mpcTxBytes = txHi * 4_294_967_296 + txLo;
      out.mpcBeaverSavingsX = Atomics.load(c, CL9_MPC_BEAVER_SAVINGS_X) >>> 0;

      out.ivcLeafProofs = Atomics.load(c, CL10_IVC_LEAF_PROOFS) >>> 0;
      out.ivcTreeFolds = Atomics.load(c, CL10_IVC_TREE_FOLDS) >>> 0;
      out.ivcVerifPassed = Atomics.load(c, CL10_IVC_VERIF_PASSED) >>> 0;
      out.ivcVerifFailed = Atomics.load(c, CL10_IVC_VERIF_FAILED) >>> 0;
      const ivcLo = Atomics.load(c, CL10_IVC_HIGHEST_EPOCH_LO) >>> 0;
      const ivcHi = Atomics.load(c, CL10_IVC_HIGHEST_EPOCH_HI) >>> 0;
      out.ivcHighestEpoch = ivcHi * 4_294_967_296 + ivcLo;
      out.ivcLastProofBytes = Atomics.load(c, CL10_IVC_LAST_PROOF_BYTES) >>> 0;
      out.ivcLastTreeDepth = Atomics.load(c, CL10_IVC_LAST_TREE_DEPTH) >>> 0;

      out.moeBatchesRouted = Atomics.load(c, CL11_MOE_BATCHES_ROUTED) >>> 0;
      out.moeTokensDispatched = Atomics.load(c, CL11_MOE_TOKENS_DISPATCHED) >>> 0;
      out.moeDroppedSlots = Atomics.load(c, CL11_MOE_DROPPED_SLOTS) >>> 0;
      out.moeHedgesFired = Atomics.load(c, CL11_MOE_HEDGES_FIRED) >>> 0;
      out.moeFailoverRecoveries = Atomics.load(c, CL11_MOE_FAILOVER_RECOVERIES) >>> 0;
      out.moeByzSlashes = Atomics.load(c, CL11_MOE_BYZ_SLASHES) >>> 0;
      out.moeLateDupsIgnored = Atomics.load(c, CL11_MOE_LATE_DUPS_IGNORED) >>> 0;
      out.moeMaxExpertLoad = Atomics.load(c, CL11_MOE_MAX_EXPERT_LOAD) >>> 0;
      out.moeAvgVivaldiRttUs = Atomics.load(c, CL11_MOE_AVG_VIVALDI_RTT_US) >>> 0;

      out.indirectHead = Atomics.load(c, CL12_INDIRECT_HEAD) >>> 0;
      out.indirectTail = Atomics.load(c, CL12_INDIRECT_TAIL) >>> 0;
      out.indirectDispatched = Atomics.load(c, CL12_INDIRECT_DISPATCHED) >>> 0;
      out.indirectCompleted = Atomics.load(c, CL12_INDIRECT_COMPLETED) >>> 0;
      out.indirectFullDrops = Atomics.load(c, CL12_INDIRECT_FULL_DROPS) >>> 0;
      out.indirectActiveWg = Atomics.load(c, CL12_INDIRECT_ACTIVE_WG) >>> 0;
      out.postPassed = Atomics.load(c, CL12_POST_PASSED) >>> 0;
      out.postFailed = Atomics.load(c, CL12_POST_FAILED) >>> 0;
      out.postLastLatencyUs = Atomics.load(c, CL12_POST_LAST_LATENCY_US) >>> 0;
      out.postSlashedPeers = Atomics.load(c, CL12_POST_SLASHED_PEERS) >>> 0;
      out.postConsecutiveOk = Atomics.load(c, CL12_POST_CONSECUTIVE_OK) >>> 0;
      out.postLrcRepairs = Atomics.load(c, CL12_POST_LRC_REPAIRS) >>> 0;
    }
    return true;
  }

  getPlaneNodesView(plane: 0 | 1 | 2): Uint32Array {
    return this.planeNodes[plane];
  }

  getPlaneArcsView(plane: 0 | 1 | 2): Uint32Array {
    return this.planeArcs[plane];
  }

  readNodeRecord(plane: 0 | 1 | 2, nodeIdx: number, dst: Uint32Array): boolean {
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

  enqueueSpscCommand(words: readonly [number, number, number, number]): boolean {
    const head = Atomics.load(this.ctrlI32, CL1_SPSC_HEAD) >>> 0;
    const tail = Atomics.load(this.ctrlI32, CL1_SPSC_TAIL) >>> 0;
    const slotCount = SAB_SPSC_BYTES / 16;
    if (((tail - head) >>> 0) >= slotCount) {
      return false;
    }
    const slot = tail & (slotCount - 1);
    const base = slot * 4;
    this.spscU32[base] = words[0] >>> 0;
    this.spscU32[base + 1] = words[1] >>> 0;
    this.spscU32[base + 2] = words[2] >>> 0;
    this.spscU32[base + 3] = words[3] >>> 0;
    Atomics.store(this.ctrlI32, CL1_SPSC_TAIL, ((tail + 1) >>> 0) | 0);
    return true;
  }
}
