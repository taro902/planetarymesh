export const CL17_WORD_OFFSET = 544;
export const CL18_WORD_OFFSET = 576;
export const CL19_WORD_OFFSET = 608;
export const CL20_WORD_OFFSET = 640;
export const CL21_WORD_OFFSET = 672;
export const CL22_WORD_OFFSET = 704;
export const CL23_WORD_OFFSET = 736;
export const CL24_WORD_OFFSET = 768;

export const CL17_MAGIC = 0x504d4d4c;
export const CL18_MAGIC = 0x504d4750;
export const CL19_MAGIC = 0x504d4547;
export const CL20_MAGIC = 0x504d4653;
export const CL21_MAGIC = 0x504d4453;
export const CL22_MAGIC = 0x504d524c;
export const CL23_MAGIC = 0x504d4c46;
export const CL24_MAGIC = 0x504d4c50;

export const CL17_CL24_VERSION = 1;
export const CL_WORDS = 32;
export const CL_CHECKSUM_WORD = 22;

const FNV_OFFSET_BASIS = 0x811c9dc5;
const FNV_PRIME = 0x01000193;

function hashFnvWord(hash: number, word: number): number {
    let h = hash ^ (word & 0xff);
    h = Math.imul(h, FNV_PRIME) >>> 0;
    h ^= (word >>> 8) & 0xff;
    h = Math.imul(h, FNV_PRIME) >>> 0;
    h ^= (word >>> 16) & 0xff;
    h = Math.imul(h, FNV_PRIME) >>> 0;
    h ^= (word >>> 24) & 0xff;
    return Math.imul(h, FNV_PRIME) >>> 0;
}

export function fnv1a32Words(sabI32: Int32Array, base: number, count: number, atomic = false): number {
    let hash = FNV_OFFSET_BASIS;
    for (let i = 0; i < count; i += 1) {
        const w = atomic ? Atomics.load(sabI32, base + i) : sabI32[base + i];
        hash = hashFnvWord(hash, w >>> 0);
    }
    return hash >>> 0;
}

export function writeCl17To24LineWithChecksum(
    sabI32: Int32Array,
    wordOffset: number,
    magic: number,
    payload: readonly number[],
    atomic: boolean,
): number {
    const store = (idx: number, val: number): void => {
        if (atomic) {
            Atomics.store(sabI32, idx, val | 0);
        } else {
            sabI32[idx] = val | 0;
        }
    };
    store(wordOffset, magic);
    store(wordOffset + 1, CL17_CL24_VERSION);
    for (let i = 0; i < 20; i += 1) {
        store(wordOffset + 2 + i, payload[i] ?? 0);
    }
    const csum = fnv1a32Words(sabI32, wordOffset, CL_CHECKSUM_WORD, atomic);
    store(wordOffset + CL_CHECKSUM_WORD, csum);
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

export class SabCl17Cl24Reader {
    private readonly sabI32: Int32Array;
    private readonly atomic: boolean;
    private readonly scratch: Uint32Array;
    private readonly state: Cl17ToCl24Snapshot;

    public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
        if (sab.byteLength < (CL24_WORD_OFFSET + CL_WORDS) * 4) {
            throw new RangeError("SAB buffer too small for CL17-CL24 telemetry");
        }
        this.sabI32 = new Int32Array(sab);
        this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
        this.scratch = new Uint32Array(CL_CHECKSUM_WORD);
        this.state = {
            cl17: {
                valid: false,
                magic: 0,
                version: 0,
                checksumOk: false,
                activeContextKTokens: 0,
                mlaLatentDim: 0,
                mlaRopeDim: 0,
                compressedBytesPerTokenLayer: 0,
                compressionRatioNum: 0,
                compressionRatioDen: 0,
                e8pBitsPerWeightX100: 0,
                e8pRatioVsFp16: 0,
                moeTotalParamsB: 0,
                moeActiveParamsB: 0,
                moeRequired512mibTabs: 0,
                blockTokens: 0,
                blockBytes: 0,
                tCommUs: 0,
                tCompUs: 0,
                overlapHeadroomX100: 0,
                overlapHiddenFlag: 0,
                torusRows: 0,
                torusCols: 0,
                packetsInFlight: 0,
            },
            cl18: {
                valid: false,
                magic: 0,
                version: 0,
                checksumOk: false,
                nttSize: 0,
                nttStages: 0,
                nttWorkgroups: 0,
                sumcheckRounds: 0,
                sumcheckWorkgroups: 0,
                merkleLeaves: 0,
                merkleLevels: 0,
                merkleWorkgroups: 0,
                stagingKib: 0,
                limbsPerFp61: 0,
                gpuProverPassCount: 0,
                zeroDiffVerified: 0,
                lastNttUs: 0,
                lastSumcheckUs: 0,
                lastMerkleUs: 0,
                rootWord0: 0,
                rootWord1: 0,
                rootWord2: 0,
                rootWord3: 0,
                epochId: 0,
            },
            cl19: {
                valid: false,
                magic: 0,
                version: 0,
                checksumOk: false,
                eagle3BranchesM: 0,
                eagle3Gamma: 0,
                eagle3AlphaQ24: 0,
                eagle3PEffQ24: 0,
                eagle3ETreeQ24: 0,
                eagle3SpeedupX100: 0,
                residualMaxLsbError: 0,
                prefillNodesAlive: 0,
                decodeNodesAlive: 0,
                activePrefillSessions: 0,
                activeHandoffSessions: 0,
                activeDecodeSessions: 0,
                totalKvPagesTransferred: 0,
                totalKvPagesLost: 0,
                totalOrphanSessions: 0,
                handoffReroutes: 0,
                lastHandoffFrames: 0,
                maxWireFrameBytes: 0,
                invariantCheckPassed: 0,
                epochId: 0,
            },
            cl20: {
                valid: false,
                magic: 0,
                version: 0,
                checksumOk: false,
                dcfDepth: 0,
                dcfDomainSize: 0,
                onlineRttCount: 0,
                rttReductionFactor: 0,
                siluEvals: 0,
                rsqrtEvals: 0,
                expEvals: 0,
                topkEvals: 0,
                spdzMacChecksPassed: 0,
                spdzMacFailures: 0,
                silentOtBaseCount: 0,
                silentOtExpandedCount: 0,
                dealerlessAuditPassed: 0,
                dealerTrustedFlag: 0,
                lastWireFrameBytes: 0,
                auditDigestW0: 0,
                auditDigestW1: 0,
                auditDigestW2: 0,
                auditDigestW3: 0,
                epochId: 0,
            },
            cl21: {
                valid: false,
                magic: 0,
                version: 0,
                checksumOk: false,
                mldsa65VerifiedCount: 0,
                slhdsa128sVerifiedCount: 0,
                dualPqQuorumCommits: 0,
                sigVerifyFailures: 0,
                loopixRealEmitted: 0,
                loopixDropChaffEmitted: 0,
                loopixLoopChaffEmitted: 0,
                loopixLoopsReturned: 0,
                loopixMixQueueDepth: 0,
                loopixMeanDelayMs: 0,
                loopixLambdaTotalQ24: 0,
                loopixMuMixQ24: 0,
                loopixTrickleAlarm: 0,
                fixedWireFrameBytes: 0,
                mldsaQModulus: 0,
                mldsaZetaRoot: 0,
                slhdsaSigBytes: 0,
                activeValidators: 0,
                quorumThreshold: 0,
                epochId: 0,
            },
            cl22: {
                valid: false,
                magic: 0,
                version: 0,
                checksumOk: false,
                kadKBucketSize: 0,
                kadAlphaParallel: 0,
                kadActivePeers: 0,
                kadNonEmptyBuckets: 0,
                kadLookupHopsLast: 0,
                kadSpofRendezvousBypassed: 0,
                rlnCurrentEpoch: 0,
                rlnSignalsAccepted: 0,
                rlnReplaysIgnored: 0,
                rlnSybilsSlashed: 0,
                rlnSecretsRecovered: 0,
                rlnPrunedBucketEntries: 0,
                rlnBanlistSize: 0,
                lastWireFrameBytes: 0,
                wireKind: 0,
                wireSubkind: 0,
                invariantCheckPassed: 0,
                mldsaIdBoundFlag: 0,
                activeSlashedFlag: 0,
                epochId: 0,
            },
            cl23: {
                valid: false,
                magic: 0,
                version: 0,
                checksumOk: false,
                fusedPipelineStages: 0,
                fusedDispatchCount: 0,
                launchReductionBps: 0,
                megakernelShmemBytes: 0,
                megakernelWgSize: 0,
                coopTileM: 0,
                coopTileN: 0,
                coopTileK: 0,
                xorSwizzleBanks: 0,
                ringQ: 0,
                ringN: 0,
                ajtaiRows: 0,
                ajtaiCols: 0,
                foldArity: 0,
                leavesDepth4: 0,
                gainVs4aryD4: 0,
                lastWireFrameBytes: 0,
                wireKind: 0,
                wireSubkind: 0,
                epochId: 0,
            },
            cl24: {
                valid: false,
                magic: 0,
                version: 0,
                checksumOk: false,
                loraRank: 0,
                loraInDim: 0,
                loraOutDim: 0,
                loraEpoch: 0,
                frozenBaseDigestW0: 0,
                frozenBaseDigestW1: 0,
                frozenBaseInvariantFlag: 0,
                mpcPeerCount: 0,
                mpcByzantineClipped: 0,
                mpcNormCapQ824Hi: 0,
                pirShardCount: 0,
                pirVectorDim: 0,
                pirShardsScannedLast: 0,
                pirIndexBlindFlag: 0,
                lastWireFrameBytes: 0,
                wireKind: 0,
                wireSubkind: 0,
                invariantCheckPassed: 0,
                ragDotScoreLo: 0,
                epochId: 0,
            },
        };
    }

    public pollZeroAlloc(): Cl17ToCl24Snapshot {
        this.readCl17();
        this.readCl18();
        this.readCl19();
        this.readCl20();
        this.readCl21();
        this.readCl22();
        this.readCl23();
        this.readCl24();
        return this.state;
    }

    private loadHeader(base: number, expectedMagic: number, dst: ClHeaderTelemetry): void {
        let hash = FNV_OFFSET_BASIS;
        for (let i = 0; i < CL_CHECKSUM_WORD; i += 1) {
            const raw = this.atomic ? Atomics.load(this.sabI32, base + i) : this.sabI32[base + i];
            const w = raw >>> 0;
            this.scratch[i] = w;
            hash = hashFnvWord(hash, w);
        }
        const storedRaw = this.atomic
            ? Atomics.load(this.sabI32, base + CL_CHECKSUM_WORD)
            : this.sabI32[base + CL_CHECKSUM_WORD];
        const stored = storedRaw >>> 0;
        const magic = this.scratch[0];
        const version = this.scratch[1];
        const checksumOk = stored === (hash >>> 0);
        dst.magic = magic;
        dst.version = version;
        dst.checksumOk = checksumOk;
        dst.valid = magic === expectedMagic && version === CL17_CL24_VERSION && checksumOk;
    }

    private readCl17(): void {
        const c = this.state.cl17;
        const s = this.scratch;
        this.loadHeader(CL17_WORD_OFFSET, CL17_MAGIC, c);
        c.activeContextKTokens = s[2];
        c.mlaLatentDim = s[3];
        c.mlaRopeDim = s[4];
        c.compressedBytesPerTokenLayer = s[5];
        c.compressionRatioNum = s[6];
        c.compressionRatioDen = s[7];
        c.e8pBitsPerWeightX100 = s[8];
        c.e8pRatioVsFp16 = s[9];
        c.moeTotalParamsB = s[10];
        c.moeActiveParamsB = s[11];
        c.moeRequired512mibTabs = s[12];
        c.blockTokens = s[13];
        c.blockBytes = s[14];
        c.tCommUs = s[15];
        c.tCompUs = s[16];
        c.overlapHeadroomX100 = s[17];
        c.overlapHiddenFlag = s[18];
        c.torusRows = s[19];
        c.torusCols = s[20];
        c.packetsInFlight = s[21];
    }

    private readCl18(): void {
        const c = this.state.cl18;
        const s = this.scratch;
        this.loadHeader(CL18_WORD_OFFSET, CL18_MAGIC, c);
        c.nttSize = s[2];
        c.nttStages = s[3];
        c.nttWorkgroups = s[4];
        c.sumcheckRounds = s[5];
        c.sumcheckWorkgroups = s[6];
        c.merkleLeaves = s[7];
        c.merkleLevels = s[8];
        c.merkleWorkgroups = s[9];
        c.stagingKib = s[10];
        c.limbsPerFp61 = s[11];
        c.gpuProverPassCount = s[12];
        c.zeroDiffVerified = s[13];
        c.lastNttUs = s[14];
        c.lastSumcheckUs = s[15];
        c.lastMerkleUs = s[16];
        c.rootWord0 = s[17];
        c.rootWord1 = s[18];
        c.rootWord2 = s[19];
        c.rootWord3 = s[20];
        c.epochId = s[21];
    }

    private readCl19(): void {
        const c = this.state.cl19;
        const s = this.scratch;
        this.loadHeader(CL19_WORD_OFFSET, CL19_MAGIC, c);
        c.eagle3BranchesM = s[2];
        c.eagle3Gamma = s[3];
        c.eagle3AlphaQ24 = s[4];
        c.eagle3PEffQ24 = s[5];
        c.eagle3ETreeQ24 = s[6];
        c.eagle3SpeedupX100 = s[7];
        c.residualMaxLsbError = s[8];
        c.prefillNodesAlive = s[9];
        c.decodeNodesAlive = s[10];
        c.activePrefillSessions = s[11];
        c.activeHandoffSessions = s[12];
        c.activeDecodeSessions = s[13];
        c.totalKvPagesTransferred = s[14];
        c.totalKvPagesLost = s[15];
        c.totalOrphanSessions = s[16];
        c.handoffReroutes = s[17];
        c.lastHandoffFrames = s[18];
        c.maxWireFrameBytes = s[19];
        c.invariantCheckPassed = s[20];
        c.epochId = s[21];
    }

    private readCl20(): void {
        const c = this.state.cl20;
        const s = this.scratch;
        this.loadHeader(CL20_WORD_OFFSET, CL20_MAGIC, c);
        c.dcfDepth = s[2];
        c.dcfDomainSize = s[3];
        c.onlineRttCount = s[4];
        c.rttReductionFactor = s[5];
        c.siluEvals = s[6];
        c.rsqrtEvals = s[7];
        c.expEvals = s[8];
        c.topkEvals = s[9];
        c.spdzMacChecksPassed = s[10];
        c.spdzMacFailures = s[11];
        c.silentOtBaseCount = s[12];
        c.silentOtExpandedCount = s[13];
        c.dealerlessAuditPassed = s[14];
        c.dealerTrustedFlag = s[15];
        c.lastWireFrameBytes = s[16];
        c.auditDigestW0 = s[17];
        c.auditDigestW1 = s[18];
        c.auditDigestW2 = s[19];
        c.auditDigestW3 = s[20];
        c.epochId = s[21];
    }

    private readCl21(): void {
        const c = this.state.cl21;
        const s = this.scratch;
        this.loadHeader(CL21_WORD_OFFSET, CL21_MAGIC, c);
        c.mldsa65VerifiedCount = s[2];
        c.slhdsa128sVerifiedCount = s[3];
        c.dualPqQuorumCommits = s[4];
        c.sigVerifyFailures = s[5];
        c.loopixRealEmitted = s[6];
        c.loopixDropChaffEmitted = s[7];
        c.loopixLoopChaffEmitted = s[8];
        c.loopixLoopsReturned = s[9];
        c.loopixMixQueueDepth = s[10];
        c.loopixMeanDelayMs = s[11];
        c.loopixLambdaTotalQ24 = s[12];
        c.loopixMuMixQ24 = s[13];
        c.loopixTrickleAlarm = s[14];
        c.fixedWireFrameBytes = s[15];
        c.mldsaQModulus = s[16];
        c.mldsaZetaRoot = s[17];
        c.slhdsaSigBytes = s[18];
        c.activeValidators = s[19];
        c.quorumThreshold = s[20];
        c.epochId = s[21];
    }

    private readCl22(): void {
        const c = this.state.cl22;
        const s = this.scratch;
        this.loadHeader(CL22_WORD_OFFSET, CL22_MAGIC, c);
        c.kadKBucketSize = s[2];
        c.kadAlphaParallel = s[3];
        c.kadActivePeers = s[4];
        c.kadNonEmptyBuckets = s[5];
        c.kadLookupHopsLast = s[6];
        c.kadSpofRendezvousBypassed = s[7];
        c.rlnCurrentEpoch = s[8];
        c.rlnSignalsAccepted = s[9];
        c.rlnReplaysIgnored = s[10];
        c.rlnSybilsSlashed = s[11];
        c.rlnSecretsRecovered = s[12];
        c.rlnPrunedBucketEntries = s[13];
        c.rlnBanlistSize = s[14];
        c.lastWireFrameBytes = s[15];
        c.wireKind = s[16];
        c.wireSubkind = s[17];
        c.invariantCheckPassed = s[18];
        c.mldsaIdBoundFlag = s[19];
        c.activeSlashedFlag = s[20];
        c.epochId = s[21];
    }

    private readCl23(): void {
        const c = this.state.cl23;
        const s = this.scratch;
        this.loadHeader(CL23_WORD_OFFSET, CL23_MAGIC, c);
        c.fusedPipelineStages = s[2];
        c.fusedDispatchCount = s[3];
        c.launchReductionBps = s[4];
        c.megakernelShmemBytes = s[5];
        c.megakernelWgSize = s[6];
        c.coopTileM = s[7];
        c.coopTileN = s[8];
        c.coopTileK = s[9];
        c.xorSwizzleBanks = s[10];
        c.ringQ = s[11];
        c.ringN = s[12];
        c.ajtaiRows = s[13];
        c.ajtaiCols = s[14];
        c.foldArity = s[15];
        c.leavesDepth4 = s[16];
        c.gainVs4aryD4 = s[17];
        c.lastWireFrameBytes = s[18];
        c.wireKind = s[19];
        c.wireSubkind = s[20];
        c.epochId = s[21];
    }

    private readCl24(): void {
        const c = this.state.cl24;
        const s = this.scratch;
        this.loadHeader(CL24_WORD_OFFSET, CL24_MAGIC, c);
        c.loraRank = s[2];
        c.loraInDim = s[3];
        c.loraOutDim = s[4];
        c.loraEpoch = s[5];
        c.frozenBaseDigestW0 = s[6];
        c.frozenBaseDigestW1 = s[7];
        c.frozenBaseInvariantFlag = s[8];
        c.mpcPeerCount = s[9];
        c.mpcByzantineClipped = s[10];
        c.mpcNormCapQ824Hi = s[11];
        c.pirShardCount = s[12];
        c.pirVectorDim = s[13];
        c.pirShardsScannedLast = s[14];
        c.pirIndexBlindFlag = s[15];
        c.lastWireFrameBytes = s[16];
        c.wireKind = s[17];
        c.wireSubkind = s[18];
        c.invariantCheckPassed = s[19];
        c.ragDotScoreLo = s[20];
        c.epochId = s[21];
    }
}
