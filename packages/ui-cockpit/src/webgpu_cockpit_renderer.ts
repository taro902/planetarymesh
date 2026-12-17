import {
    PASS_BUDGETS_US,
    PASS_COUNT,
    TimestampGovernor,
    type GovernorSnapshot,
} from "./timestamp_governor.js";
import type {
    GpuCanvasContextLike,
    GpuDeviceLike,
    GpuNavigatorEntryLike,
    GpuRenderPassDescriptorLike,
} from "./webgpu_types.js";

export interface CockpitRenderFrameResult {
    readonly rendered: boolean;
    readonly governor: GovernorSnapshot;
}

interface NavigatorMaybeGpu {
    readonly gpu?: GpuNavigatorEntryLike;
}

export class WebGpuCockpitRenderer {
    private device: GpuDeviceLike | null;
    private context: GpuCanvasContextLike | null;
    private governor: TimestampGovernor;
    private readonly headless: boolean;
    private initialized: boolean;

    public constructor(headless = false) {
        this.device = null;
        this.context = null;
        this.headless = headless;
        this.initialized = false;
        this.governor = new TimestampGovernor(null);
    }

    public async init(canvas: HTMLCanvasElement | null): Promise<boolean> {
        if (this.headless || canvas === null || typeof navigator === "undefined") {
            this.initialized = false;
            return false;
        }
        const nav = navigator as unknown as NavigatorMaybeGpu;
        if (nav.gpu === undefined) {
            this.initialized = false;
            return false;
        }
        const adapter = await nav.gpu.requestAdapter();
        if (adapter === null) {
            this.initialized = false;
            return false;
        }
        const reqFeatures: string[] = [];
        if (adapter.features.has("timestamp-query")) {
            reqFeatures.push("timestamp-query");
        }
        const device = await adapter.requestDevice({ requiredFeatures: reqFeatures });
        const rawCtx = canvas.getContext("webgpu") as unknown as GpuCanvasContextLike | null;
        if (rawCtx === null) {
            device.destroy();
            this.initialized = false;
            return false;
        }
        const format =
            nav.gpu.getPreferredCanvasFormat !== undefined
                ? nav.gpu.getPreferredCanvasFormat()
                : "bgra8unorm";
        rawCtx.configure({
            device,
            format,
            alphaMode: "premultiplied",
        });
        this.device = device;
        this.context = rawCtx;
        this.governor.destroy();
        this.governor = new TimestampGovernor(device);
        this.initialized = true;
        return true;
    }

    public getGovernor(): TimestampGovernor {
        return this.governor;
    }

    public renderFrame(paused: boolean): CockpitRenderFrameResult {
        if (this.headless || !this.initialized || this.device === null || this.context === null) {
            return {
                rendered: false,
                governor: this.governor.snapshot(),
            };
        }
        const view = this.context.getCurrentTexture().createView();
        const encoder = this.device.createCommandEncoder();
        const agents = this.governor.currentAgentCount();

        for (let passIdx = 0; passIdx < PASS_COUNT; passIdx += 1) {
            const tsWrites = this.governor.timestampWritesForPass(passIdx);
            const attachment =
                passIdx === 0
                    ? {
                          view,
                          clearValue: { r: 0.03, g: 0.05, b: 0.08, a: 1.0 },
                          loadOp: "clear" as const,
                          storeOp: "store" as const,
                      }
                    : {
                          view,
                          loadOp: "load" as const,
                          storeOp: "store" as const,
                      };
            const desc: GpuRenderPassDescriptorLike =
                tsWrites !== undefined
                    ? { colorAttachments: [attachment], timestampWrites: tsWrites }
                    : { colorAttachments: [attachment] };
            const pass = encoder.beginRenderPass(desc);
            if (!paused && passIdx === 2) {
                pass.draw(3, agents, 0, 0);
            } else {
                pass.draw(3, 1, 0, 0);
            }
            pass.end();
        }

        this.governor.encodeResolve(encoder);
        this.device.queue.submit([encoder.finish()]);
        this.governor.scheduleReadbackNMinus2();

        if (!this.governor.isHardwareEnabled()) {
            const scale = agents / 16384;
            const est: number[] = [];
            for (let i = 0; i < PASS_COUNT; i += 1) {
                const base = PASS_BUDGETS_US[i] ?? 0;
                est.push(i === 2 ? base * scale : base * 0.92);
            }
            this.governor.ingestSyntheticPassUs(est);
        }

        return {
            rendered: true,
            governor: this.governor.snapshot(),
        };
    }

    public destroy(): void {
        this.governor.destroy();
        if (this.device !== null) {
            this.device.destroy();
            this.device = null;
        }
        this.context = null;
        this.initialized = false;
    }
}