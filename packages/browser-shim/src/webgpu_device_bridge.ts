export const OOM_PROBE_16MIB_BYTES = 16 * 1024 * 1024;
export const PORTABLE_SMEM_BYTES = 16384;
export const PORTABLE_WG_INVOCATIONS = 256;

export interface GpuBufferLike {
  readonly size: number;
  mapAsync(mode: number, offset?: number, size?: number): Promise<void>;
  getMappedRange(offset?: number, size?: number): ArrayBuffer;
  unmap(): void;
  destroy(): void;
}

export interface GpuQueueLike {
  submit(commandBuffers: readonly unknown[]): void;
  writeBuffer(buffer: GpuBufferLike, bufferOffset: number, data: BufferSource): void;
  onSubmittedWorkDone(): Promise<void>;
}

export interface GpuDeviceLike {
  readonly limits: Record<string, number>;
  readonly features: ReadonlySet<string>;
  readonly queue: GpuQueueLike;
  readonly lost: Promise<{ reason: string; message: string }>;
  createBuffer(descriptor: { size: number; usage: number; mappedAtCreation?: boolean }): GpuBufferLike;
  createShaderModule(descriptor: { code: string }): unknown;
  createComputePipeline(descriptor: unknown): unknown;
  createRenderPipeline(descriptor: unknown): unknown;
  createCommandEncoder(): unknown;
  destroy(): void;
}

export interface GpuAdapterLike {
  readonly limits: Record<string, number>;
  readonly features: ReadonlySet<string>;
  requestDevice(descriptor?: {
    requiredFeatures?: readonly string[];
    requiredLimits?: Record<string, number>;
  }): Promise<GpuDeviceLike>;
}

export interface WebGpuBootSnapshot {
  readonly device: GpuDeviceLike;
  readonly oomProbe16MiBPassed: boolean;
  readonly maxSmemBytes: number;
  readonly maxInvocations: number;
  readonly maxStorageBindingBytes: number;
  readonly hasShaderF16: boolean;
  readonly hasSubgroups: boolean;
  readonly hasTimestampQuery: boolean;
}

const GPU_BUFFER_USAGE_STORAGE = 0x0080;
const GPU_BUFFER_USAGE_COPY_DST = 0x0008;

export class WebGpuDeviceBridge {
  private device: GpuDeviceLike | null = null;
  private initGen = 0;
  private lostListeners: Array<(reason: string) => void> = [];

  public getDevice(): GpuDeviceLike | null {
    return this.device;
  }

  public onDeviceLost(listener: (reason: string) => void): () => void {
    this.lostListeners.push(listener);
    return () => {
      const idx = this.lostListeners.indexOf(listener);
      if (idx >= 0) {
        this.lostListeners.splice(idx, 1);
      }
    };
  }

  public async initialize(powerPreference: "high-performance" | "low-power" = "high-performance"): Promise<WebGpuBootSnapshot> {
    const gen = ++this.initGen;
    const nav = navigator as unknown as {
      gpu?: {
        requestAdapter(opts?: { powerPreference?: string }): Promise<GpuAdapterLike | null>;
      };
    };
    if (typeof nav.gpu?.requestAdapter !== "function") {
      throw new Error("WebGPU navigator.gpu unavailable");
    }

    const adapter = await nav.gpu.requestAdapter({ powerPreference });
    if (gen !== this.initGen) {
      throw new Error("WebGpuDeviceBridge destroyed during initialization");
    }
    if (adapter === null) {
      throw new Error("WebGPU adapter request returned null");
    }

    const optionalFeatures: string[] = [];
    if (adapter.features.has("shader-f16")) optionalFeatures.push("shader-f16");
    if (adapter.features.has("subgroups")) optionalFeatures.push("subgroups");
    if (adapter.features.has("timestamp-query")) optionalFeatures.push("timestamp-query");

    const maxSmem = Math.max(PORTABLE_SMEM_BYTES, adapter.limits["maxComputeWorkgroupStorageSize"] ?? PORTABLE_SMEM_BYTES);
    const maxInv = Math.max(PORTABLE_WG_INVOCATIONS, adapter.limits["maxComputeInvocationsPerWorkgroup"] ?? PORTABLE_WG_INVOCATIONS);
    const maxBinding = adapter.limits["maxStorageBufferBindingSize"] ?? 134217728;

    const device = await adapter.requestDevice({
      requiredFeatures: optionalFeatures,
      requiredLimits: {
        maxComputeWorkgroupStorageSize: Math.min(maxSmem, 32768),
        maxComputeInvocationsPerWorkgroup: Math.min(maxInv, 256),
      },
    });
    if (gen !== this.initGen) {
      device.destroy();
      throw new Error("WebGpuDeviceBridge destroyed during initialization");
    }
    if (this.device !== null && this.device !== device) {
      this.device.destroy();
    }
    this.device = device;

    void device.lost?.then((info) => {
      if (this.device !== device) return;
      this.device = null;
      for (const fn of [...this.lostListeners]) {
        fn(info.reason);
      }
    }, () => undefined);

    let oomPassed = false;
    try {
      const probe = device.createBuffer({
        size: OOM_PROBE_16MIB_BYTES,
        usage: GPU_BUFFER_USAGE_STORAGE | GPU_BUFFER_USAGE_COPY_DST,
      });
      probe.destroy();
      oomPassed = true;
    } catch {
      oomPassed = false;
    }

    return {
      device,
      oomProbe16MiBPassed: oomPassed,
      maxSmemBytes: device.limits["maxComputeWorkgroupStorageSize"] ?? PORTABLE_SMEM_BYTES,
      maxInvocations: device.limits["maxComputeInvocationsPerWorkgroup"] ?? PORTABLE_WG_INVOCATIONS,
      maxStorageBindingBytes: device.limits["maxStorageBufferBindingSize"] ?? maxBinding,
      hasShaderF16: device.features.has("shader-f16"),
      hasSubgroups: device.features.has("subgroups"),
      hasTimestampQuery: device.features.has("timestamp-query"),
    };
  }

  public destroy(): void {
    this.initGen += 1;
    if (this.device !== null) {
      this.device.destroy();
      this.device = null;
    }
  }
}