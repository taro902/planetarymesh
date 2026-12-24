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
    private readonly atomic: boolean;
    private readonly state: Cl13ToCl16Snapshot;

    public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
        if (sab.byteLength < (CL16_WORD_OFFSET + 32) * 4) {
            throw new RangeError("SAB buffer too small for CL13-CL16 telemetry");
        }
        this.sabI32 = new Int32Array(sab);
        this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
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

    private loadI32(idx: number): number {
        return this.atomic ? Atomics.load(this.sabI32, idx) : this.sabI32[idx];
    }

    private loadU32(idx: number): number {
        return this.loadI32(idx) >>> 0;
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
        c.magic = this.loadU32(b);
        c.version = this.loadU32(b + 1);
        c.valid = c.magic === CL13_MAGIC && c.version === CL_VERSION_1;
        c.numParties = this.loadU32(b + 2);
        c.dishonestThreshold = this.loadU32(b + 3);
        c.pcgBlocks = this.loadU32(b + 4);
        c.ggmDepth = this.loadU32(b + 5);
        c.seedChunksRx = this.loadU32(b + 6);
        c.oleCorrelationsReady = this.loadU32(b + 7);
        c.triplesConsumed = this.loadU32(b + 8);
        c.macChecksPassed = this.loadU32(b + 9);
        c.abortsTriggered = this.loadU32(b + 10);
        c.culpritParty = this.loadI32(b + 11);
        c.deltaZeroized = this.loadI32(b + 12) !== 0;
        c.prangeIsdBits = this.loadU32(b + 13);
        c.seedBytes = this.loadU32(b + 14);
        c.expandedBytes = this.loadU32(b + 15);
    }

    private readCl14(): void {
        const b = CL14_WORD_OFFSET;
        const c = this.state.cl14;
        c.magic = this.loadU32(b);
        c.version = this.loadU32(b + 1);
        c.valid = c.magic === CL14_MAGIC && c.version === CL_VERSION_1;
        c.nu = this.loadU32(b + 2);
        c.kAry = this.loadU32(b + 3);
        c.degCcs = this.loadU32(b + 4);
        c.powBits = this.loadU32(b + 5);
        c.dagDepth = this.loadU32(b + 6);
        c.coveredLeavesLo = this.loadU32(b + 7);
        c.proofBytes = this.loadU32(b + 8);
        c.dedupMerkleHashes = this.loadU32(b + 9);
        c.whirRounds = this.loadU32(b + 10);
        c.foldsVerified = this.loadU32(b + 11);
        c.tamperRejects = this.loadU32(b + 12);
        c.chunksRx = this.loadU32(b + 13);
    }

    private readCl15(): void {
        const b = CL15_WORD_OFFSET;
        const c = this.state.cl15;
        c.magic = this.loadU32(b);
        c.version = this.loadU32(b + 1);
        c.valid = c.magic === CL15_MAGIC && c.version === CL_VERSION_1;
        c.tritsPerByte = this.loadU32(b + 2);
        c.lut4Entries = this.loadU32(b + 3);
        c.kvBlockTokens = this.loadU32(b + 4);
        c.totalKvBlocks = this.loadU32(b + 5);
        c.allocatedKvBlocks = this.loadU32(b + 6);
        c.activeSequences = this.loadU32(b + 7);
        c.weightReductionX100 = this.loadU32(b + 8);
        c.kvReductionX100 = this.loadU32(b + 9);
        c.subgroupsEnabled = this.loadI32(b + 10) !== 0;
        c.activeBarriers = this.loadU32(b + 11);
        c.activeShmemElems = this.loadU32(b + 12);
        c.aliasingChecksPassed = this.loadU32(b + 13);
    }

    private readCl16(): void {
        const b = CL16_WORD_OFFSET;
        const c = this.state.cl16;
        c.magic = this.loadU32(b);
        c.version = this.loadU32(b + 1);
        c.valid = c.magic === CL16_MAGIC && c.version === CL_VERSION_1;
        c.mlkemHandshakesOk = this.loadU32(b + 2);
        c.ratchetEpochs = this.loadU32(b + 3);
        c.sphinxHops = this.loadU32(b + 4);
        c.sphinxPacketsPeeled = this.loadU32(b + 5);
        c.sphinxMacRejects = this.loadU32(b + 6);
        c.fecK = this.loadU32(b + 7);
        c.fecN = this.loadU32(b + 8);
        c.fecBurstRecoveries = this.loadU32(b + 9);
        c.wifiPathRx = this.loadU32(b + 10);
        c.cellular5gPathRx = this.loadU32(b + 11);
    }
}