import { makeProjector, mat4Invert, mat4LookAt, mat4Mul, mat4PerspectiveWebGpu, projectPoint, type OrbitCameraState, type ProjBasis } from "./camera_math.js";
import type { FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import type { LensId } from "./lenses.js";
import { MAX_OVERLAY_PRIMITIVES, OverlayBatchBuilder } from "./overlay_builder.js";
import type { TelemetryFrame } from "./sab_cl0_cl12_reader.js";
import type { Cl13ToCl16Snapshot } from "./sab_cl13_cl16_reader.js";
import type { Cl17ToCl24Snapshot } from "./sab_cl17_cl24_reader.js";
import type { DeviceSafetyCaps } from "./safety_controls.js";
import { PASS_BUDGETS_US, PASS_COUNT, TimestampGovernor, type GovernorSnapshot } from "./timestamp_governor.js";
import type { CockpitTheme, GpuBufferLike, GpuCanvasContextLike, GpuDeviceLike, GpuNavigatorEntryLike, GpuRenderPassDescriptorLike, RenderViewportMode } from "./webgpu_types.js";

export type RendererBackendStatus = "webgpu_hw_ts" | "webgpu_ts_pending" | "fallback_2d" | "headless";
export interface RendererRenderInput {
  readonly lensId: LensId; readonly theme: CockpitTheme; readonly camera: OrbitCameraState;
  readonly pointerXNorm: number; readonly pointerYNorm: number; readonly pointerActive: boolean;
  readonly paused: boolean; readonly cl0To12: TelemetryFrame; readonly cl13To16: Cl13ToCl16Snapshot;
  readonly cl17To24: Cl17ToCl24Snapshot; readonly scrubberSlot: number;
  readonly recentEvents: readonly FlightRecorderEvent[]; readonly safetyCaps: DeviceSafetyCaps;
  readonly timeSec: number; readonly renderMode?: RenderViewportMode; readonly faultPulse?: number;
}
export interface CockpitRenderFrameResult {
  readonly rendered: boolean; readonly backend: RendererBackendStatus;
  readonly governor: GovernorSnapshot; readonly canvasReplaced?: HTMLCanvasElement;
}
interface NavGpu { readonly gpu?: GpuNavigatorEntryLike; }
type Ln = [number, number, number, number, number, number, number, number];
type Qd = [number, number, number, number, number, number, number, number, number, number, number, number, number];
type Pt = [number, number, number, number, number, number, number];
type Lb = [number, number, number, string, number, CanvasTextAlign];
interface Sc {
  ln: Ln[]; qd: Qd[]; pt: Pt[]; lb: Lb[];
  ban: string; gR: number; gX: number; gY: number; aj: number;
  hX: number; hY: number; hT: string;
}

const C_INK = 0, C_MUT = 1, C_RUL = 2, C_HI = 3, C_ORG = 4, C_GRN = 5, C_AQA = 6, C_BLU = 7, C_YLW = 8, C_RED = 9, C_PRP = 10, C_CRD = 11, C_WEL = 12;
const PD = ["#ebdbb2", "#a89984", "#3c3836", "#504945", "#fe8019", "#b8bb26", "#8ec07c", "#83a598", "#fabd2f", "#fb4934", "#d3869b", "#242728", "#141617"];
const PL = ["#3c3836", "#665c54", "#d5c4a1", "#bdae93", "#af3a03", "#79740e", "#427b58", "#076678", "#b57614", "#9d0006", "#8f3f71", "#f2e5bc", "#ebdbb2"];
const RAMP = " .:-=+*#%@";
const POPS: readonly [number, number, string][] = [
  [35.7, 139.7, "TYO"], [37.8, -122.4, "SFO"], [40.7, -74, "NYC"], [50.1, 8.7, "FRA"],
  [51.5, -0.1, "LON"], [1.3, 103.8, "SIN"], [-33.9, 151.2, "SYD"], [-23.5, -46.6, "GRU"],
  [52.4, 4.9, "AMS"], [39, -77.5, "IAD"], [19.1, 72.9, "BOM"], [37.5, 127, "ICN"],
  [47.4, 8.5, "ZRH"], [43.7, -79.4, "YYZ"], [-26.2, 28, "JNB"], [35.8, 140.4, "NRT"],
];
const BRL = [1, 8, 2, 16, 4, 32, 64, 128];
const TA = [0, 0, 0, 1], TB = [0, 0, 0, 1], TC = [0, 0, 0, 1], TD = [0, 0, 0, 1];
const PI2 = Math.PI * 2;
const rad = (d: number): number => (d * Math.PI) / 180;
const ll = (la: number, lo: number, r = 1): [number, number, number] => {
  const a = rad(la), o = rad(lo), c = Math.cos(a) * r;
  return [c * Math.sin(o), Math.sin(a) * r, c * Math.cos(o)];
};
const P = projectPoint;
const Q = (s: Sc, a: number[], b: number[], c: number[], d: number[], col: number, fa: number, sc: number, sa: number, zb = 0): void => {
  s.qd.push([a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1], (a[2] + b[2] + c[2] + d[2]) * 0.25 + zb, col, fa, sc, sa]);
};
const L = (s: Sc, a: number[], b: number[], col: number, w: number, al: number, z?: number): void => {
  s.ln.push([a[0], a[1], b[0], b[1], z ?? (a[2] + b[2]) * 0.5, col, w, al]);
};

export class WebGpuCockpitRenderer {
  private cv: HTMLCanvasElement | null = null;
  private dev: GpuDeviceLike | null = null;
  private gctx: GpuCanvasContextLike | null = null;
  private c2: CanvasRenderingContext2D | null = null;
  private gov = new TimestampGovernor(null);
  private readonly hl: boolean;
  private readonly sBase: string;
  private mode: RendererBackendStatus;
  private uBuf: GpuBufferLike | null = null;
  private oBuf: GpuBufferLike | null = null;
  private gPipe: unknown = null;
  private oPipe: unknown = null;
  private gBg: unknown = null;
  private oBg: unknown = null;
  private readonly ob = new OverlayBatchBuilder();
  private readonly pM = new Float32Array(16);
  private readonly vM = new Float32Array(16);
  private readonly vp = new Float32Array(16);
  private readonly ivp = new Float32Array(16);
  private readonly uD = new Float32Array(48);
  private readonly wf: number[][] = [];
  private readonly pn: [number, number, number, number][] = [];
  private bM = new Uint8Array(0);
  private cC = new Uint8Array(0);
  private cZ = new Float32Array(0);
  private cH = new Uint8Array(0);
  private cw = 640;
  private ch = 380;
  private dpr = 1;
  private lr = "";
  private dead = false;
  private tk = 0;

  public constructor(headless = false, shaderBaseUrl = "/shaders") {
    this.hl = headless; this.sBase = shaderBaseUrl; this.mode = headless ? "headless" : "fallback_2d";
    for (let i = 0; i < 128; i += 1) {
      const sh = i < 16 ? 0.25 : i < 48 ? 0.5 : i < 92 ? 0.72 : 0.88;
      const y = 1 - (2 * (i + 0.5)) / 128, sr = Math.sqrt(Math.max(0, 1 - y * y)), th = i * 2.3999632;
      this.pn.push([sr * Math.cos(th) * sh, y * sh, sr * Math.sin(th) * sh, sh]);
    }
    for (let r = 0; r < 6; r += 1) this.wf.push(Array.from({ length: 44 }, (_, k) => 0.36 + 0.14 * Math.sin(k * 0.28 + r * 0.9)));
  }

  private g2(c: HTMLCanvasElement): CanvasRenderingContext2D | null { return c.getContext("2d", { willReadFrequently: true }); }

  public async init(canvas: HTMLCanvasElement | null): Promise<boolean> {
    if (this.hl || !canvas || typeof navigator === "undefined") { this.mode = this.hl ? "headless" : "fallback_2d"; return false; }
    this.cv = canvas; this.c2 = this.g2(canvas); this.syncSize();
    if (typeof document !== "undefined") { const a = document.createElement("canvas"); a.width = a.height = 128; void this.tryGpu(a); }
    return true;
  }

  private syncSize(): void {
    if (!this.cv) return;
    const rc = this.cv.getBoundingClientRect();
    const w = Math.max(260, Math.round(rc.width > 0 ? rc.width : this.cv.clientWidth || 640));
    const h = Math.max(220, Math.round(rc.height > 0 ? rc.height : this.cv.clientHeight || 380));
    const dpr = Math.min(2, Math.max(1, typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1));
    this.cw = w; this.ch = h; this.dpr = dpr;
    const pw = Math.round(w * dpr), ph = Math.round(h * dpr);
    if (this.cv.width !== pw || this.cv.height !== ph) { this.cv.width = pw; this.cv.height = ph; }
  }

  private async tryGpu(aux: HTMLCanvasElement): Promise<boolean> {
    const g = (navigator as unknown as NavGpu).gpu; if (!g) return false;
    try {
      const ad = await g.requestAdapter(); if (!ad) return false;
      const dv = await ad.requestDevice({ requiredFeatures: ad.features.has("timestamp-query") ? ["timestamp-query"] : [] });
      if (this.dead) { dv.destroy(); return false; }
      dv.addEventListener?.("uncapturederror", (e: Event) => { e.preventDefault(); this.dropGpu("uncaptured_gpu_error"); });
      void dv.lost?.then((i) => { if (!this.dead && this.dev === dv) this.dropGpu(i.reason || "device_lost"); });
      if (!dv.createShaderModule || !dv.createRenderPipeline || !dv.createBindGroupLayout || !dv.createPipelineLayout || !dv.createBindGroup || !dv.queue.writeBuffer) { dv.destroy(); return false; }
      const ft = async (n: string): Promise<string | null> => { try { const r = await fetch(this.sBase + "/" + n); return r.ok ? await r.text() : null; } catch { return null; } };
      const [wG, wO] = await Promise.all([ft("pass_02_globe_projection.wgsl"), ft("pass_05_telemetry_overlays.wgsl")]);
      if (!wG || !wO) { dv.destroy(); return false; }
      const mG = dv.createShaderModule({ code: wG, label: "pm_pass_02" }), mO = dv.createShaderModule({ code: wO, label: "pm_pass_05" });
      if ((mG.getCompilationInfo && (await mG.getCompilationInfo()).messages.some((m) => m.type === "error")) ||
          (mO.getCompilationInfo && (await mO.getCompilationInfo()).messages.some((m) => m.type === "error"))) { dv.destroy(); return false; }
      const fmt = g.getPreferredCanvasFormat?.() ?? "bgra8unorm";
      const uB = dv.createBuffer({ size: 192, usage: 0x48 }), oB = dv.createBuffer({ size: MAX_OVERLAY_PRIMITIVES * 64, usage: 0x88 });
      const e0 = { binding: 0, visibility: 3, buffer: { type: "uniform" } }, lG = dv.createBindGroupLayout({ entries: [e0] });
      const lO = dv.createBindGroupLayout({ entries: [e0, { binding: 1, visibility: 3, buffer: { type: "read-only-storage" } }] });
      const prim = { topology: "triangle-list" }, cp = { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha", operation: "add" };
      const pG = dv.createRenderPipeline({ layout: dv.createPipelineLayout({ bindGroupLayouts: [lG] }), vertex: { module: mG, entryPoint: "vs_fullscreen" }, fragment: { module: mG, entryPoint: "fs_globe_projection", targets: [{ format: fmt }] }, primitive: prim });
      const pO = dv.createRenderPipeline({ layout: dv.createPipelineLayout({ bindGroupLayouts: [lO] }), vertex: { module: mO, entryPoint: "vs_overlay" }, fragment: { module: mO, entryPoint: "fs_overlay", targets: [{ format: fmt, blend: { color: cp, alpha: { ...cp, srcFactor: "one" } } }] }, primitive: prim });
      const r0 = { binding: 0, resource: { buffer: uB } }, bG = dv.createBindGroup({ layout: lG, entries: [r0] });
      const bO = dv.createBindGroup({ layout: lO, entries: [r0, { binding: 1, resource: { buffer: oB } }] });
      const rc = aux.getContext("webgpu") as unknown as GpuCanvasContextLike | null;
      if (!rc) { uB.destroy(); oB.destroy(); dv.destroy(); return false; }
      rc.configure({ device: dv, format: fmt, alphaMode: "opaque" });
      this.dev = dv; this.gctx = rc; this.uBuf = uB; this.oBuf = oB; this.gPipe = pG; this.oPipe = pO; this.gBg = bG; this.oBg = bO;
      this.gov.destroy(); this.gov = new TimestampGovernor(dv); this.mode = "webgpu_ts_pending"; return true;
    } catch { return false; }
  }

  private dropGpu(r: string): void {
    this.lr = r; this.uBuf?.destroy(); this.oBuf?.destroy();
    this.uBuf = this.oBuf = null;
    if (this.dev) { try { this.dev.destroy(); } catch { void 0; } this.dev = null; }
    this.gctx = null; this.gPipe = this.oPipe = this.gBg = this.oBg = null;
    this.gov.destroy(); this.gov = new TimestampGovernor(null);
    this.mode = "fallback_2d";
  }

  public getGovernor(): TimestampGovernor { return this.gov; }
  public getFallbackReason(): string { return this.lr; }
  public getBackendStatus(): RendererBackendStatus {
    if (this.mode === "webgpu_ts_pending" && this.gov.snapshot().hardwareTimestampsActive) this.mode = "webgpu_hw_ts";
    return this.mode;
  }

  public renderFrame(inp: RendererRenderInput): CockpitRenderFrameResult {
    if (this.hl || !this.cv) return { rendered: false, backend: this.mode, governor: this.gov.snapshot() };
    const fp = Math.max(0, Math.min(1, inp.faultPulse ?? 0));
    if (!inp.paused && ++this.tk % 4 === 0) {
      for (let r = 5; r > 0; r -= 1) {
        const p = this.wf[r - 1], c = this.wf[r];
        for (let k = 0; k < c.length; k += 1) c[k] = p[k];
      }
      const f0 = this.wf[0], b = 0.4 + 0.14 * Math.sin(inp.timeSec * 1.45), an = inp.cl0To12.frAnomalyFlag > 0 ? 0.18 : 0;
      for (let k = 0; k < f0.length; k += 1) {
        const bell = Math.exp(-Math.pow((k / (f0.length - 1) - 0.62) / 0.085, 2));
        f0[k] = Math.min(0.98, Math.max(0.08, b + 0.12 * Math.sin(k * 0.48 - inp.timeSec * 4.2) + (fp * 0.62 + an * 0.55) * bell));
      }
    }
    if (this.dev && this.gctx && this.gPipe && this.oPipe) {
      try { this.gpuStep(inp); } catch { this.dropGpu("render_exception"); }
    }
    if (!this.gov.isHardwareEnabled()) {
      const sc = Math.min(1, this.gov.currentAgentCount() / 16384);
      const est: number[] = [];
      for (let i = 0; i < PASS_COUNT; i += 1) est.push((PASS_BUDGETS_US[i] ?? 24) * (i === 2 ? 0.42 + 0.48 * sc : 0.68 + fp * 0.18));
      this.gov.ingestSyntheticPassUs(est);
    }
    this.syncSize();
    if (!this.c2) this.c2 = this.g2(this.cv);
    if (this.c2) this.paint(this.c2, inp, fp);
    return { rendered: true, backend: this.getBackendStatus(), governor: this.gov.snapshot() };
  }

  private gpuStep(inp: RendererRenderInput): void {
    const dv = this.dev, gc = this.gctx, uB = this.uBuf, oB = this.oBuf;
    if (!dv || !gc || !uB || !oB || !dv.queue.writeBuffer) return;
    const c = inp.camera, ex = Math.sin(c.yawRad) * Math.cos(c.pitchRad) * c.distance, ey = Math.sin(c.pitchRad) * c.distance, ez = Math.cos(c.yawRad) * Math.cos(c.pitchRad) * c.distance;
    mat4PerspectiveWebGpu(this.pM, 0.82, 1, 0.1, 40); mat4LookAt(this.vM, ex, ey, ez, 0, 0, 0);
    mat4Mul(this.vp, this.pM, this.vM); mat4Invert(this.ivp, this.vp);
    this.uD.set(this.vp, 0); this.uD.set(this.ivp, 16);
    this.uD[32] = ex; this.uD[33] = ey; this.uD[34] = ez; this.uD[35] = inp.lensId === 1 ? 0.85 : c.projBlend;
    this.uD[36] = 128; this.uD[37] = 128; this.uD[38] = inp.timeSec; this.uD[39] = 1;
    this.uD[42] = inp.lensId; this.uD[44] = this.gov.currentAgentCount();
    dv.queue.writeBuffer(uB, 0, this.uD);
    this.ob.buildForLens(inp.lensId, inp.cl0To12);
    if (this.ob.count > 0) dv.queue.writeBuffer(oB, 0, this.ob.data);
    const view = gc.getCurrentTexture().createView(), enc = dv.createCommandEncoder(), ts = this.gov.timestampWritesForPass(0);
    const ca = [{ view, clearValue: { r: 0.08, g: 0.086, b: 0.09, a: 1 }, loadOp: "clear" as const, storeOp: "store" as const }];
    const desc: GpuRenderPassDescriptorLike = ts ? { colorAttachments: ca, timestampWrites: ts } : { colorAttachments: ca };
    const ps = enc.beginRenderPass(desc);
    ps.setPipeline?.(this.gPipe); ps.setBindGroup?.(0, this.gBg); ps.draw(3, 1, 0, 0);
    if (this.ob.count > 0) { ps.setPipeline?.(this.oPipe); ps.setBindGroup?.(0, this.oBg); ps.draw(6, this.ob.count, 0, 0); }
    ps.end(); this.gov.encodeResolve(enc); dv.queue.submit([enc.finish()]); this.gov.scheduleReadbackNMinus2();
  }

  private paint(ctx: CanvasRenderingContext2D, inp: RendererRenderInput, fp: number): void {
    const w = this.cw, h = this.ch, pal = inp.theme === "dark" ? PD : PL, m = inp.renderMode ?? "3d";
    ctx.save(); ctx.scale(this.dpr, this.dpr);
    ctx.fillStyle = pal[C_WEL]; ctx.fillRect(0, 0, w, h);
    if (m === "split") {
      const mid = w >> 1;
      const sL = this.scene(inp, 0, 0, mid, h, fp, true);
      ctx.save(); ctx.beginPath(); ctx.rect(0, 0, mid, h); ctx.clip();
      this.bgGrid(ctx, 0, 0, mid, h, pal); this.draw3D(ctx, sL, 0, 0, mid, h, pal); ctx.restore();
      const sR = this.scene(inp, mid, 0, w - mid, h, fp, false);
      ctx.save(); ctx.beginPath(); ctx.rect(mid, 0, w - mid, h); ctx.clip();
      this.drawAscii(ctx, sR, mid, 0, w - mid, h, pal, inp.camera); ctx.restore();
      ctx.fillStyle = pal[C_ORG]; ctx.fillRect(mid - 1, 0, 2, h);
      const t = "3D \u25c4 \u2503 \u25ba ASCII";
      ctx.font = "600 10px ui-monospace, monospace";
      const pw = ctx.measureText(t).width + 16;
      ctx.fillStyle = pal[C_CRD]; ctx.strokeStyle = pal[C_ORG]; ctx.lineWidth = 1.2;
      ctx.fillRect(mid - pw * 0.5, 8, pw, 20); ctx.strokeRect(mid - pw * 0.5, 8, pw, 20);
      ctx.fillStyle = pal[C_INK]; ctx.textAlign = "center"; ctx.textBaseline = "middle"; ctx.fillText(t, mid, 18);
    } else {
      const sc = this.scene(inp, 0, 0, w, h, fp, true);
      if (m === "ascii") this.drawAscii(ctx, sc, 0, 0, w, h, pal, inp.camera);
      else { this.bgGrid(ctx, 0, 0, w, h, pal); this.draw3D(ctx, sc, 0, 0, w, h, pal); }
    }
    ctx.restore();
  }

  private bgGrid(ctx: CanvasRenderingContext2D, vx: number, vy: number, vw: number, vh: number, pal: readonly string[]): void {
    ctx.strokeStyle = pal[C_RUL]; ctx.lineWidth = 0.55; ctx.globalAlpha = 0.36; ctx.beginPath();
    for (let x = vx + 32; x < vx + vw; x += 32) { ctx.moveTo(x, vy); ctx.lineTo(x, vy + vh); }
    for (let y = vy + 32; y < vy + vh; y += 32) { ctx.moveTo(vx, y); ctx.lineTo(vx + vw, y); }
    ctx.stroke(); ctx.globalAlpha = 1;
  }

  private scene(inp: RendererRenderInput, vx: number, vy: number, vw: number, vh: number, fp: number, hov: boolean): Sc {
    const s: Sc = { ln: [], qd: [], pt: [], lb: [], ban: "", gR: 0, gX: 0, gY: 0, aj: -1, hX: -1, hY: -1, hT: "" };
    const cx = vx + vw * 0.5, cy = vy + vh * 0.51, sc = Math.min(vw, vh) * 0.72, c = inp.camera;
    const b = makeProjector(c.yawRad, c.pitchRad, c.distance, cx, cy, sc, c.fov);
    const t = inp.paused ? 0 : inp.timeSec;
    if (inp.lensId === 0) this.sPoincare(s, b, inp, vx, vy, vw, vh, t, fp, hov);
    else if (inp.lensId === 1) this.sGlobe(s, b, cx, cy, sc, t);
    else if (inp.lensId === 2) this.sLattice(s, b, inp, t, fp);
    else if (inp.lensId === 3) this.sSab(s, b, inp, t, fp);
    else this.sChaos(s, b, inp, t, fp);
    return s;
  }

  private sPoincare(s: Sc, b: ProjBasis, inp: RendererRenderInput, vx: number, vy: number, vw: number, vh: number, t: number, fp: number, hov: boolean): void {
    s.ban = vw < 360 ? "POINCARE 3D | pass_07" : "3D POINCARE BALL | pass_07 | SPHINX 3-HOP ONION";
    for (let r = -2; r <= 2; r += 1) for (let k = 0; k < 32; k += 1) {
      const p0 = ll(r * 28, k * 11.25 - 180, 1.02), p1 = ll(r * 28, (k + 1) * 11.25 - 180, 1.02);
      P(b, p0[0], p0[1], p0[2], TA); P(b, p1[0], p1[1], p1[2], TB);
      const z = (TA[2] + TB[2]) * 0.5;
      L(s, TA, TB, r === 0 ? C_HI : C_RUL, r === 0 ? 1.15 : 0.75, Math.max(0.12, Math.min(1, 0.5 + z * 0.45)) * 0.6, z);
    }
    for (let m = 0; m < 6; m += 1) {
      const lo = rad(m * 30 - 90), cl = Math.cos(lo), sl = Math.sin(lo);
      for (let k = 0; k < 32; k += 1) {
        const a0 = (k / 32) * PI2, a1 = ((k + 1) / 32) * PI2;
        P(b, Math.cos(a0) * 1.02 * cl, Math.sin(a0) * 1.02, Math.cos(a0) * 1.02 * sl, TA);
        P(b, Math.cos(a1) * 1.02 * cl, Math.sin(a1) * 1.02, Math.cos(a1) * 1.02 * sl, TB);
        const z = (TA[2] + TB[2]) * 0.5;
        L(s, TA, TB, C_RUL, 0.7, Math.max(0.1, Math.min(1, 0.48 + z * 0.45)) * 0.55, z);
      }
    }
    const px = vx + inp.pointerXNorm * vw, py = vy + inp.pointerYNorm * vh;
    let bD = 9999, bI = -1, bX = 0, bY = 0, bS = 0;
    const pr: [number, number][] = [];
    for (let i = 0; i < this.pn.length; i += 1) {
      const n = this.pn[i], dr = t * (i < 16 ? 0.14 : -0.05), cd = Math.cos(dr), sd = Math.sin(dr);
      P(b, n[0] * cd + n[2] * sd, n[1], -n[0] * sd + n[2] * cd, TA);
      pr.push([TA[0], TA[1]]);
      const df = Math.max(0.2, Math.min(1, 0.55 + TA[2] * 0.52)), fl = (inp.cl0To12.frAnomalyFlag > 0 || fp > 0.1) && i % 17 === 0;
      const col = fl ? C_RED : i < 16 ? C_ORG : i % 5 === 0 ? C_AQA : i % 3 === 0 ? C_BLU : C_GRN;
      s.pt.push([TA[0], TA[1], TA[2], (i < 16 ? 4.2 : 2.3) * TA[3] * (0.65 + 0.55 * df), col, df, i < 16 || fl ? 1 : 0]);
      if (hov && inp.pointerActive && TA[2] > -0.5) {
        const d = Math.hypot(TA[0] - px, TA[1] - py);
        if (d < bD) { bD = d; bI = i; bX = TA[0]; bY = TA[1]; bS = n[3]; }
      }
    }
    for (let i = 0; i < 28; i += 1) {
      const na = this.pn[(i * 3) % 128], nb = this.pn[(i * 7 + 19) % 128], o = i % 3 === 0;
      const mx = (na[0] + nb[0]) * 0.24, my = (na[1] + nb[1]) * 0.24, mz = (na[2] + nb[2]) * 0.24;
      const ac = o ? C_ORG : i % 2 === 0 ? C_BLU : C_AQA;
      let lx = pr[(i * 3) % 128][0], ly = pr[(i * 3) % 128][1];
      for (let k = 1; k <= 10; k += 1) {
        const u = k / 10, q = 1 - u;
        P(b, q * q * na[0] + 2 * q * u * mx + u * u * nb[0], q * q * na[1] + 2 * q * u * my + u * u * nb[1], q * q * na[2] + 2 * q * u * mz + u * u * nb[2], TA);
        s.ln.push([lx, ly, TA[0], TA[1], TA[2], ac, o ? 1.35 : 0.7, o ? 0.65 : 0.24]);
        lx = TA[0]; ly = TA[1];
      }
      if (o) {
        const u0 = ((t * 0.34 + i * 0.13) % 1 + 1) % 1;
        for (let tr = 0; tr < 6; tr += 1) {
          const u = Math.max(0, u0 - tr * 0.028), q = 1 - u;
          P(b, q * q * na[0] + 2 * q * u * mx + u * u * nb[0], q * q * na[1] + 2 * q * u * my + u * u * nb[1], q * q * na[2] + 2 * q * u * mz + u * u * nb[2], TA);
          s.pt.push([TA[0], TA[1], TA[2] + 0.02, (3.2 - tr * 0.38) * TA[3], tr === 0 ? C_YLW : C_ORG, (1 - tr / 6) * 0.95, tr < 2 ? 1 : 0]);
        }
      }
    }
    if (bI >= 0 && bD < 54) {
      s.hX = bX; s.hY = bY;
      s.hT = "n#" + String(bI) + " | |z|=" + bS.toFixed(3) + " | hop=" + String((bI % 3) + 1) + " | lat=" + String(118 + (bI % 19) * 11) + " us";
    }
  }

  private sGlobe(s: Sc, b: ProjBasis, cx: number, cy: number, sc: number, t: number): void {
    s.ban = "3D ORBITAL PLANETARY MESH | 16 PoP STATIONS | GF(256) K=64/N=128";
    s.gX = cx; s.gY = cy; s.gR = sc * (b.fov / Math.max(0.8, b.dist));
    for (let la = -60; la <= 60; la += 30) for (let lo = -180; lo < 180; lo += 12) {
      const a = ll(la, lo), c = ll(la, lo + 12);
      P(b, a[0], a[1], a[2], TA); P(b, c[0], c[1], c[2], TB);
      const z = (TA[2] + TB[2]) * 0.5;
      L(s, TA, TB, la === 0 ? C_AQA : C_RUL, la === 0 ? 1.25 : 0.75, z >= 0 ? (la === 0 ? 0.78 : 0.52) : 0.12, z);
    }
    for (let lo = -180; lo < 180; lo += 30) for (let la = -90; la < 90; la += 10) {
      const a = ll(la, lo), c = ll(la + 10, lo);
      P(b, a[0], a[1], a[2], TA); P(b, c[0], c[1], c[2], TB);
      const z = (TA[2] + TB[2]) * 0.5;
      L(s, TA, TB, lo === 0 ? C_BLU : C_RUL, lo === 0 ? 1.1 : 0.7, z >= 0 ? 0.48 : 0.1, z);
    }
    for (let rg = 0; rg < 2; rg += 1) {
      const rr = 1.22 + rg * 0.12, ti = rg === 0 ? 0.42 : -0.58;
      for (let k = 0; k < 40; k += 1) {
        const a0 = (k / 40) * PI2, a1 = ((k + 1) / 40) * PI2;
        P(b, Math.cos(a0) * rr, Math.sin(a0) * rr * Math.sin(ti), Math.sin(a0) * rr * Math.cos(ti), TA);
        P(b, Math.cos(a1) * rr, Math.sin(a1) * rr * Math.sin(ti), Math.sin(a1) * rr * Math.cos(ti), TB);
        L(s, TA, TB, rg === 0 ? C_HI : C_PRP, 0.9, (TA[2] + TB[2]) >= 0 ? 0.52 : 0.18);
      }
      const sa = t * (rg === 0 ? 0.65 : -0.48) + rg * 2.1;
      P(b, Math.cos(sa) * rr, Math.sin(sa) * rr * Math.sin(ti), Math.sin(sa) * rr * Math.cos(ti), TA);
      s.pt.push([TA[0], TA[1], TA[2], 3.4 * TA[3], rg === 0 ? C_ORG : C_YLW, 0.95, 1]);
    }
    const px = POPS.map((p) => ll(p[0], p[1], 1.01));
    for (let i = 0; i < POPS.length; i += 1) {
      P(b, px[i][0], px[i][1], px[i][2], TA);
      if (TA[2] >= -0.05) {
        s.pt.push([TA[0], TA[1], TA[2] + 0.02, 3.8 * TA[3], i % 4 === 0 ? C_ORG : C_AQA, Math.min(1, 0.45 + TA[2] * 0.65), 1]);
        s.lb.push([TA[0] + 6, TA[1] - 4, TA[2] + 0.03, POPS[i][2], C_INK, "left"]);
      }
    }
    for (let i = 0; i < 18; i += 1) {
      const a = px[i % 16], c = px[(i * 5 + 3) % 16], f = i % 3 === 0, cc = f ? C_PRP : C_BLU;
      let lx = 0, ly = 0;
      const gp = (u: number): void => {
        const mx = a[0] * (1 - u) + c[0] * u, my = a[1] * (1 - u) + c[1] * u, mz = a[2] * (1 - u) + c[2] * u;
        const ml = Math.max(0.01, Math.hypot(mx, my, mz)), lf = 1.01 + Math.sin(u * Math.PI) * 0.32;
        P(b, (mx / ml) * lf, (my / ml) * lf, (mz / ml) * lf, TA);
      };
      for (let k = 0; k <= 14; k += 1) {
        gp(k / 14);
        if (k > 0) s.ln.push([lx, ly, TA[0], TA[1], TA[2], cc, f ? 1.35 : 0.9, TA[2] >= -0.25 ? (f ? 0.72 : 0.42) : 0.08]);
        lx = TA[0]; ly = TA[1];
      }
      const u0 = ((t * 0.28 + i * 0.17) % 1 + 1) % 1;
      for (let tr = 0; tr < 4; tr += 1) {
        gp(Math.max(0, u0 - tr * 0.03));
        if (TA[2] >= -0.18) s.pt.push([TA[0], TA[1], TA[2] + 0.03, (3 - tr * 0.5) * TA[3], tr === 0 ? (f ? C_ORG : C_GRN) : cc, 1 - tr * 0.22, tr === 0 ? 1 : 0]);
      }
    }
  }

  private sLattice(s: Sc, b: ProjBasis, inp: RendererRenderInput, t: number, fp: number): void {
    s.ban = "3D LATTICEFOLD+ 16-ARY PYRAMID | FP61EXT2 TORUS | q=3329";
    s.aj = Math.min(1664, 920 + Math.round(Math.sin(t * 1.1) * 260) + (inp.cl0To12.frAnomalyFlag > 0 || fp > 0.1 ? 520 : 0));
    const tr = [[16, -0.62, 0.88, C_GRN], [8, -0.16, 0.58, C_AQA], [4, 0.3, 0.3, C_BLU], [1, 0.78, 0, C_ORG]];
    const tp: [number, number, number][][] = tr.map(([n, y, r]) => Array.from({ length: n }, (_, i) => {
      const a = (i / Math.max(1, n)) * PI2 + 0.2;
      return [Math.cos(a) * r, y, Math.sin(a) * r];
    }));
    const act = Math.floor(t * 3) % 16;
    for (let l = 0; l < 3; l += 1) {
      const src = tp[l], dst = tp[l + 1], ratio = src.length / dst.length;
      for (let i = 0; i < src.length; i += 1) {
        const nx = src[(i + 1) % src.length], p0 = dst[Math.floor(i / ratio)], p1 = dst[Math.floor(((i + 1) % src.length) / ratio)];
        P(b, src[i][0], src[i][1], src[i][2], TA); P(b, nx[0], nx[1], nx[2], TB);
        P(b, p1[0], p1[1], p1[2], TC); P(b, p0[0], p0[1], p0[2], TD);
        const h = l === 0 && i === act;
        Q(s, TA, TB, TC, TD, h ? C_ORG : tr[l][3], h ? 0.34 : 0.08, h ? C_ORG : C_HI, h ? 0.9 : 0.35);
        if (h || i % 2 === 0) {
          const u = ((t * 0.9 + i * 0.19 + l * 0.31) % 1 + 1) % 1;
          P(b, src[i][0] * (1 - u) + p0[0] * u, src[i][1] * (1 - u) + p0[1] * u, src[i][2] * (1 - u) + p0[2] * u, TA);
          s.pt.push([TA[0], TA[1], TA[2] + 0.04, (h ? 3.5 : 2.1) * TA[3], h ? C_YLW : C_AQA, 0.92, h ? 1 : 0]);
        }
      }
    }
    for (let l = 0; l < 4; l += 1) for (const q of tp[l]) {
      P(b, q[0], q[1], q[2], TA);
      s.pt.push([TA[0], TA[1], TA[2] + 0.02, (l === 3 ? 7.2 : l === 2 ? 4.4 : 3) * TA[3], l === 3 ? C_ORG : tr[l][3], 0.95, l === 3 ? 1 : 0]);
    }
    const tx = (u: number, v: number): [number, number, number] => {
      const cu = Math.cos(u + t * 0.45), su = Math.sin(u + t * 0.45), cv = Math.cos(v + t * 0.7), sv = Math.sin(v + t * 0.7);
      const y0 = 0.24 * sv, z0 = (0.96 + 0.24 * cv) * su;
      return [(0.96 + 0.24 * cv) * cu, y0 * 0.92 - z0 * 0.28 - 0.12, y0 * 0.28 + z0 * 0.92];
    };
    for (let iu = 0; iu < 20; iu += 1) {
      const u0 = (iu / 20) * PI2, u1 = ((iu + 1) / 20) * PI2;
      for (let iv = 0; iv < 12; iv += 2) {
        const v0 = (iv / 12) * PI2, a = tx(u0, v0), c = tx(u1, v0);
        P(b, a[0], a[1], a[2], TA); P(b, c[0], c[1], c[2], TB);
        L(s, TA, TB, iv % 4 === 0 ? C_PRP : C_YLW, iv % 4 === 0 ? 1.1 : 0.65, Math.max(0.16, 0.52 + TA[2] * 0.36));
      }
      if (iu % 2 === 0) for (let iv = 0; iv < 12; iv += 1) {
        const a = tx(u0, (iv / 12) * PI2), c = tx(u0, ((iv + 1) / 12) * PI2);
        P(b, a[0], a[1], a[2], TA); P(b, c[0], c[1], c[2], TB);
        L(s, TA, TB, C_PRP, 0.65, 0.28);
      }
    }
    const c18 = inp.cl17To24.cl18;
    P(b, 0, 0.96, 0, TA);
    s.lb.push([TA[0], TA[1], TA[2], "APEX NTT " + String(c18.lastNttUs || 184) + " us | SC " + String(c18.lastSumcheckUs || 92) + " us", C_INK, "center"]);
  }

  private box(s: Sc, b: ProjBasis, cx: number, cz: number, hw: number, h: number, y0: number, col: number, fl: boolean): void {
    const y1 = y0 + h;
    const vs = [[cx - hw, y0, cz - hw], [cx + hw, y0, cz - hw], [cx + hw, y0, cz + hw], [cx - hw, y0, cz + hw], [cx - hw, y1, cz - hw], [cx + hw, y1, cz - hw], [cx + hw, y1, cz + hw], [cx - hw, y1, cz + hw]];
    const pr = vs.map((v) => { P(b, v[0], v[1], v[2], TA); return [TA[0], TA[1], TA[2]]; });
    for (const [i0, i1, i2, i3, sh] of [[4, 5, 6, 7, 0.85], [0, 1, 5, 4, 0.42], [1, 2, 6, 5, 0.56], [2, 3, 7, 6, 0.48], [3, 0, 4, 7, 0.34]]) {
      Q(s, pr[i0], pr[i1], pr[i2], pr[i3], fl ? C_RED : col, sh * 0.8, C_WEL, 0.72);
    }
  }

  private sSab(s: Sc, b: ProjBasis, inp: RendererRenderInput, t: number, fp: number): void {
    s.ban = "3D ISOMETRIC SAB 5.1 MiB | CL0..CL31 SKYLINE | SPSC RING + P0/P1/P2";
    const f = inp.cl0To12, p = inp.cl13To16, x = inp.cl17To24, yF = -0.52;
    const oks = [p.cl13.valid, p.cl14.valid, p.cl15.valid, p.cl16.valid, x.cl17.valid, x.cl18.valid, x.cl19.valid, x.cl20.valid, x.cl21.valid, x.cl22.valid, x.cl23.valid, x.cl24.valid];
    P(b, -1.15, yF, -0.68, TA); P(b, 1.15, yF, -0.68, TB);
    P(b, 1.15, yF, 0.74, TC); P(b, -1.15, yF, 0.74, TD);
    Q(s, TA, TB, TC, TD, C_CRD, 0.7, C_HI, 0.7, -1.6);
    for (let i = 0; i < 32; i += 1) {
      const ok = i < 5 ? f.validBase : i < 9 ? f.validCl5 : i < 13 ? f.validCl9 : (oks[i - 13] ?? false);
      const fl = i === 3 && (f.frAnomalyFlag > 0 || fp > 0.1);
      const h = fl ? 0.72 : ok ? 0.22 + 0.34 * Math.abs(Math.sin(t * 2.1 + i * 0.61)) + (i >= 17 && i <= 24 ? 0.18 : 0) : 0.05;
      const col = fl ? C_RED : !ok ? C_HI : h > 0.56 ? C_ORG : h > 0.44 ? C_YLW : h > 0.32 ? C_GRN : C_BLU;
      this.box(s, b, -0.82 + (i % 8) * 0.23, -0.46 + (i >> 3) * 0.22, 0.085, h, yF, col, fl);
    }
    const rx = -0.64, rz = 0.49, rr = 0.26;
    for (let k = 0; k < 20; k += 1) {
      const a0 = (k / 20) * PI2, a1 = ((k + 1) / 20) * PI2;
      P(b, rx + Math.cos(a0) * rr, yF + 0.05, rz + Math.sin(a0) * rr * 0.7, TA);
      P(b, rx + Math.cos(a1) * rr, yF + 0.05, rz + Math.sin(a1) * rr * 0.7, TB);
      L(s, TA, TB, C_BLU, 1.5, 0.7);
    }
    for (let k = 0; k < 12; k += 1) {
      const a = t * 1.15 + (k / 12) * PI2;
      this.box(s, b, rx + Math.cos(a) * rr, rz + Math.sin(a) * rr * 0.7, 0.025, 0.06, yF + 0.04, k % 3 === 0 ? C_ORG : C_AQA, false);
    }
    P(b, rx, yF + 0.24, rz, TA);
    s.lb.push([TA[0], TA[1], 0.8, "SPSC " + String((f.spscWriteHead - f.spscReadTail) >>> 0) + "/4096", C_INK, "center"]);
    const pC = [C_GRN, C_BLU, C_ORG], pI = [f.activePlane, f.readyPlane, f.writePlane], pN = ["READ", "READY", "WRITE"];
    for (let q = 0; q < 3; q += 1) {
      const ox = q * 0.42, oz = 0.49, pw = 0.34;
      const wf = (u: number, v: number): number => yF + 0.1 + 0.055 * Math.sin(u * 3 + t * 2.5 + q * 1.7) * Math.cos(v * 3 - t * 2);
      for (let gx = 0; gx < 4; gx += 1) for (let gz = 0; gz < 4; gz += 1) {
        const x0 = ox + (gx / 4 - 0.5) * pw, x1 = ox + ((gx + 1) / 4 - 0.5) * pw;
        const z0 = oz + (gz / 4 - 0.5) * pw * 0.85, z1 = oz + ((gz + 1) / 4 - 0.5) * pw * 0.85;
        P(b, x0, wf(gx / 4, gz / 4), z0, TA); P(b, x1, wf((gx + 1) / 4, gz / 4), z0, TB);
        P(b, x1, wf((gx + 1) / 4, (gz + 1) / 4), z1, TC); P(b, x0, wf(gx / 4, (gz + 1) / 4), z1, TD);
        Q(s, TA, TB, TC, TD, pC[q], 0.28, pC[q], 0.78, 0.1);
      }
      P(b, ox, yF + 0.26, oz, TA);
      s.lb.push([TA[0], TA[1], 0.9, pN[q] + " P" + String(pI[q]), pC[q], "center"]);
    }
  }

  private sChaos(s: Sc, b: ProjBasis, inp: RendererRenderInput, t: number, fp: number): void {
    s.ban = "3D CHAOS WATERFALL | Q8.24 CLIP CEILING | [F] FAULT INJECT";
    const y0 = -0.58, yC = y0 + 0.86;
    for (let g = 0; g <= 4; g += 1) {
      const z = -0.7 + g * 0.35;
      P(b, -1.15, y0, z, TA); P(b, 1.15, y0, z, TB);
      L(s, TA, TB, C_RUL, 0.75, 0.55, z);
    }
    P(b, -1.15, yC, -0.7, TA); P(b, 1.15, yC, -0.7, TB);
    P(b, 1.15, yC, 0.7, TC); P(b, -1.15, yC, 0.7, TD);
    Q(s, TA, TB, TC, TD, C_YLW, fp > 0.1 ? 0.16 : 0.07, C_YLW, 0.78, 0.05);
    P(b, 1.12, yC + 0.06, 0.55, TA);
    s.lb.push([TA[0], TA[1], 0.9, "Q8.24 CLIP CEILING (300 us)", C_YLW, "right"]);
    const rc = [C_GRN, C_AQA, C_BLU, C_PRP, C_YLW, C_HI];
    for (let r = 5; r >= 0; r -= 1) {
      const z = 0.65 - r * 0.26, vs = this.wf[r], n = vs.length, col = r === 0 && (fp > 0.12 || inp.cl0To12.frAnomalyFlag > 0) ? C_RED : rc[r];
      for (let k = 0; k < n - 1; k += 1) {
        const x0 = -1.1 + (k / (n - 1)) * 2.2, x1 = -1.1 + ((k + 1) / (n - 1)) * 2.2;
        const h0 = y0 + vs[k] * 1.05, h1 = y0 + vs[k + 1] * 1.05, hs = r === 0 && Math.max(h0, h1) >= yC - 0.02;
        P(b, x0, y0, z, TA); P(b, x1, y0, z, TB);
        P(b, x1, h1, z, TC); P(b, x0, h0, z, TD);
        Q(s, TA, TB, TC, TD, hs ? C_RED : col, Math.max(0.08, 0.28 - r * 0.03), C_WEL, 0, z - 0.01);
        L(s, TD, TC, hs ? C_RED : col, r === 0 ? 2.1 : 1.1, Math.max(0.25, 0.96 - r * 0.12), z + 0.01);
      }
    }
    if (fp > 0.08 || inp.cl0To12.frAnomalyFlag > 0) {
      P(b, -1.1 + 0.62 * 2.2, yC + 0.14 + Math.sin(t * 14) * 0.02, 0.65, TA);
      s.pt.push([TA[0], TA[1], 1.2, 5.5, C_RED, 1, 1]);
      s.lb.push([TA[0], TA[1] - 10, 1.3, "L2 CLIP + ZK-RLN SLASH", C_RED, "center"]);
    }
  }

  private draw3D(ctx: CanvasRenderingContext2D, s: Sc, vx: number, vy: number, vw: number, vh: number, pal: readonly string[]): void {
    if (s.gR > 0) {
      const gr = ctx.createRadialGradient(s.gX - s.gR * 0.28, s.gY - s.gR * 0.28, s.gR * 0.08, s.gX, s.gY, s.gR);
      gr.addColorStop(0, pal[C_HI]); gr.addColorStop(1, pal[C_CRD]);
      ctx.globalAlpha = 0.72; ctx.fillStyle = gr; ctx.beginPath(); ctx.arc(s.gX, s.gY, s.gR, 0, PI2); ctx.fill();
      ctx.globalAlpha = 0.85; ctx.strokeStyle = pal[C_AQA]; ctx.lineWidth = 1.2; ctx.stroke(); ctx.globalAlpha = 1;
    }
    s.qd.sort((a, b) => a[8] - b[8]);
    for (const q of s.qd) {
      ctx.beginPath(); ctx.moveTo(q[0], q[1]); ctx.lineTo(q[2], q[3]); ctx.lineTo(q[4], q[5]); ctx.lineTo(q[6], q[7]); ctx.closePath();
      if (q[10] > 0) { ctx.globalAlpha = q[10]; ctx.fillStyle = pal[q[9]]; ctx.fill(); }
      if (q[12] > 0) { ctx.globalAlpha = q[12]; ctx.strokeStyle = pal[q[11]]; ctx.lineWidth = 0.8; ctx.stroke(); }
    }
    s.ln.sort((a, b) => a[4] - b[4]);
    let bk = -1;
    for (const l of s.ln) {
      if (l[7] < 0.09) continue;
      const ab = Math.round(l[7] * 8), wb = Math.round(l[6] * 2), k = (l[5] << 8) | (wb << 4) | ab;
      if (k !== bk) {
        if (bk !== -1) ctx.stroke();
        bk = k; ctx.globalAlpha = ab / 8; ctx.strokeStyle = pal[l[5]]; ctx.lineWidth = wb / 2; ctx.beginPath();
      }
      ctx.moveTo(l[0], l[1]); ctx.lineTo(l[2], l[3]);
    }
    if (bk !== -1) ctx.stroke();
    s.pt.sort((a, b) => a[2] - b[2]);
    for (const p of s.pt) {
      if (p[6] > 0) {
        ctx.globalAlpha = p[5] * 0.25; ctx.fillStyle = pal[p[4]];
        ctx.beginPath(); ctx.arc(p[0], p[1], Math.max(2, p[3] * 2.5), 0, PI2); ctx.fill();
      }
      ctx.globalAlpha = p[5]; ctx.fillStyle = pal[p[4]];
      ctx.beginPath(); ctx.arc(p[0], p[1], Math.max(1.2, p[3]), 0, PI2); ctx.fill();
    }
    ctx.globalAlpha = 1; ctx.font = "600 10px ui-monospace, monospace"; ctx.textBaseline = "middle";
    for (const l of s.lb) { ctx.fillStyle = pal[l[4]]; ctx.textAlign = l[5]; ctx.fillText(l[3], l[0], l[1]); }
    if (s.aj >= 0) {
      const gx = vx + 48, gy = vy + vh - 52, gr = 30, fr = Math.min(1, s.aj / 1664);
      ctx.fillStyle = pal[C_CRD]; ctx.globalAlpha = 0.88; ctx.beginPath(); ctx.arc(gx, gy, gr + 5, 0, PI2); ctx.fill();
      ctx.globalAlpha = 1; ctx.lineWidth = 4.5; ctx.strokeStyle = pal[C_RUL]; ctx.beginPath(); ctx.arc(gx, gy, gr, Math.PI * 0.75, Math.PI * 2.25); ctx.stroke();
      ctx.strokeStyle = pal[fr > 0.85 ? C_RED : fr > 0.65 ? C_YLW : C_GRN]; ctx.beginPath(); ctx.arc(gx, gy, gr, Math.PI * 0.75, Math.PI * (0.75 + 1.5 * fr)); ctx.stroke();
      ctx.fillStyle = pal[C_INK]; ctx.textAlign = "center"; ctx.fillText(String(s.aj), gx, gy - 2);
      ctx.fillStyle = pal[C_MUT]; ctx.fillText("/1664", gx, gy + 11);
    }
    if (s.hX >= 0) {
      ctx.strokeStyle = pal[C_ORG]; ctx.lineWidth = 1.2;
      ctx.beginPath(); ctx.arc(s.hX, s.hY, 10, 0, PI2); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(s.hX - 15, s.hY); ctx.lineTo(s.hX - 6, s.hY); ctx.moveTo(s.hX + 6, s.hY); ctx.lineTo(s.hX + 15, s.hY); ctx.stroke();
      const tw = ctx.measureText(s.hT).width + 12, bx = Math.min(vx + vw - tw - 8, Math.max(vx + 8, s.hX + 14)), by = Math.max(vy + 26, s.hY - 14);
      ctx.fillStyle = pal[C_CRD]; ctx.strokeStyle = pal[C_ORG]; ctx.fillRect(bx, by - 9, tw, 18); ctx.strokeRect(bx, by - 9, tw, 18);
      ctx.fillStyle = pal[C_INK]; ctx.textAlign = "left"; ctx.fillText(s.hT, bx + 6, by);
    }
    ctx.fillStyle = pal[C_MUT]; ctx.textAlign = "left"; ctx.fillText(s.ban, vx + 12, vy + 16);
  }

  private drawAscii(ctx: CanvasRenderingContext2D, s: Sc, vx: number, vy: number, vw: number, vh: number, pal: readonly string[], cam: OrbitCameraState): void {
    const cw = vw < 460 ? 6.4 : 7, ch = vw < 460 ? 11.2 : 12.2;
    const cols = Math.max(16, Math.floor((vw - 12) / cw)), rows = Math.max(10, Math.floor((vh - 28) / ch)), tot = cols * rows;
    if (this.bM.length < tot) { this.bM = new Uint8Array(tot); this.cC = new Uint8Array(tot); this.cZ = new Float32Array(tot); this.cH = new Uint8Array(tot); }
    this.bM.fill(0, 0, tot); this.cC.fill(C_RUL, 0, tot); this.cZ.fill(-99, 0, tot); this.cH.fill(0, 0, tot);
    const ox = vx + 6, oy = vy + 22;
    const sb = (px: number, py: number, z: number, col: number): void => {
      const sx = Math.floor(((px - ox) / cw) * 2), sy = Math.floor(((py - oy) / ch) * 4);
      if (sx < 0 || sy < 0 || sx >= cols * 2 || sy >= rows * 4) return;
      const i = (sy >> 2) * cols + (sx >> 1);
      this.bM[i] |= BRL[((sy & 3) << 1) | (sx & 1)];
      if (z >= this.cZ[i]) { this.cZ[i] = z; this.cC[i] = col; this.cH[i] = 0; }
    };
    for (const q of s.qd) {
      if (q[10] < 0.08) continue;
      const x0 = Math.max(0, Math.floor((Math.min(q[0], q[2], q[4], q[6]) - ox) / cw)), x1 = Math.min(cols - 1, Math.floor((Math.max(q[0], q[2], q[4], q[6]) - ox) / cw));
      const y0 = Math.max(0, Math.floor((Math.min(q[1], q[3], q[5], q[7]) - oy) / ch)), y1 = Math.min(rows - 1, Math.floor((Math.max(q[1], q[3], q[5], q[7]) - oy) / ch));
      const cd = RAMP.charCodeAt(Math.min(9, Math.max(1, Math.floor(q[10] * 11))));
      for (let gy = y0; gy <= y1; gy += 1) for (let gx = x0; gx <= x1; gx += 1) {
        const i = gy * cols + gx;
        if (q[8] > this.cZ[i] && this.bM[i] === 0) { this.cZ[i] = q[8]; this.cC[i] = q[9]; this.cH[i] = cd; }
      }
    }
    for (const l of s.ln) {
      if (l[7] < 0.2) continue;
      const st = Math.max(1, Math.min(48, Math.ceil(Math.hypot(l[2] - l[0], l[3] - l[1]) / 3)));
      for (let k = 0; k <= st; k += 1) sb(l[0] + (l[2] - l[0]) * (k / st), l[1] + (l[3] - l[1]) * (k / st), l[4], l[5]);
    }
    for (const p of s.pt) {
      sb(p[0], p[1], p[2] + 0.08, p[4]);
      if (p[3] > 2.5) { sb(p[0] + 2, p[1], p[2] + 0.08, p[4]); sb(p[0], p[1] + 2, p[2] + 0.08, p[4]); sb(p[0] + 2, p[1] + 2, p[2] + 0.08, p[4]); }
    }
    ctx.fillStyle = pal[C_WEL]; ctx.fillRect(vx, vy, vw, vh);
    ctx.strokeStyle = pal[C_HI]; ctx.lineWidth = 1; ctx.strokeRect(vx + 2, vy + 2, vw - 4, vh - 4);
    ctx.font = "11px ui-monospace, Menlo, Consolas, monospace"; ctx.textAlign = "left"; ctx.textBaseline = "top";
    for (let gy = 0; gy < rows; gy += 1) {
      let rc = -1, rs = 0, buf = "";
      const y = oy + gy * ch;
      const fl = (): void => { if (buf && rc >= 0) { ctx.fillStyle = pal[rc]; ctx.fillText(buf, ox + rs * cw, y); } buf = ""; };
      for (let gx = 0; gx < cols; gx += 1) {
        const i = gy * cols + gx, cc = this.bM[i] !== 0 ? 0x2800 + this.bM[i] : this.cH[i];
        if (cc === 0) { if (buf) buf += " "; continue; }
        if (this.cC[i] !== rc) { fl(); rc = this.cC[i]; rs = gx; }
        buf += String.fromCharCode(cc);
      }
      fl();
    }
    ctx.font = "600 10px ui-monospace, monospace"; ctx.textBaseline = "middle"; ctx.fillStyle = pal[C_ORG]; ctx.textAlign = "right";
    ctx.fillText("ASCII | yaw=" + cam.yawRad.toFixed(2) + " p=" + cam.pitchRad.toFixed(2) + " z=" + cam.distance.toFixed(2), vx + vw - 10, vy + 12);
    for (const l of s.lb) if (l[1] > vy + 24 && l[1] < vy + vh - 20 && l[0] > vx + 8 && l[0] < vx + vw - 8) {
      ctx.fillStyle = pal[l[4]]; ctx.textAlign = l[5]; ctx.fillText(l[3], l[0], l[1]);
    }
  }

  public destroy(): void {
    this.dead = true; this.dropGpu("destroyed"); this.c2 = null;
  }
}