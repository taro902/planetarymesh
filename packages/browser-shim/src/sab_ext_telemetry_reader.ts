export const SAB_EXT_MAGIC = 0x504d4532;
export const SAB_CL5_I32 = 160;
export const SAB_CL6_I32 = 192;
export const SAB_CL7_I32 = 224;
export const SAB_CL8_I32 = 256;

export interface SabExtSnapshot {
  readonly extMagic: number;
  readonly featureMask: number;
  readonly zkProofEpoch: number;
  readonly zkLastVerdict: number;
  readonly zkProofBytes: number;
  readonly zkLogupQueries: number;
  readonly jitCompileUs: number;
  readonly jitCacheHits: number;
  readonly jitCacheMisses: number;
  readonly jitActiveTileK: number;
  readonly dagEpoch: number;
  readonly dagCommittedWave: number;
  readonly dagCommittedVertices: number;
  readonly frostQuorumSigners: number;
  readonly dagEquivocationsSlashed: number;
  readonly specAcceptRateQ824: number;
  readonly specTokensCommitted: number;
  readonly oliaActivePath: number;
  readonly oliaCwndBytes: number;
  readonly rematSlabsUsed: number;
  readonly lrcRepairsLocal: number;
}

export class SabExtTelemetryBridge {
  private readonly view: Int32Array;
  private readonly atomic: boolean;

  public constructor(sab: SharedArrayBuffer | ArrayBuffer) {
    if (sab.byteLength < 5115904) {
      throw new RangeError("SAB shorter than 5115904 bytes");
    }
    this.view = new Int32Array(sab);
    this.atomic = typeof SharedArrayBuffer === "function" && sab instanceof SharedArrayBuffer;
  }

  private load(idx: number): number {
    return (this.atomic ? Atomics.load(this.view, idx) : (this.view[idx] ?? 0)) >>> 0;
  }

  private store(idx: number, val: number): void {
    if (this.atomic) {
      Atomics.store(this.view, idx, val | 0);
    } else {
      this.view[idx] = val | 0;
    }
  }

  private add(idx: number, delta: number): void {
    if (this.atomic) {
      Atomics.add(this.view, idx, delta | 0);
    } else {
      this.view[idx] = ((this.view[idx] ?? 0) + (delta | 0)) | 0;
    }
  }

  public initExt(featureMask: number): void {
    this.store(SAB_CL5_I32, SAB_EXT_MAGIC);
    this.store(SAB_CL5_I32 + 1, featureMask);
    this.store(SAB_CL6_I32 + 5, 16);
  }

  public isInitialized(): boolean {
    return this.load(SAB_CL5_I32) === SAB_EXT_MAGIC;
  }

  public recordJitStats(cacheKeyLo: number, cacheKeyHi: number, compileUs: number, hit: boolean, tileK: number): void {
    this.store(SAB_CL6_I32, cacheKeyLo);
    this.store(SAB_CL6_I32 + 1, cacheKeyHi);
    this.store(SAB_CL6_I32 + 2, compileUs);
    this.add(hit ? SAB_CL6_I32 + 3 : SAB_CL6_I32 + 4, 1);
    this.store(SAB_CL6_I32 + 5, tileK);
  }

  public recordOliaPath(activePath: number, cwndBytes: number): void {
    this.store(SAB_CL8_I32 + 2, activePath);
    this.store(SAB_CL8_I32 + 3, cwndBytes);
  }

  public readSnapshot(): SabExtSnapshot {
    return {
      extMagic: this.load(SAB_CL5_I32),
      featureMask: this.load(SAB_CL5_I32 + 1),
      zkProofEpoch: this.load(SAB_CL5_I32 + 2),
      zkLastVerdict: this.load(SAB_CL5_I32 + 3),
      zkProofBytes: this.load(SAB_CL5_I32 + 4),
      zkLogupQueries: this.load(SAB_CL5_I32 + 5),
      jitCompileUs: this.load(SAB_CL6_I32 + 2),
      jitCacheHits: this.load(SAB_CL6_I32 + 3),
      jitCacheMisses: this.load(SAB_CL6_I32 + 4),
      jitActiveTileK: this.load(SAB_CL6_I32 + 5),
      dagEpoch: this.load(SAB_CL7_I32),
      dagCommittedWave: this.load(SAB_CL7_I32 + 1),
      dagCommittedVertices: this.load(SAB_CL7_I32 + 2),
      frostQuorumSigners: this.load(SAB_CL7_I32 + 3),
      dagEquivocationsSlashed: this.load(SAB_CL7_I32 + 4),
      specAcceptRateQ824: this.load(SAB_CL8_I32),
      specTokensCommitted: this.load(SAB_CL8_I32 + 1),
      oliaActivePath: this.load(SAB_CL8_I32 + 2),
      oliaCwndBytes: this.load(SAB_CL8_I32 + 3),
      rematSlabsUsed: this.load(SAB_CL8_I32 + 4),
      lrcRepairsLocal: this.load(SAB_CL8_I32 + 5),
    };
  }
}