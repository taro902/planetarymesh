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
  valid: boolean; magic: number; version: number; numParties: number; dishonestThreshold: number;
  pcgBlocks: number; ggmDepth: number; seedChunksRx: number; oleCorrelationsReady: number;
  triplesConsumed: number; macChecksPassed: number; abortsTriggered: number; culpritParty: number;
  deltaZeroized: boolean; prangeIsdBits: number; seedBytes: number; expandedBytes: number;
}
export interface Cl14WhirPcdTelemetry {
  valid: boolean; magic: number; version: number; nu: number; kAry: number; degCcs: number;
  powBits: number; dagDepth: number; coveredLeavesLo: number; proofBytes: number;
  dedupMerkleHashes: number; whirRounds: number; foldsVerified: number; tamperRejects: number; chunksRx: number;
}
export interface Cl15TernaryKvTelemetry {
  valid: boolean; magic: number; version: number; tritsPerByte: number; lut4Entries: number;
  kvBlockTokens: number; totalKvBlocks: number; allocatedKvBlocks: number; activeSequences: number;
  weightReductionX100: number; kvReductionX100: number; subgroupsEnabled: boolean;
  activeBarriers: number; activeShmemElems: number; aliasingChecksPassed: number;
}
export interface Cl16PqOnionTelemetry {
  valid: boolean; magic: number; version: number; mlkemHandshakesOk: number; ratchetEpochs: number;
  sphinxHops: number; sphinxPacketsPeeled: number; sphinxMacRejects: number;
  fecK: number; fecN: number; fecBurstRecoveries: number; wifiPathRx: number; cellular5gPathRx: number;
}
export interface Cl13ToCl16Snapshot {
  readonly cl13: Cl13PcgMpcTelemetry;
  readonly cl14: Cl14WhirPcdTelemetry;
  readonly cl15: Cl15TernaryKvTelemetry;
  readonly cl16: Cl16PqOnionTelemetry;
}

const F13 = "numParties|dishonestThreshold|pcgBlocks|ggmDepth|seedChunksRx|oleCorrelationsReady|triplesConsumed|macChecksPassed|abortsTriggered|culpritParty|deltaZeroized|prangeIsdBits|seedBytes|expandedBytes".split("|");
const F14 = "nu|kAry|degCcs|powBits|dagDepth|coveredLeavesLo|proofBytes|dedupMerkleHashes|whirRounds|foldsVerified|tamperRejects|chunksRx".split("|");
const F15 = "tritsPerByte|lut4Entries|kvBlockTokens|totalKvBlocks|allocatedKvBlocks|activeSequences|weightReductionX100|kvReductionX100|subgroupsEnabled|activeBarriers|activeShmemElems|aliasingChecksPassed".split("|");
const F16 = "mlkemHandshakesOk|ratchetEpochs|sphinxHops|sphinxPacketsPeeled|sphinxMacRejects|fecK|fecN|fecBurstRecoveries|wifiPathRx|cellular5gPathRx".split("|");
const SPEC: readonly [number, number, readonly string[], number, number][] = [
  [416, CL13_MAGIC, F13, 9, 10], [448, CL14_MAGIC, F14, -1, -1], [480, CL15_MAGIC, F15, -1, 8], [512, CL16_MAGIC, F16, -1, -1],
];
export class SabCl13Cl16Reader {
  private readonly a: Int32Array; private readonly at: boolean; private readonly bl: Record<string, number | boolean>[]; private readonly st: Cl13ToCl16Snapshot;
  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < 2176) throw new RangeError("SAB too small CL13-16");
    this.a = new Int32Array(sab); this.at = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
    const bl = this.bl = SPEC.map(([, , ks, sg, b]) => { const o: Record<string, number | boolean> = { valid: false, magic: 0, version: 0 }; for (let i = 0; i < ks.length; i++) o[ks[i]] = i === b ? false : i === sg ? -1 : 0; return o; });
    this.st = { cl13: bl[0], cl14: bl[1], cl15: bl[2], cl16: bl[3] } as unknown as Cl13ToCl16Snapshot;
  }
  private ld(i: number): number { return this.at ? Atomics.load(this.a, i) : this.a[i]; }
  public pollZeroAlloc(): Cl13ToCl16Snapshot {
    for (let k = 0; k < 4; k++) {
      const [b, mg, ks, sg, bl] = SPEC[k], d = this.bl[k], m = this.ld(b) >>> 0, v = this.ld(b + 1) >>> 0;
      d.magic = m; d.version = v; d.valid = m === mg && v === 1;
      for (let i = 0; i < ks.length; i++) { const x = this.ld(b + 2 + i); d[ks[i]] = i === bl ? x !== 0 : i === sg ? x : x >>> 0; }
    }
    return this.st;
  }
}