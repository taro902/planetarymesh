export type CockpitLanguage = "id" | "en" | "zh" | "ja" | "es" | "de";
export type CockpitTheme = "neo-paper" | "neo-dark" | "gruvbox";
export type RenderViewportMode = "3d" | "ascii" | "split";

export interface WasmProbeReport {
    readonly loaded: boolean;
    readonly sharedMemory: boolean;
    readonly abiVersion: number;
    readonly sabTotalBytes: number;
    readonly exportFunctionCount: number;
    readonly kvHandoffOk: boolean;
    readonly titForTatBps: number;
    readonly dpfTargetEval: number;
    readonly note: string;
    readonly probeUs?: number;
}

export interface GpuFeatureSetLike {
    has(feature: string): boolean;
}

export interface GpuQuerySetLike {
    destroy(): void;
}

export interface GpuBufferLike {
    readonly size: number;
    mapAsync(mode: number, offset?: number, size?: number): Promise<void>;
    getMappedRange(offset?: number, size?: number): ArrayBuffer;
    unmap(): void;
    destroy(): void;
}

export interface GpuTextureViewLike {
    readonly label?: string;
}

export interface GpuTextureLike {
    createView(): GpuTextureViewLike;
    destroy(): void;
}

export interface GpuPassTimestampWrites {
    readonly querySet: GpuQuerySetLike;
    readonly beginningOfPassWriteIndex: number;
    readonly endOfPassWriteIndex: number;
}

export interface GpuRenderPassColorAttachmentLike {
    readonly view: GpuTextureViewLike;
    readonly clearValue?: {
        readonly r: number;
        readonly g: number;
        readonly b: number;
        readonly a: number;
    };
    readonly loadOp: "clear" | "load";
    readonly storeOp: "store" | "discard";
}

export interface GpuRenderPassDescriptorLike {
    readonly colorAttachments: readonly GpuRenderPassColorAttachmentLike[];
    readonly timestampWrites?: GpuPassTimestampWrites;
}

export interface GpuRenderPassEncoderLike {
    setPipeline?(pipeline: unknown): void;
    setBindGroup?(index: number, bindGroup: unknown): void;
    draw(
        vertexCount: number,
        instanceCount?: number,
        firstVertex?: number,
        firstInstance?: number,
    ): void;
    end(): void;
}

export interface GpuCommandBufferLike {
    readonly label?: string;
}

export interface GpuCommandEncoderLike {
    beginRenderPass(descriptor: GpuRenderPassDescriptorLike): GpuRenderPassEncoderLike;
    resolveQuerySet?(
        querySet: GpuQuerySetLike,
        firstQuery: number,
        queryCount: number,
        destination: GpuBufferLike,
        destinationOffset: number,
    ): void;
    copyBufferToBuffer(
        source: GpuBufferLike,
        sourceOffset: number,
        destination: GpuBufferLike,
        destinationOffset: number,
        size: number,
    ): void;
    finish(): GpuCommandBufferLike;
}

export interface GpuQueueLike {
    submit(commandBuffers: readonly GpuCommandBufferLike[]): void;
    writeBuffer?(
        buffer: GpuBufferLike,
        bufferOffset: number,
        data: BufferSource,
    ): void;
}

export interface GpuShaderCompilationMessageLike {
    readonly type: string;
    readonly message: string;
}

export interface GpuShaderModuleLike {
    getCompilationInfo?(): Promise<{ readonly messages: readonly GpuShaderCompilationMessageLike[] }>;
}

export interface GpuDeviceLike {
    readonly features?: GpuFeatureSetLike;
    readonly queue: GpuQueueLike;
    readonly lost?: Promise<{ readonly reason: string; readonly message: string }>;
    addEventListener?(type: string, listener: (ev: Event) => void): void;
    createBuffer(descriptor: { readonly size: number; readonly usage: number }): GpuBufferLike;
    createShaderModule?(descriptor: { readonly code: string; readonly label?: string }): GpuShaderModuleLike;
    createBindGroupLayout?(descriptor: unknown): unknown;
    createPipelineLayout?(descriptor: unknown): unknown;
    createRenderPipeline?(descriptor: unknown): unknown;
    createComputePipeline?(descriptor: unknown): unknown;
    createBindGroup?(descriptor: unknown): unknown;
    createQuerySet?(descriptor: {
        readonly type: "timestamp" | "occlusion";
        readonly count: number;
    }): GpuQuerySetLike;
    createCommandEncoder(): GpuCommandEncoderLike;
    destroy(): void;
}

export interface GpuAdapterLike {
    readonly features: GpuFeatureSetLike;
    requestDevice(descriptor?: {
        readonly requiredFeatures?: readonly string[];
    }): Promise<GpuDeviceLike>;
}

export interface GpuCanvasContextLike {
    configure(config: {
        readonly device: GpuDeviceLike;
        readonly format: string;
        readonly alphaMode?: string;
    }): void;
    getCurrentTexture(): GpuTextureLike;
}

export interface GpuNavigatorEntryLike {
    requestAdapter(): Promise<GpuAdapterLike | null>;
    getPreferredCanvasFormat?(): string;
}

export interface PassTimingMicros {
    readonly pass1Us: number;
    readonly pass2Us: number;
    readonly pass3Us: number;
    readonly pass4Us: number;
    readonly pass5Us: number;
    readonly pass6Us: number;
}

export interface CockpitMountOptions {
    readonly container: HTMLElement;
    readonly sab: SharedArrayBuffer | ArrayBuffer;
    readonly language?: CockpitLanguage;
    readonly theme?: CockpitTheme;
    readonly headless?: boolean;
    readonly shaderBaseUrl?: string;
    readonly seedDemoTelemetry?: boolean;
    readonly wasmReport?: WasmProbeReport;
    readonly onProbeWasm?: () => Promise<WasmProbeReport>;
}