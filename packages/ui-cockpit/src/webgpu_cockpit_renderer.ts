import {
    mat4Invert,
    mat4LookAt,
    mat4Mul,
    mat4PerspectiveWebGpu,
    type OrbitCameraState,
} from "./camera_math.js";
import type { FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import { FlightSeverity } from "./flight_recorder_scrubber.js";
import type { LensId } from "./lenses.js";
import { MAX_OVERLAY_PRIMITIVES, OverlayBatchBuilder } from "./overlay_builder.js";
import type { TelemetryFrame } from "./sab_cl0_cl12_reader.js";
import type { Cl13ToCl16Snapshot } from "./sab_cl13_cl16_reader.js";
import type { Cl17ToCl24Snapshot } from "./sab_cl17_cl24_reader.js";
import type { DeviceSafetyCaps } from "./safety_controls.js";
import {
    PASS_BUDGETS_US,
    PASS_COUNT,
    TimestampGovernor,
    type GovernorSnapshot,
} from "./timestamp_governor.js";
import type {
    CockpitTheme,
    GpuCanvasContextLike,
    GpuDeviceLike,
    GpuNavigatorEntryLike,
    GpuRenderPassDescriptorLike,
    GpuBufferLike,
} from "./webgpu_types.js";

export type RendererBackendStatus = "webgpu_hw_ts" | "webgpu_ts_pending" | "fallback_2d" | "headless";

export interface RendererRenderInput {
    readonly lensId: LensId;
    readonly theme: CockpitTheme;
    readonly camera: OrbitCameraState;
    readonly pointerXNorm: number;
    readonly pointerYNorm: number;
    readonly pointerActive: boolean;
    readonly paused: boolean;
    readonly cl0To12: TelemetryFrame;
    readonly cl13To16: Cl13ToCl16Snapshot;
    readonly cl17To24: Cl17ToCl24Snapshot;
    readonly scrubberSlot: number;
    readonly recentEvents: readonly FlightRecorderEvent[];
    readonly safetyCaps: DeviceSafetyCaps;
    readonly timeSec: number;
}

export interface CockpitRenderFrameResult {
    readonly rendered: boolean;
    readonly backend: RendererBackendStatus;
    readonly governor: GovernorSnapshot;
    readonly canvasReplaced?: HTMLCanvasElement;
}

interface NavigatorMaybeGpu {
    readonly gpu?: GpuNavigatorEntryLike;
}

interface Palette {
    bg: string;
    well: string;
    card: string;
    rule: string;
    ink: string;
    muted: string;
    accent: string;
    blue: string;
    green: string;
    amber: string;
    vermilion: string;
    purple: string;
    sky: string;
}

const PAL_LIGHT: Palette = {
    bg: "#f5f3ee",
    well: "#ece8df",
    card: "#ffffff",
    rule: "#d0c9ba",
    ink: "#18181b",
    muted: "#57534e",
    accent: "#d9480f",
    blue: "#0072b2",
    green: "#009e73",
    amber: "#e69f00",
    vermilion: "#d55e00",
    purple: "#cc79a7",
    sky: "#56b4e9",
};

const PAL_DARK: Palette = {
    bg: "#161618",
    well: "#111113",
    card: "#1f1f23",
    rule: "#34343b",
    ink: "#efece6",
    muted: "#9c968c",
    accent: "#ff5a26",
    blue: "#4399cf",
    green: "#26b98f",
    amber: "#f0b429",
    vermilion: "#e87228",
    purple: "#d491b6",
    sky: "#6ec1f0",
};

const GPU_USAGE_UNIFORM = 0x0040 | 0x0008;
const GPU_USAGE_STORAGE = 0x0080 | 0x0008;
const UNIFORM_BYTES = 192;
const HUBS: readonly (readonly [number, number, string])[] = [
    [37.7, -122.4, "SFO"],
    [40.7, -74.0, "NYC"],
    [51.5, -0.1, "LON"],
    [52.5, 13.4, "BER"],
    [1.3, 103.8, "SGP"],
    [-6.2, 106.8, "JKT"],
    [35.7, 139.7, "TYO"],
    [-33.9, 151.2, "SYD"],
    [-23.5, -46.6, "GRU"],
    [28.6, 77.2, "DEL"],
    [6.5, 3.4, "LOS"],
    [30.0, 31.2, "CAI"],
];
const CL_TAGS: readonly string[] = [
    "MAGIC", "SPSC-W", "SPSC-R", "FR", "HIST", "ZK", "JIT", "DAG",
    "OLIA", "MPC", "IVC", "MOE", "POST", "PCG", "WHIR", "KV",
    "PQ", "MLA", "PROVE", "EAGLE", "FSS", "SIG", "RLN", "LATT",
    "LORA", "FREE", "FREE", "FREE", "FREE", "FREE", "FREE", "FREE",
];

function mobius(ax: number, ay: number, bx: number, by: number): readonly [number, number] {
    const ab = ax * bx + ay * by;
    const aa = ax * ax + ay * ay;
    const bb = bx * bx + by * by;
    const den = Math.max(1e-5, 1 + 2 * ab + aa * bb);
    const nx = ((1 + 2 * ab + bb) * ax + (1 - aa) * bx) / den;
    const ny = ((1 + 2 * ab + bb) * ay + (1 - aa) * by) / den;
    const m = Math.hypot(nx, ny);
    return m > 0.985 ? [nx * (0.985 / m), ny * (0.985 / m)] : [nx, ny];
}

function projectGlobe(latDeg: number, lonDeg: number, yaw: number, pitch: number): readonly [number, number, number] {
    const la = (latDeg * Math.PI) / 180;
    const lo = (lonDeg * Math.PI) / 180 + yaw;
    const x0 = Math.cos(la) * Math.sin(lo);
    const y0 = Math.sin(la);
    const z0 = Math.cos(la) * Math.cos(lo);
    const cp = Math.cos(pitch);
    const sp = Math.sin(pitch);
    const y1 = y0 * cp - z0 * sp;
    const z1 = y0 * sp + z0 * cp;
    return [x0, y1, z1];
}

export class WebGpuCockpitRenderer {
    private canvas: HTMLCanvasElement | null;
    private device: GpuDeviceLike | null;
    private context: GpuCanvasContextLike | null;
    private ctx2d: CanvasRenderingContext2D | null;
    private governor: TimestampGovernor;
    private readonly headless: boolean;
    private readonly shaderBaseUrl: string;
    private mode: RendererBackendStatus;
    private uniformBuf: GpuBufferLike | null;
    private overlayBuf: GpuBufferLike | null;
    private globePipe: unknown;
    private overlayPipe: unknown;
    private globeBind: unknown;
    private overlayBind: unknown;
    private readonly overlayBatch: OverlayBatchBuilder;
    private readonly projMat = new Float32Array(16);
    private readonly viewMat = new Float32Array(16);
    private readonly vpMat = new Float32Array(16);
    private readonly invVpMat = new Float32Array(16);
    private readonly uniformData = new Float32Array(UNIFORM_BYTES / 4);
    private readonly gpuSeries: number[] = [];
    private readonly normSeries: number[] = [];
    private resizeObs: ResizeObserver | null;
    private cssW = 640;
    private cssH = 380;
    private dpr = 1;
    private pendingCanvasSwap: HTMLCanvasElement | null;
    private lostReason = "";
    private destroyed = false;

    public constructor(headless = false, shaderBaseUrl = "/shaders") {
        this.canvas = null;
        this.device = null;
        this.context = null;
        this.ctx2d = null;
        this.headless = headless;
        this.shaderBaseUrl = shaderBaseUrl;
        this.mode = headless ? "headless" : "fallback_2d";
        this.uniformBuf = null;
        this.overlayBuf = null;
        this.globePipe = null;
        this.overlayPipe = null;
        this.globeBind = null;
        this.overlayBind = null;
        this.overlayBatch = new OverlayBatchBuilder();
        this.resizeObs = null;
        this.pendingCanvasSwap = null;
        this.governor = new TimestampGovernor(null);
    }

    public async init(canvas: HTMLCanvasElement | null): Promise<boolean> {
        if (this.headless || canvas === null || typeof navigator === "undefined") {
            this.mode = this.headless ? "headless" : "fallback_2d";
            return false;
        }
        this.canvas = canvas;
        this.bindResizeObserver(canvas);
        this.syncCanvasSize();

        const webgpuOk = await this.tryInitWebGpu(canvas);
        if (webgpuOk) {
            return true;
        }
        this.activateFallback2d("webgpu_unavailable");
        return true;
    }

    private bindResizeObserver(canvas: HTMLCanvasElement): void {
        if (this.resizeObs !== null) {
            this.resizeObs.disconnect();
        }
        if (typeof ResizeObserver !== "undefined") {
            this.resizeObs = new ResizeObserver(() => {
                this.syncCanvasSize();
            });
            this.resizeObs.observe(canvas);
        }
    }

    private syncCanvasSize(): void {
        if (this.canvas === null) {
            return;
        }
        const rect = this.canvas.getBoundingClientRect();
        const w = Math.max(280, Math.round(rect.width > 0 ? rect.width : this.canvas.clientWidth || 640));
        const h = Math.max(240, Math.round(rect.height > 0 ? rect.height : this.canvas.clientHeight || 380));
        const rawDpr = typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1;
        const dpr = Math.min(2, Math.max(1, rawDpr));
        this.cssW = w;
        this.cssH = h;
        this.dpr = dpr;
        const pxW = Math.round(w * dpr);
        const pxH = Math.round(h * dpr);
        if (this.canvas.width !== pxW || this.canvas.height !== pxH) {
            this.canvas.width = pxW;
            this.canvas.height = pxH;
        }
    }

    private async fetchShader(name: string): Promise<string | null> {
        try {
            const resp = await fetch(this.shaderBaseUrl + "/" + name);
            if (!resp.ok) {
                return null;
            }
            return await resp.text();
        } catch {
            return null;
        }
    }

    private async tryInitWebGpu(canvas: HTMLCanvasElement): Promise<boolean> {
        const nav = navigator as unknown as NavigatorMaybeGpu;
        if (nav.gpu === undefined) {
            return false;
        }
        try {
            const adapter = await nav.gpu.requestAdapter();
            if (adapter === null) {
                return false;
            }
            const reqFeatures: string[] = [];
            if (adapter.features.has("timestamp-query")) {
                reqFeatures.push("timestamp-query");
            }
            const device = await adapter.requestDevice({ requiredFeatures: reqFeatures });
            if (this.destroyed) {
                device.destroy();
                return false;
            }
            if (device.addEventListener !== undefined) {
                device.addEventListener("uncapturederror", (ev: Event) => {
                    ev.preventDefault();
                    this.activateFallback2d("uncaptured_gpu_error");
                });
            }
            if (device.lost !== undefined) {
                void device.lost.then((info) => {
                    if (!this.destroyed && this.device === device) {
                        this.activateFallback2d(info.reason || "device_lost");
                    }
                });
            }
            if (
                device.createShaderModule === undefined ||
                device.createRenderPipeline === undefined ||
                device.createBindGroupLayout === undefined ||
                device.createPipelineLayout === undefined ||
                device.createBindGroup === undefined ||
                device.queue.writeBuffer === undefined
            ) {
                device.destroy();
                return false;
            }
            const wgslGlobe = await this.fetchShader("pass_02_globe_projection.wgsl");
            const wgslOverlay = await this.fetchShader("pass_05_telemetry_overlays.wgsl");
            if (wgslGlobe === null || wgslOverlay === null) {
                device.destroy();
                return false;
            }
            const modGlobe = device.createShaderModule({ code: wgslGlobe, label: "pm_pass_02" });
            const modOverlay = device.createShaderModule({ code: wgslOverlay, label: "pm_pass_05" });
            if (modGlobe.getCompilationInfo !== undefined) {
                const info = await modGlobe.getCompilationInfo();
                if (info.messages.some((m) => m.type === "error")) {
                    device.destroy();
                    return false;
                }
            }
            if (modOverlay.getCompilationInfo !== undefined) {
                const info = await modOverlay.getCompilationInfo();
                if (info.messages.some((m) => m.type === "error")) {
                    device.destroy();
                    return false;
                }
            }
            const format =
                nav.gpu.getPreferredCanvasFormat !== undefined
                    ? nav.gpu.getPreferredCanvasFormat()
                    : "bgra8unorm";
            const uBuf = device.createBuffer({ size: UNIFORM_BYTES, usage: GPU_USAGE_UNIFORM });
            const oBuf = device.createBuffer({
                size: MAX_OVERLAY_PRIMITIVES * 16 * 4,
                usage: GPU_USAGE_STORAGE,
            });
            const bglGlobe = device.createBindGroupLayout({
                entries: [{ binding: 0, visibility: 1 | 2, buffer: { type: "uniform" } }],
            });
            const bglOverlay = device.createBindGroupLayout({
                entries: [
                    { binding: 0, visibility: 1 | 2, buffer: { type: "uniform" } },
                    { binding: 1, visibility: 1 | 2, buffer: { type: "read-only-storage" } },
                ],
            });
            const pipeGlobe = device.createRenderPipeline({
                layout: device.createPipelineLayout({ bindGroupLayouts: [bglGlobe] }),
                vertex: { module: modGlobe, entryPoint: "vs_fullscreen" },
                fragment: { module: modGlobe, entryPoint: "fs_globe_projection", targets: [{ format }] },
                primitive: { topology: "triangle-list" },
            });
            const pipeOverlay = device.createRenderPipeline({
                layout: device.createPipelineLayout({ bindGroupLayouts: [bglOverlay] }),
                vertex: { module: modOverlay, entryPoint: "vs_overlay" },
                fragment: {
                    module: modOverlay,
                    entryPoint: "fs_overlay",
                    targets: [
                        {
                            format,
                            blend: {
                                color: { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha", operation: "add" },
                                alpha: { srcFactor: "one", dstFactor: "one-minus-src-alpha", operation: "add" },
                            },
                        },
                    ],
                },
                primitive: { topology: "triangle-list" },
            });
            const bgGlobe = device.createBindGroup({
                layout: bglGlobe,
                entries: [{ binding: 0, resource: { buffer: uBuf } }],
            });
            const bgOverlay = device.createBindGroup({
                layout: bglOverlay,
                entries: [
                    { binding: 0, resource: { buffer: uBuf } },
                    { binding: 1, resource: { buffer: oBuf } },
                ],
            });
            const rawCtx = canvas.getContext("webgpu") as unknown as GpuCanvasContextLike | null;
            if (rawCtx === null) {
                uBuf.destroy();
                oBuf.destroy();
                device.destroy();
                return false;
            }
            rawCtx.configure({ device, format, alphaMode: "opaque" });
            this.device = device;
            this.context = rawCtx;
            this.uniformBuf = uBuf;
            this.overlayBuf = oBuf;
            this.globePipe = pipeGlobe;
            this.overlayPipe = pipeOverlay;
            this.globeBind = bgGlobe;
            this.overlayBind = bgOverlay;
            this.governor.destroy();
            this.governor = new TimestampGovernor(device);
            this.mode = "webgpu_ts_pending";
            return true;
        } catch {
            return false;
        }
    }

    private activateFallback2d(reason: string): void {
        this.lostReason = reason;
        if (this.uniformBuf !== null) {
            this.uniformBuf.destroy();
            this.uniformBuf = null;
        }
        if (this.overlayBuf !== null) {
            this.overlayBuf.destroy();
            this.overlayBuf = null;
        }
        if (this.device !== null) {
            try {
                this.device.destroy();
            } catch {
                void 0;
            }
            this.device = null;
        }
        this.context = null;
        this.globePipe = null;
        this.overlayPipe = null;
        this.globeBind = null;
        this.overlayBind = null;
        this.governor.destroy();
        this.governor = new TimestampGovernor(null);
        this.mode = "fallback_2d";
        if (this.canvas !== null && typeof document !== "undefined") {
            let ctx = this.canvas.getContext("2d");
            if (ctx === null && this.canvas.parentNode !== null) {
                const fresh = document.createElement("canvas");
                fresh.className = this.canvas.className;
                fresh.setAttribute("data-pm-canvas", "active");
                this.canvas.parentNode.replaceChild(fresh, this.canvas);
                this.canvas = fresh;
                this.pendingCanvasSwap = fresh;
                this.bindResizeObserver(fresh);
                this.syncCanvasSize();
                ctx = fresh.getContext("2d");
            }
            this.ctx2d = ctx;
        }
    }

    public getGovernor(): TimestampGovernor {
        return this.governor;
    }

    public getBackendStatus(): RendererBackendStatus {
        if (this.mode === "webgpu_ts_pending" && this.governor.snapshot().hardwareTimestampsActive) {
            this.mode = "webgpu_hw_ts";
        }
        return this.mode;
    }

    public getFallbackReason(): string {
        return this.lostReason;
    }

    public renderFrame(input: RendererRenderInput): CockpitRenderFrameResult {
        if (this.headless || this.canvas === null) {
            return { rendered: false, backend: this.mode, governor: this.governor.snapshot() };
        }
        const swapped = this.pendingCanvasSwap;
        this.pendingCanvasSwap = null;

        if (!input.paused) {
            const govEst = 148 + Math.sin(input.timeSec * 1.4) * 34 + (input.cl0To12.frAnomalyFlag > 0 ? 78 : 0);
            const normEst = Math.min(1, 0.34 + 0.18 * Math.sin(input.timeSec * 0.9) + (input.cl0To12.frAnomalyFlag > 0 ? 0.36 : 0));
            this.gpuSeries.push(Math.max(40, govEst));
            this.normSeries.push(normEst);
            if (this.gpuSeries.length > 140) {
                this.gpuSeries.shift();
                this.normSeries.shift();
            }
        }

        if (this.device !== null && this.context !== null && this.globePipe !== null && this.overlayPipe !== null) {
            try {
                const ok = this.renderWebGpuFrame(input);
                if (ok) {
                    const status = this.getBackendStatus();
                    return {
                        rendered: true,
                        backend: status,
                        governor: this.governor.snapshot(),
                        ...(swapped !== null ? { canvasReplaced: swapped } : {}),
                    };
                }
            } catch {
                this.activateFallback2d("render_exception");
            }
        }

        if (this.ctx2d === null) {
            this.activateFallback2d(this.lostReason || "2d_init");
        }
        if (this.ctx2d !== null) {
            this.render2dInstrumentFrame(this.ctx2d, input);
        }
        return {
            rendered: true,
            backend: this.getBackendStatus(),
            governor: this.governor.snapshot(),
            ...(swapped !== null ? { canvasReplaced: swapped } : {}),
        };
    }

    private renderWebGpuFrame(input: RendererRenderInput): boolean {
        if (
            this.device === null ||
            this.context === null ||
            this.uniformBuf === null ||
            this.overlayBuf === null ||
            this.device.queue.writeBuffer === undefined
        ) {
            return false;
        }
        const cam = input.camera;
        const aspect = Math.max(0.2, this.cssW / Math.max(1, this.cssH));
        const ex = Math.sin(cam.yawRad) * Math.cos(cam.pitchRad) * cam.distance;
        const ey = Math.sin(cam.pitchRad) * cam.distance;
        const ez = Math.cos(cam.yawRad) * Math.cos(cam.pitchRad) * cam.distance;
        mat4PerspectiveWebGpu(this.projMat, 0.82, aspect, 0.1, 40.0);
        mat4LookAt(this.viewMat, ex, ey, ez, 0, 0, 0);
        mat4Mul(this.vpMat, this.projMat, this.viewMat);
        mat4Invert(this.invVpMat, this.vpMat);

        this.uniformData.set(this.vpMat, 0);
        this.uniformData.set(this.invVpMat, 16);
        this.uniformData[32] = ex;
        this.uniformData[33] = ey;
        this.uniformData[34] = ez;
        this.uniformData[35] = input.lensId === 1 ? 0.85 : cam.projBlend;
        this.uniformData[36] = this.cssW * this.dpr;
        this.uniformData[37] = this.cssH * this.dpr;
        this.uniformData[38] = input.timeSec;
        this.uniformData[39] = this.dpr;
        this.uniformData[40] = input.pointerXNorm * 2 - 1;
        this.uniformData[41] = 1 - input.pointerYNorm * 2;
        this.uniformData[42] = input.lensId;
        this.uniformData[43] = -1;
        this.uniformData[44] = this.governor.currentAgentCount();
        this.uniformData[45] = input.safetyCaps.maxVramMiB;
        this.uniformData[46] = input.safetyCaps.maxThermalDutyPct;
        this.uniformData[47] = 18;
        this.device.queue.writeBuffer(this.uniformBuf, 0, this.uniformData);

        this.overlayBatch.buildForLens(input.lensId, input.cl0To12);
        if (this.overlayBatch.count > 0) {
            this.device.queue.writeBuffer(this.overlayBuf, 0, this.overlayBatch.data);
        }

        const view = this.context.getCurrentTexture().createView();
        const encoder = this.device.createCommandEncoder();
        const tsWrites = this.governor.timestampWritesForPass(0);
        const clear = input.theme === "dark" ? { r: 0.067, g: 0.067, b: 0.075, a: 1 } : { r: 0.925, g: 0.91, b: 0.875, a: 1 };
        const desc: GpuRenderPassDescriptorLike =
            tsWrites !== undefined
                ? { colorAttachments: [{ view, clearValue: clear, loadOp: "clear", storeOp: "store" }], timestampWrites: tsWrites }
                : { colorAttachments: [{ view, clearValue: clear, loadOp: "clear", storeOp: "store" }] };
        const pass = encoder.beginRenderPass(desc);
        if (pass.setPipeline !== undefined && pass.setBindGroup !== undefined) {
            pass.setPipeline(this.globePipe);
            pass.setBindGroup(0, this.globeBind);
            pass.draw(3, 1, 0, 0);
            if (this.overlayBatch.count > 0) {
                pass.setPipeline(this.overlayPipe);
                pass.setBindGroup(0, this.overlayBind);
                pass.draw(6, this.overlayBatch.count, 0, 0);
            }
        }
        pass.end();
        this.governor.encodeResolve(encoder);
        this.device.queue.submit([encoder.finish()]);
        this.governor.scheduleReadbackNMinus2();
        if (!this.governor.isHardwareEnabled()) {
            const est: number[] = [];
            for (let i = 0; i < PASS_COUNT; i += 1) {
                est.push((PASS_BUDGETS_US[i] ?? 20) * 0.78);
            }
            this.governor.ingestSyntheticPassUs(est);
        }
        return true;
    }

    private render2dInstrumentFrame(ctx: CanvasRenderingContext2D, input: RendererRenderInput): void {
        const w = this.cssW;
        const h = this.cssH;
        const p = input.theme === "dark" ? PAL_DARK : PAL_LIGHT;
        ctx.save();
        ctx.scale(this.dpr, this.dpr);
        ctx.fillStyle = p.well;
        ctx.fillRect(0, 0, w, h);

        ctx.strokeStyle = p.rule;
        ctx.lineWidth = 0.5;
        ctx.globalAlpha = 0.45;
        const step = 32;
        ctx.beginPath();
        for (let x = step; x < w; x += step) {
            ctx.moveTo(x, 0);
            ctx.lineTo(x, h);
        }
        for (let y = step; y < h; y += step) {
            ctx.moveTo(0, y);
            ctx.lineTo(w, y);
        }
        ctx.stroke();
        ctx.globalAlpha = 1;

        if (input.lensId === 0) {
            this.drawHyperbolicDisk(ctx, w, h, p, input);
        } else if (input.lensId === 1) {
            this.drawGlobeTopology(ctx, w, h, p, input);
        } else if (input.lensId === 2) {
            this.drawLatticeProver(ctx, w, h, p, input);
        } else if (input.lensId === 3) {
            this.drawSabMatrix(ctx, w, h, p, input);
        } else {
            this.drawChaosScope(ctx, w, h, p, input);
        }

        if (!this.governor.isHardwareEnabled()) {
            const scale = Math.min(1, this.governor.currentAgentCount() / 16384);
            const est: number[] = [];
            for (let i = 0; i < PASS_COUNT; i += 1) {
                const base = PASS_BUDGETS_US[i] ?? 24;
                est.push(i === 2 ? base * (0.4 + 0.5 * scale) : base * 0.72);
            }
            this.governor.ingestSyntheticPassUs(est);
        }
        ctx.restore();
    }

    private drawHyperbolicDisk(ctx: CanvasRenderingContext2D, w: number, h: number, p: Palette, input: RendererRenderInput): void {
        const cx = w * 0.5;
        const cy = h * 0.53;
        const R = Math.min(w - 72, h - 98) * 0.44;
        const fx = Math.sin(input.camera.yawRad) * 0.22;
        const fy = Math.sin(input.camera.pitchRad) * 0.16;

        ctx.fillStyle = p.card;
        ctx.beginPath();
        ctx.arc(cx, cy, R, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = p.ink;
        ctx.lineWidth = 1.4;
        ctx.stroke();

        ctx.font = "10px ui-monospace, monospace";
        ctx.fillStyle = p.muted;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        for (let d = 0; d < 360; d += 30) {
            const a = (d * Math.PI) / 180;
            const inner = d % 90 === 0 ? R - 8 : R - 5;
            ctx.beginPath();
            ctx.strokeStyle = d % 90 === 0 ? p.ink : p.rule;
            ctx.lineWidth = d % 90 === 0 ? 1.2 : 1;
            ctx.moveTo(cx + Math.cos(a) * inner, cy + Math.sin(a) * inner);
            ctx.lineTo(cx + Math.cos(a) * R, cy + Math.sin(a) * R);
            ctx.stroke();
            if (d % 90 === 0) {
                ctx.fillText(String(d) + "\u00b0", cx + Math.cos(a) * (R + 16), cy + Math.sin(a) * (R + 16));
            }
        }

        const rings = [0.28, 0.52, 0.74, 0.9];
        ctx.strokeStyle = p.rule;
        ctx.lineWidth = 1;
        for (const rr of rings) {
            ctx.beginPath();
            for (let s = 0; s <= 72; s += 1) {
                const a = (s / 72) * Math.PI * 2;
                const pt = mobius(-fx, -fy, Math.cos(a) * rr, Math.sin(a) * rr);
                const px = cx + pt[0] * R;
                const py = cy + pt[1] * R;
                if (s === 0) ctx.moveTo(px, py);
                else ctx.lineTo(px, py);
            }
            ctx.stroke();
        }

        const nodes: Array<{ x: number; y: number; tone: number; r: number }> = [];
        const t = input.paused ? 0 : input.timeSec;
        for (let i = 0; i < 42; i += 1) {
            const ring = i < 6 ? 0.24 : i < 18 ? 0.52 : 0.79;
            const ang = (i * 2.39996) + t * (i < 6 ? 0.08 : -0.03);
            const pt = mobius(-fx, -fy, Math.cos(ang) * ring, Math.sin(ang) * ring);
            const tone = i % 13 === 0 && input.cl0To12.frAnomalyFlag > 0 ? 3 : i % 7 === 0 ? 2 : i % 3 === 0 ? 1 : 0;
            nodes.push({ x: cx + pt[0] * R, y: cy + pt[1] * R, tone, r: i < 6 ? 5.2 : 3.4 });
        }

        for (let i = 0; i < 22; i += 1) {
            const a = nodes[i];
            const b = nodes[(i * 3 + 5) % nodes.length];
            const isOnion = i % 5 === 0;
            ctx.beginPath();
            ctx.strokeStyle = isOnion ? p.accent : i % 2 === 0 ? p.blue : p.green;
            ctx.globalAlpha = isOnion ? 0.72 : 0.26;
            ctx.lineWidth = isOnion ? 1.6 : 1;
            const mx = (a.x + b.x) * 0.5 * 0.88 + cx * 0.12;
            const my = (a.y + b.y) * 0.5 * 0.88 + cy * 0.12;
            ctx.moveTo(a.x, a.y);
            ctx.quadraticCurveTo(mx, my, b.x, b.y);
            ctx.stroke();
            if (isOnion) {
                const u = ((t * 0.35 + i * 0.17) % 1 + 1) % 1;
                const px = (1 - u) * (1 - u) * a.x + 2 * (1 - u) * u * mx + u * u * b.x;
                const py = (1 - u) * (1 - u) * a.y + 2 * (1 - u) * u * my + u * u * b.y;
                ctx.globalAlpha = 1;
                ctx.fillStyle = p.accent;
                ctx.beginPath();
                ctx.arc(px, py, 2.8, 0, Math.PI * 2);
                ctx.fill();
            }
        }
        ctx.globalAlpha = 1;

        for (const n of nodes) {
            ctx.fillStyle = n.tone === 3 ? p.vermilion : n.tone === 2 ? p.amber : n.tone === 1 ? p.blue : p.green;
            ctx.beginPath();
            ctx.arc(n.x, n.y, n.r, 0, Math.PI * 2);
            ctx.fill();
            ctx.strokeStyle = p.card;
            ctx.lineWidth = 1;
            ctx.stroke();
        }

        if (input.pointerActive) {
            const mx = input.pointerXNorm * w;
            const my = input.pointerYNorm * h;
            const dx = (mx - cx) / R;
            const dy = (my - cy) / R;
            const z = Math.min(0.999, Math.hypot(dx, dy));
            const hdist = Math.atanh(z) * 2;
            ctx.strokeStyle = p.accent;
            ctx.lineWidth = 1;
            ctx.setLineDash([4, 4]);
            ctx.beginPath();
            ctx.moveTo(mx - 12, my);
            ctx.lineTo(mx + 12, my);
            ctx.moveTo(mx, my - 12);
            ctx.lineTo(mx, my + 12);
            ctx.stroke();
            ctx.setLineDash([]);
            ctx.fillStyle = p.ink;
            ctx.textAlign = "left";
            ctx.fillText("|z|=" + z.toFixed(3) + " dH=" + hdist.toFixed(2), Math.min(w - 132, mx + 12), Math.max(16, my - 10));
        }

        ctx.fillStyle = p.muted;
        ctx.textAlign = "left";
        ctx.fillText(w < 480 ? "POINCARE DISK | pass_07" : "POINCARE DISK  |  pass_07  |  SPHINX 3-HOP", 14, 18);
    }

    private drawGlobeTopology(ctx: CanvasRenderingContext2D, w: number, h: number, p: Palette, input: RendererRenderInput): void {
        const cx = w * 0.5;
        const cy = h * 0.5;
        const R = Math.min(w, h) * 0.4 * Math.min(1.35, Math.max(0.75, 3.15 / input.camera.distance));
        const yaw = input.camera.yawRad + (input.paused ? 0 : input.timeSec * 0.14);
        const pitch = input.camera.pitchRad;

        ctx.fillStyle = p.card;
        ctx.beginPath();
        ctx.arc(cx, cy, R, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = p.ink;
        ctx.lineWidth = 1.4;
        ctx.stroke();

        for (let lat = -60; lat <= 60; lat += 30) {
            ctx.beginPath();
            ctx.strokeStyle = lat === 0 ? p.muted : p.rule;
            ctx.lineWidth = lat === 0 ? 1.15 : 0.8;
            let open = false;
            for (let lon = -180; lon <= 180; lon += 6) {
                const pt = projectGlobe(lat, lon, yaw, pitch);
                if (pt[2] >= 0) {
                    const px = cx + pt[0] * R;
                    const py = cy - pt[1] * R;
                    if (!open) { ctx.moveTo(px, py); open = true; } else { ctx.lineTo(px, py); }
                } else {
                    open = false;
                }
            }
            ctx.stroke();
        }
        for (let lon = -180; lon < 180; lon += 30) {
            ctx.beginPath();
            ctx.strokeStyle = lon === 0 ? p.muted : p.rule;
            ctx.lineWidth = lon === 0 ? 1.15 : 0.8;
            let open = false;
            for (let lat = -90; lat <= 90; lat += 6) {
                const pt = projectGlobe(lat, lon, yaw, pitch);
                if (pt[2] >= 0) {
                    const px = cx + pt[0] * R;
                    const py = cy - pt[1] * R;
                    if (!open) { ctx.moveTo(px, py); open = true; } else { ctx.lineTo(px, py); }
                } else {
                    open = false;
                }
            }
            ctx.stroke();
        }

        const projected = HUBS.map((hub) => {
            const pt = projectGlobe(hub[0], hub[1], yaw, pitch);
            return { x: cx + pt[0] * R, y: cy - pt[1] * R, z: pt[2], code: hub[2] };
        });
        const t = input.paused ? 0 : input.timeSec;
        for (let i = 0; i < projected.length; i += 1) {
            const a = projected[i];
            const b = projected[(i * 2 + 3) % projected.length];
            if (a.z < -0.15 && b.z < -0.15) continue;
            const fec = i % 3 === 0;
            const mx = (a.x + b.x) * 0.5 + (a.x + b.x - 2 * cx) * 0.14;
            const my = (a.y + b.y) * 0.5 - Math.max(18, Math.hypot(a.x - b.x, a.y - b.y) * 0.18);
            ctx.beginPath();
            ctx.strokeStyle = fec ? p.purple : p.blue;
            ctx.globalAlpha = 0.45;
            ctx.lineWidth = fec ? 1.3 : 1;
            ctx.moveTo(a.x, a.y);
            ctx.quadraticCurveTo(mx, my, b.x, b.y);
            ctx.stroke();
            const u = ((t * 0.28 + i * 0.19) % 1 + 1) % 1;
            const px = (1 - u) * (1 - u) * a.x + 2 * (1 - u) * u * mx + u * u * b.x;
            const py = (1 - u) * (1 - u) * a.y + 2 * (1 - u) * u * my + u * u * b.y;
            ctx.globalAlpha = 0.95;
            ctx.fillStyle = fec ? p.accent : p.green;
            ctx.beginPath();
            ctx.arc(px, py, 2.5, 0, Math.PI * 2);
            ctx.fill();
        }
        ctx.globalAlpha = 1;
        ctx.font = "10px ui-monospace, monospace";
        ctx.textAlign = "left";
        for (const hnode of projected) {
            if (hnode.z < 0) continue;
            ctx.fillStyle = p.blue;
            ctx.beginPath();
            ctx.arc(hnode.x, hnode.y, 4.2, 0, Math.PI * 2);
            ctx.fill();
            ctx.fillStyle = p.ink;
            ctx.fillText(hnode.code, hnode.x + 7, hnode.y + 3);
        }
        ctx.fillStyle = p.muted;
        ctx.fillText("ORTHOGRAPHIC GRATICULE  |  MTU 1152 B  |  GF(256) CAUCHY FEC", 14, 18);
    }

    private drawLatticeProver(ctx: CanvasRenderingContext2D, w: number, h: number, p: Palette, input: RendererRenderInput): void {
        const pad = 20;
        ctx.font = "10px ui-monospace, monospace";
        ctx.fillStyle = p.muted;
        ctx.textAlign = "left";
        ctx.fillText("LATTICEFOLD+ 16-ARY TREE  |  AJTAI NORM  |  FP61EXT2 SUMCHECK", pad, 18);

        const layers = [16, 8, 4, 1];
        const treeTop = 42;
        const treeH = h * 0.44;
        const coords: Array<Array<readonly [number, number]>> = [];
        for (let l = 0; l < layers.length; l += 1) {
            const count = layers[l];
            const y = treeTop + (l / (layers.length - 1)) * treeH;
            const row: Array<readonly [number, number]> = [];
            for (let i = 0; i < count; i += 1) {
                const x = pad + 18 + ((i + 0.5) / count) * (w - pad * 2 - 36);
                row.push([x, y]);
            }
            coords.push(row);
        }
        const active = Math.floor(input.timeSec * 3) % 16;
        for (let l = 0; l < coords.length - 1; l += 1) {
            const src = coords[l];
            const dst = coords[l + 1];
            for (let i = 0; i < src.length; i += 1) {
                const target = dst[Math.floor(i / (src.length / dst.length))];
                const hot = l === 0 ? i === active : false;
                ctx.beginPath();
                ctx.strokeStyle = hot ? p.accent : p.rule;
                ctx.lineWidth = hot ? 1.8 : 1;
                ctx.moveTo(src[i][0], src[i][1]);
                ctx.lineTo(target[0], target[1]);
                ctx.stroke();
            }
        }
        for (let l = 0; l < coords.length; l += 1) {
            for (let i = 0; i < coords[l].length; i += 1) {
                const pt = coords[l][i];
                ctx.fillStyle = l === 3 ? p.accent : l === 0 && i === active ? p.blue : p.green;
                ctx.beginPath();
                ctx.arc(pt[0], pt[1], l === 3 ? 7 : l === 2 ? 5 : 3.6, 0, Math.PI * 2);
                ctx.fill();
            }
        }

        const meterY = treeTop + treeH + 28;
        const meterW = w - pad * 2;
        ctx.fillStyle = p.card;
        ctx.strokeStyle = p.rule;
        ctx.fillRect(pad, meterY, meterW, 24);
        ctx.strokeRect(pad, meterY, meterW, 24);
        const normVal = Math.min(1664, 920 + Math.round(Math.sin(input.timeSec * 1.1) * 280) + (input.cl0To12.frAnomalyFlag > 0 ? 520 : 0));
        const fillW = Math.min(meterW, (normVal / 1664) * meterW);
        ctx.fillStyle = normVal > 1450 ? p.vermilion : p.blue;
        ctx.fillRect(pad + 1, meterY + 1, Math.max(4, fillW - 2), 22);
        ctx.fillStyle = p.ink;
        ctx.fillText("AJTAI CENTERED NORM |c| = " + String(normVal) + " / 1664  (q = 3329)", pad, meterY - 7);

        const barTop = meterY + 46;
        const barH = Math.max(40, h - barTop - 22);
        const bw = (meterW - 15 * 4) / 16;
        const cl18 = input.cl17To24.cl18;
        ctx.fillStyle = p.muted;
        ctx.fillText(
            "SUMCHECK ROUNDS  NTT " + String(cl18.lastNttUs || 184) + " us  SC " + String(cl18.lastSumcheckUs || 92) + " us  MK " + String(cl18.lastMerkleUs || 61) + " us",
            pad,
            barTop - 6,
        );
        for (let i = 0; i < 16; i += 1) {
            const energy = 0.25 + 0.65 * Math.abs(Math.sin(i * 0.52 + input.timeSec * 1.3));
            const bh = energy * barH;
            const bx = pad + i * (bw + 4);
            ctx.fillStyle = i === 15 ? p.purple : p.green;
            ctx.fillRect(bx, barTop + barH - bh, bw, bh);
        }
    }

    private drawSabMatrix(ctx: CanvasRenderingContext2D, w: number, h: number, p: Palette, input: RendererRenderInput): void {
        const pad = 18;
        ctx.font = "10px ui-monospace, monospace";
        ctx.fillStyle = p.muted;
        ctx.textAlign = "left";
        ctx.fillText("SAB 5,115,904 B  |  32 CACHE LINES (128 B)  |  SPSC + TRIPLE PLANE", pad, 18);

        const cols = 8;
        const rows = 4;
        const gridW = w - pad * 2;
        const gridH = Math.min(168, h * 0.45);
        const cw = (gridW - (cols - 1) * 6) / cols;
        const ch = (gridH - (rows - 1) * 6) / rows;
        const f = input.cl0To12;

        for (let i = 0; i < 32; i += 1) {
            const r = Math.floor(i / cols);
            const c = i % cols;
            const x = pad + c * (cw + 6);
            const y = 30 + r * (ch + 6);
            const isFree = i >= 25;
            const isFault = i === 3 && f.frAnomalyFlag > 0;
            const ok =
                i < 5 ? f.validBase :
                i < 9 ? f.validCl5 :
                i < 13 ? f.validCl9 :
                i === 13 ? input.cl13To16.cl13.valid :
                i === 14 ? input.cl13To16.cl14.valid :
                i === 15 ? input.cl13To16.cl15.valid :
                i === 16 ? input.cl13To16.cl16.valid :
                i === 17 ? input.cl17To24.cl17.valid :
                i === 18 ? input.cl17To24.cl18.valid :
                i === 19 ? input.cl17To24.cl19.valid :
                i === 20 ? input.cl17To24.cl20.valid :
                i === 21 ? input.cl17To24.cl21.valid :
                i === 22 ? input.cl17To24.cl22.valid :
                i === 23 ? input.cl17To24.cl23.valid :
                i === 24 ? input.cl17To24.cl24.valid : false;

            ctx.fillStyle = p.card;
            ctx.strokeStyle = isFault ? p.vermilion : ok ? p.green : p.rule;
            ctx.lineWidth = isFault || ok ? 1.3 : 1;
            ctx.fillRect(x, y, cw, ch);
            ctx.strokeRect(x, y, cw, ch);
            ctx.fillStyle = p.ink;
            ctx.fillText("CL" + String(i), x + 5, y + 13);
            ctx.fillStyle = isFree ? p.muted : isFault ? p.vermilion : ok ? p.green : p.muted;
            ctx.fillText(CL_TAGS[i] ?? "", x + 5, y + Math.min(ch - 5, 26));
        }

        const botY = 30 + gridH + 14;
        const botH = Math.max(70, h - botY - 46);
        const midX = pad + gridW * 0.42;

        ctx.fillStyle = p.card;
        ctx.strokeStyle = p.rule;
        ctx.fillRect(pad, botY, gridW * 0.38, botH);
        ctx.strokeRect(pad, botY, gridW * 0.38, botH);
        const gcx = pad + gridW * 0.19;
        const gcy = botY + botH * 0.54;
        const gr = Math.min(botH * 0.35, gridW * 0.11);
        const occ = Math.min(1, ((f.spscWriteHead - f.spscReadTail) >>> 0) / 4096);
        ctx.strokeStyle = p.rule;
        ctx.lineWidth = 7;
        ctx.beginPath();
        ctx.arc(gcx, gcy, gr, 0, Math.PI * 2);
        ctx.stroke();
        ctx.strokeStyle = occ > 0.7 ? p.vermilion : p.blue;
        ctx.beginPath();
        ctx.arc(gcx, gcy, gr, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.max(0.06, occ));
        ctx.stroke();
        ctx.fillStyle = p.ink;
        ctx.textAlign = "center";
        ctx.fillText("SPSC " + String((f.spscWriteHead - f.spscReadTail) >>> 0) + "/4096", gcx, gcy + 2);
        ctx.textAlign = "left";

        ctx.fillStyle = p.card;
        ctx.strokeStyle = p.rule;
        ctx.fillRect(midX, botY, gridW * 0.58, botH);
        ctx.strokeRect(midX, botY, gridW * 0.58, botH);
        const pw = (gridW * 0.58 - 40) / 3;
        const roles = ["READ", "READY", "WRITE"];
        const planes = [f.activePlane, f.readyPlane, f.writePlane];
        for (let k = 0; k < 3; k += 1) {
            const px = midX + 10 + k * (pw + 10);
            const py = botY + 26;
            const col = k === 0 ? p.green : k === 1 ? p.blue : p.amber;
            ctx.strokeStyle = col;
            ctx.lineWidth = 1.5;
            ctx.strokeRect(px, py, pw, botH - 36);
            ctx.fillStyle = col;
            ctx.fillText(roles[k] + "  P" + String(planes[k]), px + 8, py + 18);
            ctx.fillStyle = p.muted;
            ctx.fillText("1.31 MiB", px + 8, py + 34);
        }
        ctx.fillStyle = p.ink;
        ctx.fillText("TRIPLE PLANE EPOCH " + String(f.epoch) + (f.planeDirty ? "  [DIRTY]" : "  [SYNC]"), midX + 10, botY + 15);
    }

    private drawChaosScope(ctx: CanvasRenderingContext2D, w: number, h: number, p: Palette, input: RendererRenderInput): void {
        const pad = 22;
        const top = 34;
        const sw = w - pad * 2;
        const sh = Math.max(90, h - top - 34);
        ctx.font = "10px ui-monospace, monospace";
        ctx.fillStyle = p.muted;
        ctx.textAlign = "left";
        ctx.fillText("OSCILLOSCOPE  |  GPU US vs 300 US CAP  |  FLIGHT RECORDER 16,384 SLOTS", pad, 18);

        ctx.fillStyle = p.card;
        ctx.strokeStyle = p.rule;
        ctx.fillRect(pad, top, sw, sh);
        ctx.strokeRect(pad, top, sw, sh);

        const maxUs = 360;
        const capY = top + sh - (input.safetyCaps.maxVramMiB >= 128 ? (300 / maxUs) * sh : 0);
        ctx.strokeStyle = p.vermilion;
        ctx.setLineDash([5, 4]);
        ctx.beginPath();
        ctx.moveTo(pad, capY);
        ctx.lineTo(pad + sw, capY);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.fillStyle = p.vermilion;
        ctx.fillText("300 us LIMIT", pad + sw - 78, capY - 5);

        const n = this.gpuSeries.length;
        if (n > 1) {
            ctx.strokeStyle = p.blue;
            ctx.lineWidth = 1.8;
            ctx.beginPath();
            for (let i = 0; i < n; i += 1) {
                const x = pad + (i / (n - 1)) * sw;
                const y = top + sh - Math.min(1, this.gpuSeries[i] / maxUs) * sh;
                if (i === 0) ctx.moveTo(x, y);
                else ctx.lineTo(x, y);
            }
            ctx.stroke();

            ctx.strokeStyle = p.purple;
            ctx.lineWidth = 1.4;
            ctx.beginPath();
            for (let i = 0; i < n; i += 1) {
                const x = pad + (i / (n - 1)) * sw;
                const y = top + sh - Math.min(1, this.normSeries[i]) * sh;
                if (i === 0) ctx.moveTo(x, y);
                else ctx.lineTo(x, y);
            }
            ctx.stroke();
        }

        for (const ev of input.recentEvents) {
            if (ev.severity < FlightSeverity.Warn) continue;
            const rel = (ev.slotIndex % 128) / 127;
            const x = pad + rel * sw;
            ctx.strokeStyle = ev.severity >= FlightSeverity.Critical ? p.vermilion : ev.severity >= FlightSeverity.Abort ? p.accent : p.amber;
            ctx.lineWidth = 1.3;
            ctx.beginPath();
            ctx.moveTo(x, top);
            ctx.lineTo(x, top + sh);
            ctx.stroke();
        }

        const cursorX = pad + ((input.scrubberSlot % 128) / 127) * sw;
        ctx.strokeStyle = p.ink;
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.moveTo(cursorX, top);
        ctx.lineTo(cursorX, top + sh);
        ctx.stroke();

        ctx.fillStyle = p.blue;
        ctx.fillText("GPU FRAME (us)", pad, top + sh + 16);
        ctx.fillStyle = p.purple;
        ctx.fillText("Q8.24 NORM CLIP", pad + 115, top + sh + 16);
        ctx.fillStyle = p.ink;
        ctx.fillText("CURSOR SLOT #" + String(input.scrubberSlot), pad + sw - 118, top + sh + 16);
    }

    public destroy(): void {
        this.destroyed = true;
        if (this.resizeObs !== null) {
            this.resizeObs.disconnect();
            this.resizeObs = null;
        }
        this.governor.destroy();
        if (this.uniformBuf !== null) {
            this.uniformBuf.destroy();
            this.uniformBuf = null;
        }
        if (this.overlayBuf !== null) {
            this.overlayBuf.destroy();
            this.overlayBuf = null;
        }
        if (this.device !== null) {
            this.device.destroy();
            this.device = null;
        }
        this.context = null;
        this.ctx2d = null;
    }
}