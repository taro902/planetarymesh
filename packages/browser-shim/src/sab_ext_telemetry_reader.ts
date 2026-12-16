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

  public constructor(sab: SharedArrayBuffer) {
    if (sab.byteLength < 5115904) {
      throw new RangeError("SAB shorter than 5115904 bytes");
    }
    this.view = new Int32Array(sab);
  }

  public initExt(featureMask: number): void {
    Atomics.store(this.view, SAB_CL5_I32, SAB_EXT_MAGIC | 0);
    Atomics.store(this.view, SAB_CL5_I32 + 1, featureMask | 0);
    Atomics.store(this.view, SAB_CL6_I32 + 5, 16);
  }

  public isInitialized(): boolean {
    return (Atomics.load(this.view, SAB_CL5_I32) >>> 0) === SAB_EXT_MAGIC;
  }

  public recordJitStats(cacheKeyLo: number, cacheKeyHi: number, compileUs: number, hit: boolean, tileK: number): void {
    Atomics.store(this.view, SAB_CL6_I32, cacheKeyLo | 0);
    Atomics.store(this.view, SAB_CL6_I32 + 1, cacheKeyHi | 0);
    Atomics.store(this.view, SAB_CL6_I32 + 2, compileUs | 0);
    Atomics.add(this.view, hit ? SAB_CL6_I32 + 3 : SAB_CL6_I32 + 4, 1);
    Atomics.store(this.view, SAB_CL6_I32 + 5, tileK | 0);
  }

  public recordOliaPath(activePath: number, cwndBytes: number): void {
    Atomics.store(this.view, SAB_CL8_I32 + 2, activePath | 0);
    Atomics.store(this.view, SAB_CL8_I32 + 3, cwndBytes | 0);
  }

  public readSnapshot(): SabExtSnapshot {
    const v = this.view;
    return {
      extMagic: Atomics.load(v, SAB_CL5_I32) >>> 0,
      featureMask: Atomics.load(v, SAB_CL5_I32 + 1) >>> 0,
      zkProofEpoch: Atomics.load(v, SAB_CL5_I32 + 2) >>> 0,
      zkLastVerdict: Atomics.load(v, SAB_CL5_I32 + 3) >>> 0,
      zkProofBytes: Atomics.load(v, SAB_CL5_I32 + 4) >>> 0,
      zkLogupQueries: Atomics.load(v, SAB_CL5_I32 + 5) >>> 0,
      jitCompileUs: Atomics.load(v, SAB_CL6_I32 + 2) >>> 0,
      jitCacheHits: Atomics.load(v, SAB_CL6_I32 + 3) >>> 0,
      jitCacheMisses: Atomics.load(v, SAB_CL6_I32 + 4) >>> 0,
      jitActiveTileK: Atomics.load(v, SAB_CL6_I32 + 5) >>> 0,
      dagEpoch: Atomics.load(v, SAB_CL7_I32) >>> 0,
      dagCommittedWave: Atomics.load(v, SAB_CL7_I32 + 1) >>> 0,
      dagCommittedVertices: Atomics.load(v, SAB_CL7_I32 + 2) >>> 0,
      frostQuorumSigners: Atomics.load(v, SAB_CL7_I32 + 3) >>> 0,
      dagEquivocationsSlashed: Atomics.load(v, SAB_CL7_I32 + 4) >>> 0,
      specAcceptRateQ824: Atomics.load(v, SAB_CL8_I32) >>> 0,
      specTokensCommitted: Atomics.load(v, SAB_CL8_I32 + 1) >>> 0,
      oliaActivePath: Atomics.load(v, SAB_CL8_I32 + 2) >>> 0,
      oliaCwndBytes: Atomics.load(v, SAB_CL8_I32 + 3) >>> 0,
      rematSlabsUsed: Atomics.load(v, SAB_CL8_I32 + 4) >>> 0,
      lrcRepairsLocal: Atomics.load(v, SAB_CL8_I32 + 5) >>> 0,
    };
  }
}