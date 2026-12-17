export type CockpitLanguage = "id" | "en" | "zh" | "ja" | "es" | "de";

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
}

export interface GpuDeviceLike {
    readonly features?: GpuFeatureSetLike;
    readonly queue: GpuQueueLike;
    createBuffer(descriptor: { readonly size: number; readonly usage: number }): GpuBufferLike;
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
    readonly headless?: boolean;
}