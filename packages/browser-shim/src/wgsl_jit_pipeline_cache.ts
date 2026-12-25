import { SabExtTelemetryBridge } from "./sab_ext_telemetry_reader.js";

export interface MinimalShaderModule {
  readonly label?: string;
}

export interface MinimalComputePipeline {
  readonly label?: string;
}

export interface MinimalGpuCompilerDevice {
  createShaderModule(descriptor: { code: string; label?: string }): MinimalShaderModule;
  createComputePipelineAsync(descriptor: {
    layout: "auto";
    compute: { module: MinimalShaderModule; entryPoint: string };
    label?: string;
  }): Promise<MinimalComputePipeline>;
}

export interface JitCacheEntry {
  readonly cacheKey: bigint;
  readonly tileK: number;
  readonly pipeline: MinimalComputePipeline;
}

export class WgslJitPipelineCache {
  private readonly entries = new Map<bigint, JitCacheEntry>();
  private readonly maxEntries: number;
  private readonly telemetry: SabExtTelemetryBridge | null;

  public constructor(maxEntries: number, telemetry: SabExtTelemetryBridge | null) {
    this.maxEntries = Number.isFinite(maxEntries) && maxEntries > 0 ? Math.floor(maxEntries) : 64;
    this.telemetry = telemetry;
  }

  public async getOrCompile(
    device: MinimalGpuCompilerDevice,
    cacheKey: bigint,
    tileK: number,
    wgslSource: string
  ): Promise<MinimalComputePipeline> {
    const existing = this.entries.get(cacheKey);
    const keyLo = Number(cacheKey & 0xffffffffn) >>> 0;
    const keyHi = Number((cacheKey >> 32n) & 0xffffffffn) >>> 0;
    if (existing !== undefined) {
      if (this.telemetry !== null) {
        this.telemetry.recordJitStats(keyLo, keyHi, 0, true, existing.tileK);
      }
      return existing.pipeline;
    }

    const t0 = performance.now();
    const shaderModule = device.createShaderModule({
      code: wgslSource,
      label: `pm_jit_${keyLo.toString(16)}`,
    });
    const pipeline = await device.createComputePipelineAsync({
      layout: "auto",
      compute: { module: shaderModule, entryPoint: "main" },
      label: `pm_pipe_${keyLo.toString(16)}`,
    });
    const elapsedUs = Math.max(1, Math.round((performance.now() - t0) * 1000));

    if (this.entries.size >= this.maxEntries) {
      const oldestKey = this.entries.keys().next();
      if (!oldestKey.done) {
        this.entries.delete(oldestKey.value);
      }
    }
    this.entries.set(cacheKey, { cacheKey, tileK, pipeline });
    if (this.telemetry !== null) {
      this.telemetry.recordJitStats(keyLo, keyHi, elapsedUs, false, tileK);
    }
    return pipeline;
  }

  public size(): number {
    return this.entries.size;
  }
}