export const SAB_TOTAL_BYTES = 5115904;

export const CL13_WORD_OFFSET = 416;
export const CL14_WORD_OFFSET = 448;
export const CL15_WORD_OFFSET = 480;
export const CL16_WORD_OFFSET = 512;

export const CL13_MAGIC = 0x504d4534;
export const CL14_MAGIC = 0x504d484e;
export const CL15_MAGIC = 0x504d544b;
export const CL16_MAGIC = 0x504d5051;
export const CL_VERSION_1 = 1;

export interface Cl13PcgMpcTelemetry {
    valid: boolean;
    magic: number;
    version: number;
    numParties: number;
    dishonestThreshold: number;
    pcgBlocks: number;
    ggmDepth: number;
    seedChunksRx: number;
    oleCorrelationsReady: number;
    triplesConsumed: number;
    macChecksPassed: number;
    abortsTriggered: number;
    culpritParty: number;
    deltaZeroized: boolean;
    prangeIsdBits: number;
    seedBytes: number;
    expandedBytes: number;
}

export interface Cl14WhirPcdTelemetry {
    valid: boolean;
    magic: number;
    version: number;
    nu: number;
    kAry: number;
    degCcs: number;
    powBits: number;
    dagDepth: number;
    coveredLeavesLo: number;
    proofBytes: number;
    dedupMerkleHashes: number;
    whirRounds: number;
    foldsVerified: number;
    tamperRejects: number;
    chunksRx: number;
}

export interface Cl15TernaryKvTelemetry {
    valid: boolean;
    magic: number;
    version: number;
    tritsPerByte: number;
    lut4Entries: number;
    kvBlockTokens: number;
    totalKvBlocks: number;
    allocatedKvBlocks: number;
    activeSequences: number;
    weightReductionX100: number;
    kvReductionX100: number;
    subgroupsEnabled: boolean;
    activeBarriers: number;
    activeShmemElems: number;
    aliasingChecksPassed: number;
}

export interface Cl16PqOnionTelemetry {
    valid: boolean;
    magic: number;
    version: number;
    mlkemHandshakesOk: number;
    ratchetEpochs: number;
    sphinxHops: number;
    sphinxPacketsPeeled: number;
    sphinxMacRejects: number;
    fecK: number;
    fecN: number;
    fecBurstRecoveries: number;
    wifiPathRx: number;
    cellular5gPathRx: number;
}

export interface Cl13ToCl16Snapshot {
    readonly cl13: Cl13PcgMpcTelemetry;
    readonly cl14: Cl14WhirPcdTelemetry;
    readonly cl15: Cl15TernaryKvTelemetry;
    readonly cl16: Cl16PqOnionTelemetry;
}

export class SabCl13Cl16Reader {
    private readonly sabI32: Int32Array;
    private readonly state: Cl13ToCl16Snapshot;

    public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
        if (sab.byteLength < (CL16_WORD_OFFSET + 32) * 4) {
            throw new RangeError("SAB buffer too small for CL13-CL16 telemetry");
        }
        this.sabI32 = new Int32Array(sab);
        this.state = {
            cl13: {
                valid: false,
                magic: 0,
                version: 0,
                numParties: 0,
                dishonestThreshold: 0,
                pcgBlocks: 0,
                ggmDepth: 0,
                seedChunksRx: 0,
                oleCorrelationsReady: 0,
                triplesConsumed: 0,
                macChecksPassed: 0,
                abortsTriggered: 0,
                culpritParty: -1,
                deltaZeroized: false,
                prangeIsdBits: 0,
                seedBytes: 0,
                expandedBytes: 0,
            },
            cl14: {
                valid: false,
                magic: 0,
                version: 0,
                nu: 0,
                kAry: 0,
                degCcs: 0,
                powBits: 0,
                dagDepth: 0,
                coveredLeavesLo: 0,
                proofBytes: 0,
                dedupMerkleHashes: 0,
                whirRounds: 0,
                foldsVerified: 0,
                tamperRejects: 0,
                chunksRx: 0,
            },
            cl15: {
                valid: false,
                magic: 0,
                version: 0,
                tritsPerByte: 0,
                lut4Entries: 0,
                kvBlockTokens: 0,
                totalKvBlocks: 0,
                allocatedKvBlocks: 0,
                activeSequences: 0,
                weightReductionX100: 0,
                kvReductionX100: 0,
                subgroupsEnabled: false,
                activeBarriers: 0,
                activeShmemElems: 0,
                aliasingChecksPassed: 0,
            },
            cl16: {
                valid: false,
                magic: 0,
                version: 0,
                mlkemHandshakesOk: 0,
                ratchetEpochs: 0,
                sphinxHops: 0,
                sphinxPacketsPeeled: 0,
                sphinxMacRejects: 0,
                fecK: 0,
                fecN: 0,
                fecBurstRecoveries: 0,
                wifiPathRx: 0,
                cellular5gPathRx: 0,
            },
        };
    }

    public pollZeroAlloc(): Cl13ToCl16Snapshot {
        this.readCl13();
        this.readCl14();
        this.readCl15();
        this.readCl16();
        return this.state;
    }

    private readCl13(): void {
        const b = CL13_WORD_OFFSET;
        const c = this.state.cl13;
        c.magic = Atomics.load(this.sabI32, b) >>> 0;
        c.version = Atomics.load(this.sabI32, b + 1) >>> 0;
        c.valid = c.magic === CL13_MAGIC && c.version === CL_VERSION_1;
        c.numParties = Atomics.load(this.sabI32, b + 2) >>> 0;
        c.dishonestThreshold = Atomics.load(this.sabI32, b + 3) >>> 0;
        c.pcgBlocks = Atomics.load(this.sabI32, b + 4) >>> 0;
        c.ggmDepth = Atomics.load(this.sabI32, b + 5) >>> 0;
        c.seedChunksRx = Atomics.load(this.sabI32, b + 6) >>> 0;
        c.oleCorrelationsReady = Atomics.load(this.sabI32, b + 7) >>> 0;
        c.triplesConsumed = Atomics.load(this.sabI32, b + 8) >>> 0;
        c.macChecksPassed = Atomics.load(this.sabI32, b + 9) >>> 0;
        c.abortsTriggered = Atomics.load(this.sabI32, b + 10) >>> 0;
        c.culpritParty = Atomics.load(this.sabI32, b + 11);
        c.deltaZeroized = Atomics.load(this.sabI32, b + 12) !== 0;
        c.prangeIsdBits = Atomics.load(this.sabI32, b + 13) >>> 0;
        c.seedBytes = Atomics.load(this.sabI32, b + 14) >>> 0;
        c.expandedBytes = Atomics.load(this.sabI32, b + 15) >>> 0;
    }

    private readCl14(): void {
        const b = CL14_WORD_OFFSET;
        const c = this.state.cl14;
        c.magic = Atomics.load(this.sabI32, b) >>> 0;
        c.version = Atomics.load(this.sabI32, b + 1) >>> 0;
        c.valid = c.magic === CL14_MAGIC && c.version === CL_VERSION_1;
        c.nu = Atomics.load(this.sabI32, b + 2) >>> 0;
        c.kAry = Atomics.load(this.sabI32, b + 3) >>> 0;
        c.degCcs = Atomics.load(this.sabI32, b + 4) >>> 0;
        c.powBits = Atomics.load(this.sabI32, b + 5) >>> 0;
        c.dagDepth = Atomics.load(this.sabI32, b + 6) >>> 0;
        c.coveredLeavesLo = Atomics.load(this.sabI32, b + 7) >>> 0;
        c.proofBytes = Atomics.load(this.sabI32, b + 8) >>> 0;
        c.dedupMerkleHashes = Atomics.load(this.sabI32, b + 9) >>> 0;
        c.whirRounds = Atomics.load(this.sabI32, b + 10) >>> 0;
        c.foldsVerified = Atomics.load(this.sabI32, b + 11) >>> 0;
        c.tamperRejects = Atomics.load(this.sabI32, b + 12) >>> 0;
        c.chunksRx = Atomics.load(this.sabI32, b + 13) >>> 0;
    }

    private readCl15(): void {
        const b = CL15_WORD_OFFSET;
        const c = this.state.cl15;
        c.magic = Atomics.load(this.sabI32, b) >>> 0;
        c.version = Atomics.load(this.sabI32, b + 1) >>> 0;
        c.valid = c.magic === CL15_MAGIC && c.version === CL_VERSION_1;
        c.tritsPerByte = Atomics.load(this.sabI32, b + 2) >>> 0;
        c.lut4Entries = Atomics.load(this.sabI32, b + 3) >>> 0;
        c.kvBlockTokens = Atomics.load(this.sabI32, b + 4) >>> 0;
        c.totalKvBlocks = Atomics.load(this.sabI32, b + 5) >>> 0;
        c.allocatedKvBlocks = Atomics.load(this.sabI32, b + 6) >>> 0;
        c.activeSequences = Atomics.load(this.sabI32, b + 7) >>> 0;
        c.weightReductionX100 = Atomics.load(this.sabI32, b + 8) >>> 0;
        c.kvReductionX100 = Atomics.load(this.sabI32, b + 9) >>> 0;
        c.subgroupsEnabled = Atomics.load(this.sabI32, b + 10) !== 0;
        c.activeBarriers = Atomics.load(this.sabI32, b + 11) >>> 0;
        c.activeShmemElems = Atomics.load(this.sabI32, b + 12) >>> 0;
        c.aliasingChecksPassed = Atomics.load(this.sabI32, b + 13) >>> 0;
    }

    private readCl16(): void {
        const b = CL16_WORD_OFFSET;
        const c = this.state.cl16;
        c.magic = Atomics.load(this.sabI32, b) >>> 0;
        c.version = Atomics.load(this.sabI32, b + 1) >>> 0;
        c.valid = c.magic === CL16_MAGIC && c.version === CL_VERSION_1;
        c.mlkemHandshakesOk = Atomics.load(this.sabI32, b + 2) >>> 0;
        c.ratchetEpochs = Atomics.load(this.sabI32, b + 3) >>> 0;
        c.sphinxHops = Atomics.load(this.sabI32, b + 4) >>> 0;
        c.sphinxPacketsPeeled = Atomics.load(this.sabI32, b + 5) >>> 0;
        c.sphinxMacRejects = Atomics.load(this.sabI32, b + 6) >>> 0;
        c.fecK = Atomics.load(this.sabI32, b + 7) >>> 0;
        c.fecN = Atomics.load(this.sabI32, b + 8) >>> 0;
        c.fecBurstRecoveries = Atomics.load(this.sabI32, b + 9) >>> 0;
        c.wifiPathRx = Atomics.load(this.sabI32, b + 10) >>> 0;
        c.cellular5gPathRx = Atomics.load(this.sabI32, b + 11) >>> 0;
    }
}