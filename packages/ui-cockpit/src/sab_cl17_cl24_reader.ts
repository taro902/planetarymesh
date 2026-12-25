export const CL17_WORD_OFFSET = 544, CL18_WORD_OFFSET = 576, CL19_WORD_OFFSET = 608, CL20_WORD_OFFSET = 640, CL21_WORD_OFFSET = 672, CL22_WORD_OFFSET = 704, CL23_WORD_OFFSET = 736, CL24_WORD_OFFSET = 768;
export const CL17_MAGIC = 0x504d4d4c, CL18_MAGIC = 0x504d4750, CL19_MAGIC = 0x504d4547, CL20_MAGIC = 0x504d4653, CL21_MAGIC = 0x504d4453, CL22_MAGIC = 0x504d524c, CL23_MAGIC = 0x504d4c46, CL24_MAGIC = 0x504d4c50;
export const CL17_CL24_VERSION = 1, CL_WORDS = 32, CL_CHECKSUM_WORD = 22, FNV_OFFSET_BASIS = 0x811c9dc5;
const FNV_PRIME = 0x01000193;

export function hashFnvWord(hash: number, word: number): number {
  let h = hash;
  for (let s = 0; s < 32; s += 8) h = Math.imul(h ^ ((word >>> s) & 0xff), FNV_PRIME) >>> 0;
  return h;
}

export function fnv1a32Words(sabI32: Int32Array, base: number, count: number, atomic = false): number {
  let h = FNV_OFFSET_BASIS;
  for (let i = 0; i < count; i++) h = hashFnvWord(h, (atomic ? Atomics.load(sabI32, base + i) : sabI32[base + i]) >>> 0);
  return h >>> 0;
}

export function writeCl17To24LineWithChecksum(
  sabI32: Int32Array,
  wordOffset: number,
  magic: number,
  payload: readonly number[],
  atomic: boolean,
): number {
  const st = (i: number, v: number): void => { if (atomic) Atomics.store(sabI32, i, v | 0); else sabI32[i] = v | 0; };
  st(wordOffset, magic);
  st(wordOffset + 1, CL17_CL24_VERSION);
  for (let i = 0; i < 20; i++) st(wordOffset + 2 + i, payload[i] ?? 0);
  const csum = fnv1a32Words(sabI32, wordOffset, CL_CHECKSUM_WORD, atomic);
  st(wordOffset + CL_CHECKSUM_WORD, csum);
  return csum;
}

export interface ClHeaderTelemetry {
  valid: boolean;
  magic: number;
  version: number;
  checksumOk: boolean;
}

export interface Cl17MlaLatentTelemetry extends ClHeaderTelemetry {
  activeContextKTokens: number;
  mlaLatentDim: number;
  mlaRopeDim: number;
  compressedBytesPerTokenLayer: number;
  compressionRatioNum: number;
  compressionRatioDen: number;
  e8pBitsPerWeightX100: number;
  e8pRatioVsFp16: number;
  moeTotalParamsB: number;
  moeActiveParamsB: number;
  moeRequired512mibTabs: number;
  blockTokens: number;
  blockBytes: number;
  tCommUs: number;
  tCompUs: number;
  overlapHeadroomX100: number;
  overlapHiddenFlag: number;
  torusRows: number;
  torusCols: number;
  packetsInFlight: number;
}

export interface Cl18WebGpuProverTelemetry extends ClHeaderTelemetry {
  nttSize: number;
  nttStages: number;
  nttWorkgroups: number;
  sumcheckRounds: number;
  sumcheckWorkgroups: number;
  merkleLeaves: number;
  merkleLevels: number;
  merkleWorkgroups: number;
  stagingKib: number;
  limbsPerFp61: number;
  gpuProverPassCount: number;
  zeroDiffVerified: number;
  lastNttUs: number;
  lastSumcheckUs: number;
  lastMerkleUs: number;
  rootWord0: number;
  rootWord1: number;
  rootWord2: number;
  rootWord3: number;
  epochId: number;
}

export interface Cl19EagleDisaggTelemetry extends ClHeaderTelemetry {
  eagle3BranchesM: number;
  eagle3Gamma: number;
  eagle3AlphaQ24: number;
  eagle3PEffQ24: number;
  eagle3ETreeQ24: number;
  eagle3SpeedupX100: number;
  residualMaxLsbError: number;
  prefillNodesAlive: number;
  decodeNodesAlive: number;
  activePrefillSessions: number;
  activeHandoffSessions: number;
  activeDecodeSessions: number;
  totalKvPagesTransferred: number;
  totalKvPagesLost: number;
  totalOrphanSessions: number;
  handoffReroutes: number;
  lastHandoffFrames: number;
  maxWireFrameBytes: number;
  invariantCheckPassed: number;
  epochId: number;
}

export interface Cl20MpcFssTelemetry extends ClHeaderTelemetry {
  dcfDepth: number;
  dcfDomainSize: number;
  onlineRttCount: number;
  rttReductionFactor: number;
  siluEvals: number;
  rsqrtEvals: number;
  expEvals: number;
  topkEvals: number;
  spdzMacChecksPassed: number;
  spdzMacFailures: number;
  silentOtBaseCount: number;
  silentOtExpandedCount: number;
  dealerlessAuditPassed: number;
  dealerTrustedFlag: number;
  lastWireFrameBytes: number;
  auditDigestW0: number;
  auditDigestW1: number;
  auditDigestW2: number;
  auditDigestW3: number;
  epochId: number;
}

export interface Cl21PqSigMixnetTelemetry extends ClHeaderTelemetry {
  mldsa65VerifiedCount: number;
  slhdsa128sVerifiedCount: number;
  dualPqQuorumCommits: number;
  sigVerifyFailures: number;
  loopixRealEmitted: number;
  loopixDropChaffEmitted: number;
  loopixLoopChaffEmitted: number;
  loopixLoopsReturned: number;
  loopixMixQueueDepth: number;
  loopixMeanDelayMs: number;
  loopixLambdaTotalQ24: number;
  loopixMuMixQ24: number;
  loopixTrickleAlarm: number;
  fixedWireFrameBytes: number;
  mldsaQModulus: number;
  mldsaZetaRoot: number;
  slhdsaSigBytes: number;
  activeValidators: number;
  quorumThreshold: number;
  epochId: number;
}

export interface Cl22RlnDhtTelemetry extends ClHeaderTelemetry {
  kadKBucketSize: number;
  kadAlphaParallel: number;
  kadActivePeers: number;
  kadNonEmptyBuckets: number;
  kadLookupHopsLast: number;
  kadSpofRendezvousBypassed: number;
  rlnCurrentEpoch: number;
  rlnSignalsAccepted: number;
  rlnReplaysIgnored: number;
  rlnSybilsSlashed: number;
  rlnSecretsRecovered: number;
  rlnPrunedBucketEntries: number;
  rlnBanlistSize: number;
  lastWireFrameBytes: number;
  wireKind: number;
  wireSubkind: number;
  invariantCheckPassed: number;
  mldsaIdBoundFlag: number;
  activeSlashedFlag: number;
  epochId: number;
}

export interface Cl23LatticePcdTelemetry extends ClHeaderTelemetry {
  fusedPipelineStages: number;
  fusedDispatchCount: number;
  launchReductionBps: number;
  megakernelShmemBytes: number;
  megakernelWgSize: number;
  coopTileM: number;
  coopTileN: number;
  coopTileK: number;
  xorSwizzleBanks: number;
  ringQ: number;
  ringN: number;
  ajtaiRows: number;
  ajtaiCols: number;
  foldArity: number;
  leavesDepth4: number;
  gainVs4aryD4: number;
  lastWireFrameBytes: number;
  wireKind: number;
  wireSubkind: number;
  epochId: number;
}

export interface Cl24LoraPirRagTelemetry extends ClHeaderTelemetry {
  loraRank: number;
  loraInDim: number;
  loraOutDim: number;
  loraEpoch: number;
  frozenBaseDigestW0: number;
  frozenBaseDigestW1: number;
  frozenBaseInvariantFlag: number;
  mpcPeerCount: number;
  mpcByzantineClipped: number;
  mpcNormCapQ824Hi: number;
  pirShardCount: number;
  pirVectorDim: number;
  pirShardsScannedLast: number;
  pirIndexBlindFlag: number;
  lastWireFrameBytes: number;
  wireKind: number;
  wireSubkind: number;
  invariantCheckPassed: number;
  ragDotScoreLo: number;
  epochId: number;
}

export interface Cl17ToCl24Snapshot {
  readonly cl17: Cl17MlaLatentTelemetry;
  readonly cl18: Cl18WebGpuProverTelemetry;
  readonly cl19: Cl19EagleDisaggTelemetry;
  readonly cl20: Cl20MpcFssTelemetry;
  readonly cl21: Cl21PqSigMixnetTelemetry;
  readonly cl22: Cl22RlnDhtTelemetry;
  readonly cl23: Cl23LatticePcdTelemetry;
  readonly cl24: Cl24LoraPirRagTelemetry;
}

const FIELDS: readonly (readonly string[])[] = [
  "activeContextKTokens|mlaLatentDim|mlaRopeDim|compressedBytesPerTokenLayer|compressionRatioNum|compressionRatioDen|e8pBitsPerWeightX100|e8pRatioVsFp16|moeTotalParamsB|moeActiveParamsB|moeRequired512mibTabs|blockTokens|blockBytes|tCommUs|tCompUs|overlapHeadroomX100|overlapHiddenFlag|torusRows|torusCols|packetsInFlight",
  "nttSize|nttStages|nttWorkgroups|sumcheckRounds|sumcheckWorkgroups|merkleLeaves|merkleLevels|merkleWorkgroups|stagingKib|limbsPerFp61|gpuProverPassCount|zeroDiffVerified|lastNttUs|lastSumcheckUs|lastMerkleUs|rootWord0|rootWord1|rootWord2|rootWord3|epochId",
  "eagle3BranchesM|eagle3Gamma|eagle3AlphaQ24|eagle3PEffQ24|eagle3ETreeQ24|eagle3SpeedupX100|residualMaxLsbError|prefillNodesAlive|decodeNodesAlive|activePrefillSessions|activeHandoffSessions|activeDecodeSessions|totalKvPagesTransferred|totalKvPagesLost|totalOrphanSessions|handoffReroutes|lastHandoffFrames|maxWireFrameBytes|invariantCheckPassed|epochId",
  "dcfDepth|dcfDomainSize|onlineRttCount|rttReductionFactor|siluEvals|rsqrtEvals|expEvals|topkEvals|spdzMacChecksPassed|spdzMacFailures|silentOtBaseCount|silentOtExpandedCount|dealerlessAuditPassed|dealerTrustedFlag|lastWireFrameBytes|auditDigestW0|auditDigestW1|auditDigestW2|auditDigestW3|epochId",
  "mldsa65VerifiedCount|slhdsa128sVerifiedCount|dualPqQuorumCommits|sigVerifyFailures|loopixRealEmitted|loopixDropChaffEmitted|loopixLoopChaffEmitted|loopixLoopsReturned|loopixMixQueueDepth|loopixMeanDelayMs|loopixLambdaTotalQ24|loopixMuMixQ24|loopixTrickleAlarm|fixedWireFrameBytes|mldsaQModulus|mldsaZetaRoot|slhdsaSigBytes|activeValidators|quorumThreshold|epochId",
  "kadKBucketSize|kadAlphaParallel|kadActivePeers|kadNonEmptyBuckets|kadLookupHopsLast|kadSpofRendezvousBypassed|rlnCurrentEpoch|rlnSignalsAccepted|rlnReplaysIgnored|rlnSybilsSlashed|rlnSecretsRecovered|rlnPrunedBucketEntries|rlnBanlistSize|lastWireFrameBytes|wireKind|wireSubkind|invariantCheckPassed|mldsaIdBoundFlag|activeSlashedFlag|epochId",
  "fusedPipelineStages|fusedDispatchCount|launchReductionBps|megakernelShmemBytes|megakernelWgSize|coopTileM|coopTileN|coopTileK|xorSwizzleBanks|ringQ|ringN|ajtaiRows|ajtaiCols|foldArity|leavesDepth4|gainVs4aryD4|lastWireFrameBytes|wireKind|wireSubkind|epochId",
  "loraRank|loraInDim|loraOutDim|loraEpoch|frozenBaseDigestW0|frozenBaseDigestW1|frozenBaseInvariantFlag|mpcPeerCount|mpcByzantineClipped|mpcNormCapQ824Hi|pirShardCount|pirVectorDim|pirShardsScannedLast|pirIndexBlindFlag|lastWireFrameBytes|wireKind|wireSubkind|invariantCheckPassed|ragDotScoreLo|epochId",
].map((s) => s.split("|"));

const MAGICS = [CL17_MAGIC, CL18_MAGIC, CL19_MAGIC, CL20_MAGIC, CL21_MAGIC, CL22_MAGIC, CL23_MAGIC, CL24_MAGIC];
const OFFS = [CL17_WORD_OFFSET, CL18_WORD_OFFSET, CL19_WORD_OFFSET, CL20_WORD_OFFSET, CL21_WORD_OFFSET, CL22_WORD_OFFSET, CL23_WORD_OFFSET, CL24_WORD_OFFSET];

const mkL = (ks: readonly string[]): Record<string, number | boolean> => { const o: Record<string, number | boolean> = { valid: false, magic: 0, version: 0, checksumOk: false }; for (let i = 0; i < ks.length; i++) o[ks[i]] = 0; return o; };
export class SabCl17Cl24Reader {
  private readonly a: Int32Array; private readonly at: boolean; private readonly sc = new Uint32Array(22);
  private readonly ls: Record<string, number | boolean>[]; private readonly st: Cl17ToCl24Snapshot;
  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < 3200) throw new RangeError("SAB too small CL17-24");
    this.a = new Int32Array(sab); this.at = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
    const ls = this.ls = FIELDS.map(mkL);
    this.st = { cl17: ls[0], cl18: ls[1], cl19: ls[2], cl20: ls[3], cl21: ls[4], cl22: ls[5], cl23: ls[6], cl24: ls[7] } as unknown as Cl17ToCl24Snapshot;
  }
  public pollZeroAlloc(): Cl17ToCl24Snapshot { for (let k = 0; k < 8; k++) this.rl(OFFS[k], MAGICS[k], this.ls[k], FIELDS[k]); return this.st; }
  private rl(b: number, mg: number, d: Record<string, number | boolean>, ks: readonly string[]): void {
    const s = this.sc; let ok = false;
    for (let t = 0; t < (this.at ? 2 : 1) && !ok; t++) {
      let h = FNV_OFFSET_BASIS;
      for (let i = 0; i < 22; i++) { const w = (this.at ? Atomics.load(this.a, b + i) : this.a[b + i]) >>> 0; h = hashFnvWord(h, s[i] = w); }
      ok = ((this.at ? Atomics.load(this.a, b + 22) : this.a[b + 22]) >>> 0) === (h >>> 0);
    }
    d.magic = s[0]; d.version = s[1]; d.checksumOk = ok; d.valid = s[0] === mg && s[1] === 1 && ok;
    if (ok) for (let i = 0; i < ks.length; i++) d[ks[i]] = s[2 + i];
  }
}
