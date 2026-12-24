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
export type FaultKind = "" | "lora" | "sybil" | "mtu" | "thermal";
export interface RendererRenderInput {
  readonly lensId: LensId; readonly theme: CockpitTheme; readonly camera: OrbitCameraState;
  readonly pointerXNorm: number; readonly pointerYNorm: number; readonly pointerActive: boolean;
  readonly paused: boolean; readonly cl0To12: TelemetryFrame; readonly cl13To16: Cl13ToCl16Snapshot;
  readonly cl17To24: Cl17ToCl24Snapshot; readonly scrubberSlot: number;
  readonly recentEvents: readonly FlightRecorderEvent[]; readonly safetyCaps: DeviceSafetyCaps;
  readonly timeSec: number; readonly renderMode?: RenderViewportMode; readonly faultPulse?: number;
  readonly splitRatio?: number; readonly fps?: number; readonly faultKind?: FaultKind;
}
export interface CockpitRenderFrameResult {
  readonly rendered: boolean; readonly backend: RendererBackendStatus;
  readonly governor: GovernorSnapshot; readonly canvasReplaced?: HTMLCanvasElement;
}
interface NavGpu { readonly gpu?: GpuNavigatorEntryLike; }
type Ln = [number, number, number, number, number, number, number, number];
type Qd = [number, number, number, number, number, number, number, number, number, number, number, number, number];
type Pt = [number, number, number, number, number, number, number];
type Lb = [number, number, number, string, number, CanvasTextAlign, number];
type Rect = [number, number, number, number];
type V3 = [number, number, number];
interface Sc {
  ln: Ln[]; qd: Qd[]; pt: Pt[]; lb: Lb[];
  gR: number; gX: number; gY: number; gM: number; aj: number;
  hX: number; hY: number; hT: string; hS: string;
  rel: [number, number, string, string, number][];
}

const M = Math, PI = M.PI, PI2 = PI * 2, P = projectPoint;
const clp = (v: number, a = 0, b = 1): number => M.max(a, M.min(b, v));
const rad = (d: number): number => (d * PI) / 180;
const C_INK = 0, C_MUT = 1, C_RUL = 2, C_HI = 3, C_ORG = 4, C_GRN = 5, C_AQA = 6, C_BLU = 7, C_YLW = 8, C_RED = 9, C_PRP = 10, C_CRD = 11, C_WEL = 12, C_LND = 13, C_CST = 14;
const PALS: Record<CockpitTheme, readonly string[]> = {
  dark: "#ebdbb2|#a89984|#3c3836|#504945|#fe8019|#b8bb26|#8ec07c|#83a598|#fabd2f|#fb4934|#d3869b|#242728|#141617|#262c24|#66725a".split("|"),
  everforest: "#d3c6aa|#859289|#3c4841|#4f5b58|#e69875|#a7c080|#83c092|#7fbbb3|#dbbc7f|#e67e80|#d699b6|#2e383c|#1e2326|#2a352e|#7b8f74".split("|"),
  light: "#3c3836|#665c54|#d5c4a1|#bdae93|#af3a03|#79740e|#427b58|#076678|#b57614|#9d0006|#8f3f71|#f2e5bc|#ebdbb2|#dfd3a8|#79740e".split("|"),
};
const hx = (h: string, a: number): string => "rgba(" + parseInt(h.slice(1, 3), 16) + "," + parseInt(h.slice(3, 5), 16) + "," + parseInt(h.slice(5, 7), 16) + "," + a + ")";
const RAMP = " ·░▒▓█", BRL = [1, 8, 2, 16, 4, 32, 64, 128];
const POPS: readonly [number, number, string][] = [
  [38, -122, "SFO"], [41, -74, "NYC"], [52, 0, "LON"], [50, 9, "FRA"], [36, 140, "TYO"], [1, 104, "SIN"], [-34, 151, "SYD"], [-24, -47, "GRU"],
  [-26, 28, "JNB"], [19, 73, "BOM"], [38, 127, "ICN"], [52, 5, "AMS"], [47, 9, "ZRH"], [44, -79, "YYZ"], [39, -78, "IAD"], [30, 31, "CAI"],
];
const ALPH = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const CONT_ENC = "q3r7rEpIlLiIgHcHeFcEaFXHZFbCfBk9n7o5 oNrLuJvOtRrQ YIXKWLUMSOOOJLDJCJGIOISHWH gTiTkTlUmVnVpVrYraoZmYkZiZhYhXjWiVgT gTgWfXeZbaYbYdVcQbLaJYJXOWSWVWWTYRbReS rasgsmrsqxovlrhphoeobnbmXmVlXkZkbjZhXhbfceYbdagaiZjana QqQsNtLuItHsJqInNnPp WkUlSmTl SmRnSnTm WoUoTnUmVn eqgrhsisirgq";
const LCODE = "L1 POINCARE|L2 EARTH-3D|L3 LATTICE|L4 SAB-5.1M|L5 CHAOS-8CH".split("|");
const CH_LBL = "GPU us|LoRA L2|RLN Slash|TfT Cred|FEC Rec|KV Fill|NTT us|Jitter".split("|");
const CH_COL = [C_GRN, C_ORG, C_RED, C_AQA, C_BLU, C_PRP, C_YLW, C_HI];
const TA = [0, 0, 0, 1], TB = [0, 0, 0, 1], TC = [0, 0, 0, 1], TD = [0, 0, 0, 1];
const pv = (b: ProjBasis, p: V3, o: number[]): void => { P(b, p[0], p[1], p[2], o); };
const ll = (la: number, lo: number, r = 1): V3 => { const a = rad(la), o = rad(lo), c = M.cos(a) * r; return [c * M.sin(o), M.sin(a) * r, c * M.cos(o)]; };
const CONTS: V3[][] = CONT_ENC.split(" ").map((s) => {
  const pts: V3[] = [], n = s.length >> 1;
  for (let i = 0; i < n; i += 1) {
    const j = (i + 1) % n;
    const a = ll((ALPH.indexOf(s[i * 2]) - 30) * 3, (ALPH.indexOf(s[i * 2 + 1]) - 30) * 6, 1.004);
    const b = ll((ALPH.indexOf(s[j * 2]) - 30) * 3, (ALPH.indexOf(s[j * 2 + 1]) - 30) * 6, 1.004);
    pts.push(a);
    const mx = a[0] + b[0], my = a[1] + b[1], mz = a[2] + b[2], ml = M.hypot(mx, my, mz) || 1;
    if (M.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]) > 0.16) pts.push([(mx / ml) * 1.004, (my / ml) * 1.004, (mz / ml) * 1.004]);
  }
  return pts;
});
const Q = (s: Sc, a: number[], b: number[], c: number[], d: number[], col: number, fa: number, sc: number, sa: number, zb = 0): void => { s.qd.push([a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1], (a[2] + b[2] + c[2] + d[2]) * 0.25 + zb, col, fa, sc, sa]); };
const L = (s: Sc, a: number[], b: number[], col: number, w: number, al: number, z?: number): void => { s.ln.push([a[0], a[1], b[0], b[1], z ?? (a[2] + b[2]) * 0.5, col, w, al]); };
const hit = (a: Rect, b: Rect): boolean => a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1];
const rr = (c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, f: string, k: string, lw = 1): void => { c.fillStyle = f; c.fillRect(x, y, w, h); c.strokeStyle = k; c.lineWidth = lw; c.strokeRect(x, y, w, h); };
const circ = (c: CanvasRenderingContext2D, x: number, y: number, r: number, col: string | CanvasGradient, fill: boolean, a0 = 0, a1 = PI2): void => {
  c.beginPath(); c.arc(x, y, r, a0, a1); if (fill) { c.fillStyle = col; c.fill(); } else { c.strokeStyle = col; c.stroke(); }
};
const tx = (c: CanvasRenderingContext2D, s: string, x: number, y: number, col: string, al?: CanvasTextAlign): void => { if (al) c.textAlign = al; c.fillStyle = col; c.fillText(s, x, y); };
const ring3 = (s: Sc, b: ProjBasis, r: number, y: number, tx0: number, tz: number, n: number, col: number, w: number, al: number, tk = 0, ox = 0, oz = 0, rzs = 1): void => {
  const cx = M.cos(tx0), sx = M.sin(tx0), cz = M.cos(tz), sz = M.sin(tz);
  const tr = (a: number, q: number): V3 => { const x0 = M.cos(a) * q, z0 = M.sin(a) * q * rzs, y1 = -z0 * sx; return [x0 * cz - y1 * sz + ox, x0 * sz + y1 * cx + y, z0 * cx + oz]; };
  for (let i = 0; i < n; i += 1) {
    pv(b, tr((i / n) * PI2, r), TA); pv(b, tr(((i + 1) / n) * PI2, r), TB);
    const z = (TA[2] + TB[2]) * 0.5; L(s, TA, TB, col, w, clp(al * (0.62 + z * 0.4), 0.1, 1), z);
    if (tk > 0 && i % tk === 0) { pv(b, tr((i / n) * PI2, r * 1.06), TC); L(s, TA, TC, col, w * 0.85, al * 0.8, z); }
  }
};
const pTr = (s: Sc, b: ProjBasis, fn: (u: number) => V3, u0: number, n: number, dt: number, sz: number, c0: number, c1: number): void => {
  for (let k = 0; k < n; k += 1) {
    pv(b, fn(M.max(0, u0 - k * dt)), TA);
    if (TA[2] >= -0.25) s.pt.push([TA[0], TA[1], TA[2] + 0.04, (sz - k * (sz * 0.11)) * TA[3], k === 0 ? c0 : c1, 1 - k / (n + 1), k < 2 ? 1 : 0]);
  }
};
const ptInQ = (px: number, py: number, q: Qd): boolean => {
  const c = (ax: number, ay: number, bx: number, by: number): number => (bx - ax) * (py - ay) - (by - ay) * (px - ax);
  const s0 = c(q[0], q[1], q[2], q[3]), s1 = c(q[2], q[3], q[4], q[5]), s2 = c(q[4], q[5], q[6], q[7]), s3 = c(q[6], q[7], q[0], q[1]);
  return (s0 >= 0 && s1 >= 0 && s2 >= 0 && s3 >= 0) || (s0 <= 0 && s1 <= 0 && s2 <= 0 && s3 <= 0);
};

export class WebGpuCockpitRenderer {
  private cv: HTMLCanvasElement | null = null;
  private dev: GpuDeviceLike | null = null;
  private gctx: GpuCanvasContextLike | null = null;
  private c2: CanvasRenderingContext2D | null = null;
  private gov = new TimestampGovernor(null);
  private readonly hl: boolean; private readonly sBase: string; private mode: RendererBackendStatus;
  private uBuf: GpuBufferLike | null = null; private oBuf: GpuBufferLike | null = null;
  private gPipe: unknown = null; private oPipe: unknown = null; private gBg: unknown = null; private oBg: unknown = null;
  private readonly ob = new OverlayBatchBuilder();
  private readonly pM = new Float32Array(16); private readonly vM = new Float32Array(16); private readonly vp = new Float32Array(16); private readonly ivp = new Float32Array(16); private readonly uD = new Float32Array(48);
  private readonly wf: number[][] = []; private readonly spk: number[][] = []; private readonly pn: [number, number, number, number][] = [];
  private bM = new Uint8Array(0); private cC = new Uint8Array(0); private cZ = new Float32Array(0); private cH = new Uint8Array(0);
  private cw = 640; private ch = 420; private dpr = 1; private lr = ""; private dead = false; private tk = 0;

  public constructor(headless = false, shaderBaseUrl = "/shaders") {
    this.hl = headless; this.sBase = shaderBaseUrl; this.mode = headless ? "headless" : "fallback_2d";
    for (let i = 0; i < 288; i += 1) {
      const sh = i < 24 ? 0.24 : i < 72 ? 0.45 : i < 144 ? 0.64 : i < 224 ? 0.8 : 0.93;
      const y = 1 - (2 * (i + 0.5)) / 288, sr = M.sqrt(M.max(0, 1 - y * y)), th = i * 2.3999632;
      this.pn.push([sr * M.cos(th) * sh, y * sh, sr * M.sin(th) * sh, sh]);
    }
    for (let r = 0; r < 8; r += 1) this.wf.push(Array.from({ length: 48 }, (_, k) => 0.26 + 0.14 * M.sin(k * 0.24 + r * 0.85) + (r === 0 ? 0.18 : 0)));
    for (let c = 0; c < 4; c += 1) this.spk.push(Array.from({ length: 36 }, (_, k) => 0.35 + 0.2 * M.sin(k * 0.3 + c * 1.4)));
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
    const w = M.max(260, M.round(rc.width > 0 ? rc.width : this.cv.clientWidth || 640));
    const h = M.max(240, M.round(rc.height > 0 ? rc.height : this.cv.clientHeight || 420));
    this.dpr = clp(typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1, 1, 2);
    this.cw = w; this.ch = h;
    const pw = M.round(w * this.dpr), ph = M.round(h * this.dpr);
    if (this.cv.width !== pw || this.cv.height !== ph) { this.cv.width = pw; this.cv.height = ph; }
  }

  private async tryGpu(aux: HTMLCanvasElement): Promise<boolean> {
    const g = (navigator as unknown as NavGpu).gpu; if (!g) return false;
    try {
      const ad = await g.requestAdapter(); if (!ad) return false;
      const dv = await ad.requestDevice({ requiredFeatures: ad.features.has("timestamp-query") ? ["timestamp-query"] : [] });
      if (this.dead) { dv.destroy(); return false; }
      dv.addEventListener?.("uncapturederror", (e: Event) => { e.preventDefault(); this.dropGpu("err"); });
      void dv.lost?.then((i) => { if (!this.dead && this.dev === dv) this.dropGpu(i.reason || "lost"); });
      if (!dv.createShaderModule || !dv.createRenderPipeline || !dv.createBindGroupLayout || !dv.createPipelineLayout || !dv.createBindGroup || !dv.queue.writeBuffer) { dv.destroy(); return false; }
      const ft = async (n: string): Promise<string | null> => { try { const r = await fetch(this.sBase + "/" + n); return r.ok ? await r.text() : null; } catch { return null; } };
      const [wG, wO] = await Promise.all([ft("pass_02_globe_projection.wgsl"), ft("pass_05_telemetry_overlays.wgsl")]);
      if (!wG || !wO) { dv.destroy(); return false; }
      const mG = dv.createShaderModule({ code: wG }), mO = dv.createShaderModule({ code: wO });
      for (const m of [mG, mO]) if (m.getCompilationInfo && (await m.getCompilationInfo()).messages.some((x) => x.type === "error")) { dv.destroy(); return false; }
      const fmt = g.getPreferredCanvasFormat?.() ?? "bgra8unorm", uB = dv.createBuffer({ size: 192, usage: 0x48 }), oB = dv.createBuffer({ size: MAX_OVERLAY_PRIMITIVES * 64, usage: 0x88 });
      const e0 = { binding: 0, visibility: 3, buffer: { type: "uniform" } }, lG = dv.createBindGroupLayout({ entries: [e0] }), lO = dv.createBindGroupLayout({ entries: [e0, { binding: 1, visibility: 3, buffer: { type: "read-only-storage" } }] });
      const cp = { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha", operation: "add" }, r0 = { binding: 0, resource: { buffer: uB } };
      const mkP = (ly: unknown, md: unknown, vs: string, fs: string, bl?: unknown): unknown => dv.createRenderPipeline!({ layout: dv.createPipelineLayout!({ bindGroupLayouts: [ly] }), vertex: { module: md, entryPoint: vs }, fragment: { module: md, entryPoint: fs, targets: [bl ? { format: fmt, blend: bl } : { format: fmt }] }, primitive: { topology: "triangle-list" } });
      const rc = aux.getContext("webgpu") as unknown as GpuCanvasContextLike | null;
      if (!rc) { uB.destroy(); oB.destroy(); dv.destroy(); return false; }
      rc.configure({ device: dv, format: fmt, alphaMode: "opaque" });
      this.dev = dv; this.gctx = rc; this.uBuf = uB; this.oBuf = oB;
      this.gPipe = mkP(lG, mG, "vs_fullscreen", "fs_globe_projection");
      this.oPipe = mkP(lO, mO, "vs_overlay", "fs_overlay", { color: cp, alpha: { ...cp, srcFactor: "one" } });
      this.gBg = dv.createBindGroup({ layout: lG, entries: [r0] }); this.oBg = dv.createBindGroup({ layout: lO, entries: [r0, { binding: 1, resource: { buffer: oB } }] });
      this.gov.destroy(); this.gov = new TimestampGovernor(dv); this.mode = "webgpu_ts_pending"; return true;
    } catch { return false; }
  }

  private dropGpu(r: string): void {
    this.lr = r; this.uBuf?.destroy(); this.oBuf?.destroy(); this.uBuf = this.oBuf = null;
    if (this.dev) { try { this.dev.destroy(); } catch { void 0; } this.dev = null; }
    this.gctx = null; this.gPipe = this.oPipe = this.gBg = this.oBg = null;
    this.gov.destroy(); this.gov = new TimestampGovernor(null); this.mode = "fallback_2d";
  }
  public getGovernor(): TimestampGovernor { return this.gov; }
  public getFallbackReason(): string { return this.lr; }
  public getBackendStatus(): RendererBackendStatus {
    if (this.mode === "webgpu_ts_pending" && this.gov.snapshot().hardwareTimestampsActive) this.mode = "webgpu_hw_ts";
    return this.mode;
  }

  public renderFrame(inp: RendererRenderInput): CockpitRenderFrameResult {
    if (this.hl || !this.cv) return { rendered: false, backend: this.mode, governor: this.gov.snapshot() };
    const fp = clp(inp.faultPulse ?? 0);
    if (!inp.paused && ++this.tk % 3 === 0) {
      const f = inp.cl0To12, p = inp.cl13To16, an = f.frAnomalyFlag > 0 || fp > 0.12, fk = inp.faultKind;
      for (let r = 0; r < 8; r += 1) {
        const w = this.wf[r]; w.pop();
        const pk = an && (r === 0 || (fk === "lora" && r === 1) || (fk === "sybil" && r === 2) || (fk === "mtu" && r === 4));
        w.unshift(clp(0.24 + (r === 0 ? 0.22 : r * 0.02) + 0.14 * M.sin(inp.timeSec * (2.6 + r * 0.35) + r * 1.1) + (pk ? 0.56 + 0.2 * fp : 0), 0.08, 0.99));
      }
      const vs = [this.gov.snapshot().totalGpuUs / 320 + (an ? 0.25 : 0), 0.18 + ((f.spscWriteHead - f.spscReadTail) >>> 0) / 512 + 0.08 * M.sin(inp.timeSec * 2.1), p.cl15.allocatedKvBlocks / M.max(1, p.cl15.totalKvBlocks) + 0.12 * M.sin(inp.timeSec * 1.3), 0.42 + (an ? 0.48 : 0.1 * M.cos(inp.timeSec * 3.1))];
      for (let c = 0; c < 4; c += 1) { this.spk[c].shift(); this.spk[c].push(clp(vs[c], 0.06, 1)); }
    }
    if (this.dev && this.gctx && this.gPipe && this.oPipe) { try { this.gpuStep(inp); } catch { this.dropGpu("exc"); } }
    if (!this.gov.isHardwareEnabled()) {
      const sc = clp(this.gov.currentAgentCount() / 16384), est: number[] = [];
      for (let i = 0; i < PASS_COUNT; i += 1) est.push((PASS_BUDGETS_US[i] ?? 24) * (i === 2 ? 0.42 + 0.48 * sc : 0.68 + fp * 0.22));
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
    const c = inp.camera, ex = M.sin(c.yawRad) * M.cos(c.pitchRad) * c.distance, ey = M.sin(c.pitchRad) * c.distance, ez = M.cos(c.yawRad) * M.cos(c.pitchRad) * c.distance;
    mat4PerspectiveWebGpu(this.pM, 0.82, 1, 0.1, 40); mat4LookAt(this.vM, ex, ey, ez, 0, 0, 0);
    mat4Mul(this.vp, this.pM, this.vM); mat4Invert(this.ivp, this.vp);
    this.uD.set(this.vp, 0); this.uD.set(this.ivp, 16);
    this.uD.set([ex, ey, ez, inp.lensId === 1 ? 0.85 : c.projBlend, 128, 128, inp.timeSec, 1, 0, 0, inp.lensId, 0, this.gov.currentAgentCount()], 32);
    dv.queue.writeBuffer(uB, 0, this.uD); this.ob.buildForLens(inp.lensId, inp.cl0To12);
    if (this.ob.count > 0) dv.queue.writeBuffer(oB, 0, this.ob.data);
    const enc = dv.createCommandEncoder(), ts = this.gov.timestampWritesForPass(0);
    const ca = [{ view: gc.getCurrentTexture().createView(), clearValue: { r: 0.08, g: 0.086, b: 0.09, a: 1 }, loadOp: "clear" as const, storeOp: "store" as const }];
    const desc: GpuRenderPassDescriptorLike = ts ? { colorAttachments: ca, timestampWrites: ts } : { colorAttachments: ca };
    const ps = enc.beginRenderPass(desc);
    ps.setPipeline?.(this.gPipe); ps.setBindGroup?.(0, this.gBg); ps.draw(3, 1, 0, 0);
    if (this.ob.count > 0) { ps.setPipeline?.(this.oPipe); ps.setBindGroup?.(0, this.oBg); ps.draw(6, this.ob.count, 0, 0); }
    ps.end(); this.gov.encodeResolve(enc); dv.queue.submit([enc.finish()]); this.gov.scheduleReadbackNMinus2();
  }

  private hudRects(w: number, h: number): Rect[] {
    const sm = w < 540, cw = sm ? M.min(168, w * 0.44) : 204, rw = sm ? M.min(176, w * 0.46) : 228;
    return [[6, 6, 12 + cw, sm ? 60 : 72], [w - rw - 12, 6, w - 6, sm ? 62 : 76], [6, h - (sm ? 66 : 78), 12 + cw, h - 6], [w - rw - 12, h - (sm ? 54 : 62), w - 6, h - 6]];
  }

  private paint(ctx: CanvasRenderingContext2D, inp: RendererRenderInput, fp: number): void {
    const w = this.cw, h = this.ch, pal = PALS[inp.theme], gl = [hx(pal[C_ORG], 0.08), hx(pal[C_BLU], 0.06), hx(pal[C_WEL], 0.86)], m = inp.renderMode ?? "3d";
    ctx.save(); ctx.scale(this.dpr, this.dpr); ctx.fillStyle = pal[C_WEL]; ctx.fillRect(0, 0, w, h);
    const ex = this.hudRects(w, h), sc = this.scene(inp, w, h, fp, ex);
    if (m === "split") {
      const mid = M.round(w * clp(inp.splitRatio ?? 0.5, 0.15, 0.85));
      ctx.save(); ctx.beginPath(); ctx.rect(0, 0, mid, h); ctx.clip(); this.bgStage(ctx, w, h, pal, gl); this.draw3D(ctx, sc, w, h, pal, inp); ctx.restore();
      ctx.save(); ctx.beginPath(); ctx.rect(mid, 0, w - mid, h); ctx.clip(); this.drawAscii(ctx, sc, w, h, pal, inp); ctx.restore();
      ctx.fillStyle = pal[C_ORG]; ctx.fillRect(mid - 1, 0, 2, h);
      const t = "3D ◄ ┃ ► ASCII"; ctx.font = "700 10px ui-monospace, monospace";
      const pw = ctx.measureText(t).width + 16;
      rr(ctx, mid - pw * 0.5, 8, pw, 20, gl[2], pal[C_ORG], 1.2);
      ctx.textAlign = "center"; ctx.textBaseline = "middle"; tx(ctx, t, mid, 18, pal[C_INK]);
      rr(ctx, mid - 22, h * 0.5 - 12, 44, 24, pal[C_ORG], pal[C_WEL], 1.2);
      tx(ctx, "◄ ┃ ►", mid, h * 0.5, pal[C_WEL]);
    } else if (m === "ascii") this.drawAscii(ctx, sc, w, h, pal, inp);
    else { this.bgStage(ctx, w, h, pal, gl); this.draw3D(ctx, sc, w, h, pal, inp); }
    this.drawHuds(ctx, sc, w, pal, gl, ex, inp, fp);
    ctx.restore();
  }

  private bgStage(ctx: CanvasRenderingContext2D, w: number, h: number, pal: readonly string[], gl: readonly string[]): void {
    const gr = (cx: number, cy: number, r: number, col: string): void => {
      const g = ctx.createRadialGradient(cx, cy, 12, cx, cy, r); g.addColorStop(0, col); g.addColorStop(1, "rgba(0,0,0,0)"); ctx.fillStyle = g; ctx.fillRect(0, 0, w, h);
    };
    gr(w * 0.5, h * 0.5, M.max(w, h) * 0.6, gl[0]); gr(w * 0.72, h * 0.34, M.max(w, h) * 0.48, gl[1]);
    ctx.strokeStyle = pal[C_RUL]; ctx.lineWidth = 0.5; ctx.globalAlpha = 0.32; ctx.beginPath();
    for (let x = 40; x < w; x += 40) { ctx.moveTo(x, 0); ctx.lineTo(x, h); }
    for (let y = 40; y < h; y += 40) { ctx.moveTo(0, y); ctx.lineTo(w, y); }
    ctx.stroke(); ctx.globalAlpha = 0.44; ctx.strokeStyle = pal[C_HI]; ctx.lineWidth = 0.9; ctx.beginPath();
    for (let x = M.round(w * 0.28); x < w * 0.72; x += 18) { const l = x % 72 === 0 ? 7 : 3; ctx.moveTo(x, 0); ctx.lineTo(x, l); ctx.moveTo(x, h); ctx.lineTo(x, h - l); }
    for (let y = M.round(h * 0.24); y < h * 0.76; y += 18) { const l = y % 72 === 0 ? 7 : 3; ctx.moveTo(0, y); ctx.lineTo(l, y); ctx.moveTo(w, y); ctx.lineTo(w - l, y); }
    ctx.stroke(); ctx.globalAlpha = 1;
  }

  private sFloor(s: Sc, b: ProjBasis, y: number, r: number): void {
    for (let i = -4; i <= 4; i += 1) {
      const p = (i / 4) * r, c = i === 0 ? C_HI : C_RUL, a = i === 0 ? 0.36 : 0.2, w = i === 0 ? 0.9 : 0.55;
      P(b, p, y, -r, TA); P(b, p, y, r, TB); L(s, TA, TB, c, w, a, -1.8);
      P(b, -r, y, p, TA); P(b, r, y, p, TB); L(s, TA, TB, c, w, a, -1.8);
    }
    ring3(s, b, r * 0.55, y, 0, 0, 32, C_RUL, 0.7, 0.28, 4);
    ring3(s, b, r * 0.92, y, 0, 0, 40, C_HI, 0.85, 0.3, 4);
  }

  private scene(inp: RendererRenderInput, vw: number, vh: number, fp: number, ex: Rect[]): Sc {
    const s: Sc = { ln: [], qd: [], pt: [], lb: [], gR: 0, gX: 0, gY: 0, gM: 0, aj: -1, hX: -1, hY: -1, hT: "", hS: "", rel: [] };
    const cx = vw * 0.5, cy = vh * [0.51, 0.51, 0.56, 0.56, 0.55][inp.lensId], c = inp.camera;
    const sc = M.min(vw, vh) * [0.78, 0.72, 0.74, 0.78, 0.82][inp.lensId];
    const b = makeProjector(c.yawRad, c.pitchRad, c.distance * [1.15, 1.18, 1.08, 1.26, 1.08][inp.lensId], cx, cy, sc, c.fov), t = inp.paused ? 0 : inp.timeSec;
    if (inp.lensId === 0) this.sPoin(s, b, inp, cx, cy, vw, vh, sc, t, fp);
    else if (inp.lensId === 1) this.sGlobe(s, b, cx, cy, sc, t, ex, vw);
    else if (inp.lensId === 2) this.sLat(s, b, inp, t, fp);
    else if (inp.lensId === 3) this.sSab(s, b, inp, t, fp);
    else this.sChaos(s, b, inp, t, fp);
    return s;
  }

  private sPoin(s: Sc, b: ProjBasis, inp: RendererRenderInput, cx: number, cy: number, vw: number, vh: number, sc: number, t: number, fp: number): void {
    this.sFloor(s, b, -1.08, 1.45); s.gX = cx; s.gY = cy; s.gR = sc * (b.fov / M.max(0.8, b.dist)); s.gM = 1;
    for (let r = -2; r <= 2; r += 1) ring3(s, b, M.cos(rad(r * 28)) * 1.02, M.sin(rad(r * 28)) * 1.02, 0, 0, 36, r === 0 ? C_AQA : C_RUL, r === 0 ? 1.15 : 0.72, r === 0 ? 0.58 : 0.34, r === 0 ? 3 : 0);
    for (let m = 0; m < 6; m += 1) ring3(s, b, 1.02, 0, PI * 0.5, rad(m * 30), 36, m % 3 === 0 ? C_BLU : C_RUL, m % 3 === 0 ? 1 : 0.65, 0.38, m === 0 ? 3 : 0);
    const px = inp.pointerXNorm * vw, py = inp.pointerYNorm * vh, pr: [number, number][] = [];
    let bD = 9999, bI = -1, bX = 0, bY = 0, bS = 0;
    for (let i = 0; i < this.pn.length; i += 1) {
      const n = this.pn[i], dr = t * (i < 24 ? 0.16 : i < 144 ? -0.06 : 0.03), cd = M.cos(dr), sd = M.sin(dr);
      P(b, n[0] * cd + n[2] * sd, n[1], -n[0] * sd + n[2] * cd, TA); pr.push([TA[0], TA[1]]);
      const df = clp(0.55 + TA[2] * 0.52, 0.18, 1), fl = (inp.cl0To12.frAnomalyFlag > 0 || fp > 0.1) && i % 23 === 0;
      const col = fl ? C_RED : i < 24 ? C_ORG : i % 7 === 0 ? C_YLW : i % 5 === 0 ? C_AQA : i % 3 === 0 ? C_BLU : C_GRN;
      s.pt.push([TA[0], TA[1], TA[2], (i < 24 ? 3.8 : i < 72 ? 2.6 : 1.75) * TA[3] * (0.65 + 0.55 * df), col, df, i < 24 || fl || i % 11 === 0 ? 1 : 0]);
      if (i === 7 || i === 14) s.rel.push([TA[0], TA[1], i === 7 ? "RELAY-07" : "RELAY-14", "|z|=" + n[3].toFixed(2) + (i === 7 ? " 3-HOP" : " ML-KEM"), i === 7 ? C_ORG : C_AQA]);
      if (inp.pointerActive && TA[2] > -0.45) { const d = M.hypot(TA[0] - px, TA[1] - py); if (d < bD) { bD = d; bI = i; bX = TA[0]; bY = TA[1]; bS = n[3]; } }
    }
    for (let i = 0; i < 24; i += 1) {
      const ia = (i * 5) % 288, ib = (i * 11 + 37) % 288, na = this.pn[ia], nb = this.pn[ib], o = i % 3 === 0;
      const bf = (u: number): V3 => { const q = 1 - u; return [0, 1, 2].map((d) => q * q * na[d] + 0.44 * q * u * (na[d] + nb[d]) + u * u * nb[d]) as V3; };
      let lx = pr[ia][0], ly = pr[ia][1];
      for (let k = 1; k <= 10; k += 1) { pv(b, bf(k / 10), TA); s.ln.push([lx, ly, TA[0], TA[1], TA[2], o ? C_ORG : i % 2 === 0 ? C_BLU : C_AQA, o ? 1.4 : 0.72, o ? 0.68 : 0.26]); lx = TA[0]; ly = TA[1]; }
      if (o) pTr(s, b, bf, ((t * 0.36 + i * 0.13) % 1 + 1) % 1, 8, 0.022, 3.4, C_YLW, C_ORG);
    }
    if (bI >= 0 && bD < 56) { s.hX = bX; s.hY = bY; s.hT = "NODE #" + bI + " |z|=" + bS.toFixed(3); s.hS = "hop=" + ((bI % 3) + 1) + " lat=" + (118 + (bI % 19) * 11) + "us"; }
    else { pv(b, [this.pn[7][0], this.pn[7][1], this.pn[7][2]], TA); s.hX = TA[0]; s.hY = TA[1]; s.hT = "RELAY-07 |z|=0.240"; s.hS = "SPHINX 3-HOP ACTIVE"; }
  }

  private sGlobe(s: Sc, b: ProjBasis, cx: number, cy: number, sc: number, t: number, ex: Rect[], vw: number): void {
    this.sFloor(s, b, -1.16, 1.5); s.gX = cx; s.gY = cy; s.gR = sc * (b.fov / M.max(0.8, b.dist)); s.gM = 2;
    for (let la = -60; la <= 60; la += 30) ring3(s, b, M.cos(rad(la)), M.sin(rad(la)), 0, 0, 36, la === 0 ? C_AQA : C_RUL, la === 0 ? 1.15 : 0.6, la === 0 ? 0.56 : 0.24, la === 0 ? 3 : 0);
    for (let lo = 0; lo < 180; lo += 30) ring3(s, b, 1, 0, PI * 0.5, rad(lo), 36, lo === 0 ? C_BLU : C_RUL, lo === 0 ? 0.9 : 0.55, 0.24);
    for (let rg = 0; rg < 2; rg += 1) {
      const rr = 1.2 + rg * 0.14, tx0 = PI * 0.5 - (rg === 0 ? 0.42 : -0.56), tz = 0.18 * rg;
      ring3(s, b, rr, 0, tx0, tz, 44, rg === 0 ? C_HI : C_PRP, 0.95, 0.5, 4);
      const sp = (aa: number): V3 => { const x0 = M.cos(aa) * rr, z0 = M.sin(aa) * rr, y1 = -z0 * M.sin(tx0); return [x0 * M.cos(tz) - y1 * M.sin(tz), x0 * M.sin(tz) + y1 * M.cos(tz), z0 * M.cos(tx0)]; };
      for (let st = 0; st < 3; st += 1) pTr(s, b, sp, t * (rg === 0 ? 0.55 : -0.44) + (st * PI2) / 3, 4, 0.06, 3.4, rg === 0 ? C_ORG : C_YLW, C_AQA);
    }
    const px = POPS.map((p) => ll(p[0], p[1], 1.012)), vis: [number, number, number, string][] = [];
    for (let i = 0; i < POPS.length; i += 1) {
      pv(b, px[i], TA);
      if (TA[2] >= 0) { s.pt.push([TA[0], TA[1], TA[2] + 0.03, 3.8 * TA[3], i % 4 === 0 ? C_ORG : C_AQA, clp(0.55 + TA[2] * 0.55), 1]); vis.push([TA[0], TA[1], TA[2], POPS[i][2]]); }
    }
    vis.sort((a, c) => c[2] - a[2]);
    const placed: Rect[] = [...ex], offs: [number, number][] = [[8, -6], [-32, -6], [-12, -16], [-12, 10]];
    for (const [lx, ly, lz, nm] of vis) for (const [ox, oy] of offs) {
      const rc: Rect = [lx + ox - 2, ly + oy - 7, lx + ox + nm.length * 6.5 + 4, ly + oy + 7];
      if (rc[0] < 6 || rc[2] > vw - 6 || placed.some((r) => hit(rc, r))) continue;
      placed.push(rc); s.lb.push([lx + ox, ly + oy, lz + 0.04, nm, C_INK, "left", 1]); break;
    }
    for (let i = 0; i < 18; i += 1) {
      const a = px[i % 16], c = px[(i * 5 + 3) % 16], f = i % 3 === 0, cc = f ? C_ORG : i % 2 === 0 ? C_PRP : C_BLU;
      const gp = (u: number): V3 => { const m = [0, 1, 2].map((d) => a[d] * (1 - u) + c[d] * u), lf = (1.012 + M.sin(u * PI) * 0.34) / M.max(0.01, M.hypot(m[0], m[1], m[2])); return [m[0] * lf, m[1] * lf, m[2] * lf]; };
      let lx = 0, ly = 0;
      for (let k = 0; k <= 14; k += 1) { pv(b, gp(k / 14), TA); if (k > 0) s.ln.push([lx, ly, TA[0], TA[1], TA[2], cc, f ? 1.5 : 0.95, TA[2] >= -0.22 ? (f ? 0.78 : 0.48) : 0.1]); lx = TA[0]; ly = TA[1]; }
      pTr(s, b, gp, ((t * 0.3 + i * 0.17) % 1 + 1) % 1, 5, 0.025, 3.2, C_YLW, cc);
    }
    if (vis.length > 0) { s.hX = vis[0][0]; s.hY = vis[0][1]; s.hT = vis[0][3] + " PoP | K=64/128"; s.hS = "GF(256) 3-PATH RELAY"; }
  }

  private sLat(s: Sc, b: ProjBasis, inp: RendererRenderInput, t: number, fp: number): void {
    this.sFloor(s, b, -0.82, 1.48);
    s.aj = M.min(1664, 920 + M.round(M.sin(t * 1.1) * 260) + (inp.cl0To12.frAnomalyFlag > 0 || fp > 0.1 ? 520 : 0));
    const tr = [[16, -0.7, 0.96, C_GRN], [12, -0.34, 0.72, C_AQA], [8, 0.02, 0.48, C_BLU], [4, 0.38, 0.25, C_YLW], [1, 0.78, 0, C_ORG]];
    const tp: V3[][] = tr.map(([n, y, r]) => Array.from({ length: n }, (_, i) => { const a = (i / M.max(1, n)) * PI2 + 0.22; return [M.cos(a) * r, y, M.sin(a) * r]; }));
    const act = M.floor(t * 3.2) % 16;
    for (let l = 0; l < 4; l += 1) {
      const src = tp[l], dst = tp[l + 1];
      for (let i = 0; i < src.length; i += 1) {
        const nx = src[(i + 1) % src.length], p0 = dst[M.floor((i * dst.length) / src.length)], p1 = dst[M.floor((((i + 1) % src.length) * dst.length) / src.length)];
        pv(b, src[i], TA); pv(b, nx, TB); pv(b, p1, TC); pv(b, p0, TD);
        const h = l === 0 && i === act;
        Q(s, TA, TB, TC, TD, h ? C_ORG : tr[l][3], h ? 0.56 : 0.24 + 0.24 * M.abs(M.sin(i * 0.7 + l * 1.2 + b.cy)), h ? C_YLW : C_HI, h ? 0.95 : 0.46);
        if (h || i % 2 === 0) { const u = ((t * 0.95 + i * 0.19 + l * 0.31) % 1 + 1) % 1; P(b, src[i][0] * (1 - u) + p0[0] * u, src[i][1] * (1 - u) + p0[1] * u, src[i][2] * (1 - u) + p0[2] * u, TA); s.pt.push([TA[0], TA[1], TA[2] + 0.04, (h ? 3.8 : 2.1) * TA[3], h ? C_YLW : C_AQA, 0.94, h ? 1 : 0]); }
      }
    }
    for (let l = 0; l < 5; l += 1) for (const q of tp[l]) { pv(b, q, TA); s.pt.push([TA[0], TA[1], TA[2] + 0.02, (l === 4 ? 8.2 : l === 3 ? 4.4 : 2.8) * TA[3], l === 4 ? C_ORG : tr[l][3], 0.96, l >= 3 ? 1 : 0]); }
    for (let ti = 0; ti < 2; ti += 1) {
      const tx0 = (u: number, v: number): V3 => {
        const cu = M.cos(u + t * (ti === 0 ? 0.42 : -0.35)), su = M.sin(u + t * (ti === 0 ? 0.42 : -0.35)), R = ti === 0 ? 1.04 : 0.92, q = R + 0.16 * M.cos(v + t * 0.72), y = 0.16 * M.sin(v + t * 0.72), x = q * cu, z = q * su;
        return ti === 0 ? [x, y * 0.9 - z * 0.32 - 0.1, y * 0.32 + z * 0.9] : [x * 0.7 - y * 0.7, x * 0.7 + y * 0.7 - 0.06, z];
      };
      for (let iu = 0; iu < 24; iu += 1) {
        const u0 = (iu / 24) * PI2, u1 = ((iu + 1) / 24) * PI2;
        for (let iv = 0; iv < 8; iv += 2) { pv(b, tx0(u0, (iv / 8) * PI2), TA); pv(b, tx0(u1, (iv / 8) * PI2), TB); L(s, TA, TB, ti === 0 ? C_PRP : C_YLW, iv === 0 ? 1.1 : 0.65, M.max(0.2, 0.56 + TA[2] * 0.34)); }
        pv(b, tx0(u0, t * 2 + iu * 0.5), TA); s.pt.push([TA[0], TA[1], TA[2] + 0.03, 2.5 * TA[3], ti === 0 ? C_YLW : C_AQA, 0.9, 1]);
      }
    }
    const c18 = inp.cl17To24.cl18; P(b, 0, 0.78, 0, TA);
    s.hX = TA[0]; s.hY = TA[1]; s.hT = "AJTAI APEX | d=5"; s.hS = "NTT " + (c18.lastNttUs || 184) + "us SC " + (c18.lastSumcheckUs || 92) + "us";
    s.lb.push([TA[0], TA[1] - 18, TA[2] + 0.1, "16-ARY | 1,048,576 LEAVES", C_INK, "center", 0]);
  }

  private box(s: Sc, b: ProjBasis, cx: number, cz: number, hw: number, h: number, y0: number, col: number, fl: boolean): void {
    const vs: V3[] = [];
    for (let i = 0; i < 8; i += 1) { P(b, cx + (i & 1 ? hw : -hw), y0 + (i & 4 ? h : 0), cz + (i & 2 ? hw : -hw), TA); vs.push([TA[0], TA[1], TA[2]]); }
    for (const [f, sh] of [["4576", 0.95], ["0154", 0.62], ["1375", 0.42], ["3267", 0.68], ["2046", 0.36]] as const) Q(s, vs[+f[0]], vs[+f[1]], vs[+f[2]], vs[+f[3]], fl ? C_RED : col, sh * 0.85, C_WEL, 0.78);
  }

  private sSab(s: Sc, b: ProjBasis, inp: RendererRenderInput, t: number, fp: number): void {
    const f = inp.cl0To12, p = inp.cl13To16, x = inp.cl17To24, yF = -0.58; this.sFloor(s, b, yF - 0.02, 1.55);
    const oks = [p.cl13.valid, p.cl14.valid, p.cl15.valid, p.cl16.valid, x.cl17.valid, x.cl18.valid, x.cl19.valid, x.cl20.valid, x.cl21.valid, x.cl22.valid, x.cl23.valid, x.cl24.valid];
    P(b, -1.26, yF, -0.78, TA); P(b, 1.26, yF, -0.78, TB); P(b, 1.26, yF, 0.9, TC); P(b, -1.26, yF, 0.9, TD); Q(s, TA, TB, TC, TD, C_CRD, 0.78, C_HI, 0.85, -1.6);
    for (let i = 0; i < 4; i += 1) { P(b, -1.16, yF + 0.02, -0.52 + i * 0.25, TA); s.lb.push([TA[0], TA[1], 0.4, "0x" + (i * 1024).toString(16).toUpperCase().padStart(3, "0"), C_MUT, "right", 0]); }
    let pkX = 0, pkY = 0, pkI = 0;
    for (let i = 0; i < 32; i += 1) {
      const ok = i < 5 ? f.validBase : i < 9 ? f.validCl5 : i < 13 ? f.validCl9 : (oks[i - 13] ?? false);
      const fl = (i === 3 || i === 24) && (f.frAnomalyFlag > 0 || fp > 0.1);
      const h = fl ? 0.96 : ok ? 0.24 + 0.44 * M.abs(M.sin(t * 2.1 + i * 0.61)) + (i >= 17 && i <= 24 ? 0.22 : 0) : 0.06;
      const col = fl ? C_RED : !ok ? C_HI : h > 0.68 ? C_ORG : h > 0.52 ? C_YLW : h > 0.36 ? C_GRN : C_BLU;
      const bx = -0.94 + (i % 8) * 0.27, bz = -0.54 + (i >> 3) * 0.25; this.box(s, b, bx, bz, 0.095, h, yF, col, fl);
      if (fl || i % 7 === M.floor(t * 2) % 7) { P(b, bx, yF + h, bz, TA); P(b, bx, yF + h + 0.38, bz, TB); L(s, TA, TB, fl ? C_RED : C_YLW, 1.4, 0.72, TA[2] + 0.1); s.pt.push([TB[0], TB[1], TB[2] + 0.05, 2.8 * TB[3], fl ? C_RED : C_YLW, 0.95, 1]); if (fl || pkI === 0) { pkX = TB[0]; pkY = TB[1]; pkI = i; } }
    }
    const rx = -0.78, rz = 0.62, rr = 0.32; ring3(s, b, rr, yF + 0.04, 0, 0, 28, C_BLU, 1.5, 0.7, 0, rx, rz, 0.78);
    for (let k = 0; k < 16; k += 1) { const a = t * 1.15 + (k / 16) * PI2; this.box(s, b, rx + M.cos(a) * rr, rz + M.sin(a) * rr * 0.78, 0.028, k % 8 === 0 ? 0.12 : 0.065, yF + 0.03, k === 0 ? C_ORG : k === 8 ? C_YLW : k % 3 === 0 ? C_BLU : C_AQA, false); }
    P(b, rx, yF + 0.28, rz, TA); s.lb.push([TA[0], TA[1], 0.9, "SPSC " + ((f.spscWriteHead - f.spscReadTail) >>> 0) + "/4096", C_INK, "center", 0]);
    const pC = [C_GRN, C_BLU, C_ORG], pI = [f.activePlane, f.readyPlane, f.writePlane], pN = ["READ", "READY", "WRITE"];
    for (let q = 0; q < 3; q += 1) {
      const ox = -0.02 + q * 0.48, oz = 0.62, pw = 0.4, wf = (u: number, v: number): number => yF + 0.1 + 0.065 * M.sin(u * 6 + t * 2.6 + q * 1.8) * M.cos(v * 6 - t * 2);
      for (let gx = 0; gx < 9; gx += 1) for (let gz = 0; gz < 9; gz += 1) {
        const u0 = gx / 9, u1 = (gx + 1) / 9, v0 = gz / 9, v1 = (gz + 1) / 9;
        P(b, ox + (u0 - 0.5) * pw, wf(u0, v0), oz + (v0 - 0.5) * pw * 0.85, TA); P(b, ox + (u1 - 0.5) * pw, wf(u1, v0), oz + (v0 - 0.5) * pw * 0.85, TB);
        P(b, ox + (u1 - 0.5) * pw, wf(u1, v1), oz + (v1 - 0.5) * pw * 0.85, TC); P(b, ox + (u0 - 0.5) * pw, wf(u0, v1), oz + (v1 - 0.5) * pw * 0.85, TD);
        Q(s, TA, TB, TC, TD, pC[q], 0.34, pC[q], 0.72, 0.1);
      }
      P(b, ox, yF + 0.28, oz, TA); s.lb.push([TA[0], TA[1], 0.9, pN[q] + " P" + pI[q], pC[q], "center", 0]);
      if (q < 2) {
        let lx = 0, ly = 0;
        for (let k = 0; k <= 8; k += 1) { const u = k / 8; P(b, ox + pw * 0.3 + (0.48 - pw * 0.6) * u, yF + 0.18 + M.sin(u * PI) * 0.22, oz, TA); if (k > 0) s.ln.push([lx, ly, TA[0], TA[1], 0.8, C_YLW, 1.35, 0.76]); lx = TA[0]; ly = TA[1]; }
      }
    }
    s.hX = pkX; s.hY = pkY; s.hT = "CL" + pkI + " WRITE BEAM"; s.hS = "5.1 MiB ZERO-COPY";
  }

  private sChaos(s: Sc, b: ProjBasis, inp: RendererRenderInput, t: number, fp: number): void {
    const y0 = -0.62, yC = y0 + 0.88, fl = fp > 0.08 || inp.cl0To12.frAnomalyFlag > 0; this.sFloor(s, b, y0 - 0.02, 1.48);
    const fk = inp.faultKind || "", fc = fk === "lora" ? 1 : fk === "sybil" ? 2 : fk === "mtu" ? 4 : 0;
    const xP = -1.2 + (30 / 47) * 2.4, zP = 0.78 - fc * 0.22;
    P(b, -1.25, yC, -0.82, TA); P(b, 1.25, yC, -0.82, TB); P(b, 1.25, yC, 0.82, TC); P(b, -1.25, yC, 0.82, TD); Q(s, TA, TB, TC, TD, C_YLW, fl ? 0.14 : 0.06, C_YLW, 0.78, 0.05);
    P(b, 1.2, yC + 0.08, 0.65, TA); s.lb.push([TA[0], TA[1], 0.9, "Q8.24 CLIP CEILING (300 us)", C_YLW, "right", 0]);
    for (let r = 7; r >= 0; r -= 1) {
      const z = 0.78 - r * 0.22, vs = this.wf[r], n = vs.length, col = r === fc && fl ? C_RED : CH_COL[r];
      const spk = (k: number): number => (fl && r === fc ? 0.62 * M.exp(-M.pow((k - 30) / 3.5, 2)) : 0);
      for (let k = 0; k < n - 1; k += 1) {
        const x0 = -1.2 + (k / (n - 1)) * 2.4, x1 = -1.2 + ((k + 1) / (n - 1)) * 2.4;
        const h0 = y0 + clp(vs[k] + spk(k), 0.08, 1.1) * 1.04, h1 = y0 + clp(vs[k + 1] + spk(k + 1), 0.08, 1.1) * 1.04, hs = M.max(h0, h1) >= yC - 0.02;
        P(b, x0, y0, z, TA); P(b, x1, y0, z, TB); P(b, x1, h1, z, TC); P(b, x0, h0, z, TD);
        Q(s, TA, TB, TC, TD, hs ? C_RED : col, M.max(0.08, 0.3 - r * 0.025), C_WEL, 0, z - 0.01);
        L(s, TD, TC, hs ? C_RED : col, r === fc || r === 0 ? 2.2 : 1.15, M.max(0.32, 0.96 - r * 0.08), z + 0.01);
      }
      P(b, -1.24, y0 + 0.14, z, TA); s.lb.push([TA[0], TA[1], z + 0.05, CH_LBL[r], col, "right", 0]);
    }
    const tag = fk === "sybil" ? "ZK-RLN SLASH" : fk === "mtu" ? "FEC BURST REC" : fk === "thermal" ? "THERMAL CAP" : "L2 CLIP + RLN";
    if (fl) {
      ring3(s, b, 0.16 + (1 - fp) * 0.6, yC + 0.02, 0, 0, 32, C_RED, 2, M.max(0.28, fp), 0, xP, zP, 1);
      P(b, xP, y0, zP, TA); P(b, xP, yC + 0.28, zP, TB); L(s, TA, TB, C_RED, 2.4, 0.92, zP + 0.3);
      s.pt.push([TB[0], TB[1], zP + 0.35, 6 + M.sin(t * 14) * 1.4, C_RED, 1, 1]); s.hX = TB[0]; s.hY = TB[1]; s.hT = tag; s.hS = "CONTAINED Q8.24";
    } else { P(b, xP, y0 + this.wf[0][30] * 1.04, 0.78, TA); s.hX = TA[0]; s.hY = TA[1]; s.hT = "CH0 GPU PASS"; s.hS = "WITHIN 300 us CAP"; }
  }

  private draw3D(ctx: CanvasRenderingContext2D, s: Sc, vw: number, vh: number, pal: readonly string[], inp: RendererRenderInput): void {
    if (s.gR > 0) {
      const f = s.gM === 2;
      if (f) { const at = ctx.createRadialGradient(s.gX, s.gY, s.gR * 0.92, s.gX, s.gY, s.gR * 1.16); at.addColorStop(0, "rgba(254,128,25,.24)"); at.addColorStop(0.55, "rgba(131,165,152,.1)"); at.addColorStop(1, "rgba(0,0,0,0)"); circ(ctx, s.gX, s.gY, s.gR * 1.16, at, true); }
      const gr = ctx.createRadialGradient(s.gX - s.gR * 0.3, s.gY - s.gR * 0.3, s.gR * 0.06, s.gX, s.gY, s.gR);
      gr.addColorStop(0, pal[f ? C_CRD : C_HI]); gr.addColorStop(1, pal[C_WEL]);
      ctx.globalAlpha = f ? 0.92 : 0.62; circ(ctx, s.gX, s.gY, s.gR, gr, true);
      ctx.globalAlpha = 0.86; ctx.strokeStyle = pal[f ? C_ORG : C_AQA]; ctx.lineWidth = f ? 1.5 : 1.1; ctx.stroke(); ctx.globalAlpha = 1;
      if (f) {
        const c = inp.camera, b = makeProjector(c.yawRad, c.pitchRad, c.distance * 1.18, s.gX, s.gY, M.min(vw, vh) * 0.72, c.fov);
        ctx.save(); ctx.beginPath(); ctx.arc(s.gX, s.gY, s.gR, 0, PI2); ctx.clip();
        for (const poly of CONTS) {
          let vis = 0; ctx.beginPath();
          poly.forEach((pt, i) => {
            pv(b, pt, TA); let px = TA[0], py = TA[1];
            if (TA[2] >= 0) vis += 1;
            else { const dx = px - s.gX, dy = py - s.gY, d = M.hypot(dx, dy) || 1; px = s.gX + (dx / d) * s.gR; py = s.gY + (dy / d) * s.gR; }
            if (i === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
          });
          ctx.closePath();
          if (vis >= 2) { ctx.fillStyle = pal[C_LND]; ctx.globalAlpha = 0.92; ctx.fill(); ctx.strokeStyle = pal[C_CST]; ctx.lineWidth = 1.1; ctx.globalAlpha = 0.88; ctx.stroke(); }
        }
        ctx.restore(); ctx.globalAlpha = 1;
      }
    }
    s.qd.sort((a, b) => a[8] - b[8]);
    for (const q of s.qd) {
      ctx.beginPath(); ctx.moveTo(q[0], q[1]); ctx.lineTo(q[2], q[3]); ctx.lineTo(q[4], q[5]); ctx.lineTo(q[6], q[7]); ctx.closePath();
      if (q[10] > 0) { ctx.globalAlpha = q[10]; ctx.fillStyle = pal[q[9]]; ctx.fill(); }
      if (q[12] > 0) { ctx.globalAlpha = q[12]; ctx.strokeStyle = pal[q[11]]; ctx.lineWidth = 0.8; ctx.stroke(); }
    }
    s.ln.sort((a, b) => a[4] - b[4]); let bk = -1;
    for (const l of s.ln) {
      if (l[7] < 0.08) continue;
      const ab = M.round(l[7] * 8), wb = M.round(l[6] * 2), k = (l[5] << 8) | (wb << 4) | ab;
      if (k !== bk) { if (bk !== -1) ctx.stroke(); bk = k; ctx.globalAlpha = ab / 8; ctx.strokeStyle = pal[l[5]]; ctx.lineWidth = wb / 2; ctx.beginPath(); }
      ctx.moveTo(l[0], l[1]); ctx.lineTo(l[2], l[3]);
    }
    if (bk !== -1) ctx.stroke();
    s.pt.sort((a, b) => a[2] - b[2]);
    for (const p of s.pt) {
      if (p[6] > 0) { ctx.globalAlpha = p[5] * 0.28; circ(ctx, p[0], p[1], M.max(2.2, p[3] * 2.6), pal[p[4]], true); }
      ctx.globalAlpha = p[5]; circ(ctx, p[0], p[1], M.max(1.2, p[3]), pal[p[4]], true);
    }
    ctx.globalAlpha = 1; ctx.font = "600 9.5px ui-monospace, monospace"; ctx.textBaseline = "middle";
    for (const l of s.lb) {
      if (l[6] === 1) { ctx.fillStyle = pal[C_WEL]; ctx.globalAlpha = 0.72; ctx.fillRect(l[0] - 3, l[1] - 6, ctx.measureText(l[3]).width + 6, 12); ctx.globalAlpha = 1; }
      tx(ctx, l[3], l[0], l[1], pal[l[4]], l[5]);
    }
    if (vw >= 520) {
      s.rel.forEach(([rx, ry, t0, t1, cl], i) => {
        const bx = i === 0 ? 16 : vw - 128, by = vh * 0.44 + i * 24;
        ctx.strokeStyle = pal[cl]; ctx.lineWidth = 1; ctx.globalAlpha = 0.76; ctx.beginPath(); ctx.moveTo(rx, ry); ctx.lineTo(i === 0 ? bx + 112 : bx, by); ctx.stroke();
        ctx.globalAlpha = 1; rr(ctx, bx, by - 14, 112, 28, pal[C_CRD], pal[cl]);
        tx(ctx, t0, bx + 6, by - 4, pal[cl], "left"); tx(ctx, t1, bx + 6, by + 7, pal[C_INK]);
      });
    }
  }

  private drawAscii(ctx: CanvasRenderingContext2D, s: Sc, vw: number, vh: number, pal: readonly string[], inp: RendererRenderInput): void {
    const cw = vw < 460 ? 6.2 : 6.8, ch = vw < 460 ? 10.6 : 11.4, cols = M.max(18, M.floor((vw - 12) / cw)), rows = M.max(12, M.floor((vh - 12) / ch)), tot = cols * rows;
    if (this.bM.length < tot) { this.bM = new Uint8Array(tot); this.cC = new Uint8Array(tot); this.cZ = new Float32Array(tot); this.cH = new Uint8Array(tot); }
    this.bM.fill(0, 0, tot); this.cC.fill(C_RUL, 0, tot); this.cZ.fill(-99, 0, tot); this.cH.fill(0, 0, tot);
    const ox = 6, oy = 6, sb = (px: number, py: number, z: number, col: number): void => {
      const sx = M.floor(((px - ox) / cw) * 2), sy = M.floor(((py - oy) / ch) * 4);
      if (sx < 0 || sy < 0 || sx >= cols * 2 || sy >= rows * 4) return;
      const i = (sy >> 2) * cols + (sx >> 1); this.bM[i] |= BRL[((sy & 3) << 1) | (sx & 1)];
      if (z >= this.cZ[i]) { this.cZ[i] = z; this.cC[i] = col; }
    };
    if (s.gR > 0) for (let gy = 0; gy < rows; gy += 1) for (let gx = 0; gx < cols; gx += 1) {
      const dx = (ox + (gx + 0.5) * cw - s.gX) / s.gR, dy = (oy + (gy + 0.5) * ch - s.gY) / s.gR, d2 = dx * dx + dy * dy;
      if (d2 <= 1) {
        const dz = M.sqrt(1 - d2), nd = M.max(0.18, -dx * 0.45 - dy * 0.45 + dz * 0.72), lim = d2 > 0.84, i = gy * cols + gx;
        this.cZ[i] = dz * 0.4 - 0.5; this.cC[i] = lim ? (s.gM === 2 ? C_ORG : C_AQA) : nd > 0.72 ? C_BLU : C_HI;
        this.cH[i] = RAMP.charCodeAt(clp(M.floor(nd * (lim ? 5.6 : 4.2)), 1, 5));
      }
    }
    for (const q of s.qd) {
      if (q[10] < 0.06) continue;
      const x0 = M.max(0, M.floor((M.min(q[0], q[2], q[4], q[6]) - ox) / cw)), x1 = M.min(cols - 1, M.floor((M.max(q[0], q[2], q[4], q[6]) - ox) / cw));
      const y0 = M.max(0, M.floor((M.min(q[1], q[3], q[5], q[7]) - oy) / ch)), y1 = M.min(rows - 1, M.floor((M.max(q[1], q[3], q[5], q[7]) - oy) / ch));
      const cd = RAMP.charCodeAt(clp(M.ceil(q[10] * 5.2), 1, 5));
      for (let gy = y0; gy <= y1; gy += 1) for (let gx = x0; gx <= x1; gx += 1) {
        const i = gy * cols + gx; if (q[8] > this.cZ[i] && ptInQ(ox + (gx + 0.5) * cw, oy + (gy + 0.5) * ch, q)) { this.cZ[i] = q[8]; this.cC[i] = q[9]; this.cH[i] = cd; }
      }
    }
    for (const l of s.ln) if (l[7] >= 0.16) { const st = clp(M.ceil(M.hypot(l[2] - l[0], l[3] - l[1]) / 3), 1, 48); for (let k = 0; k <= st; k += 1) sb(l[0] + (l[2] - l[0]) * (k / st), l[1] + (l[3] - l[1]) * (k / st), l[4], l[5]); }
    for (const p of s.pt) { sb(p[0], p[1], p[2] + 0.08, p[4]); if (p[3] > 2.4) { sb(p[0] + 2.2, p[1], p[2] + 0.08, p[4]); sb(p[0], p[1] + 2.2, p[2] + 0.08, p[4]); sb(p[0] + 2.2, p[1] + 2.2, p[2] + 0.08, p[4]); } }
    ctx.fillStyle = pal[C_WEL]; ctx.fillRect(0, 0, vw, vh); ctx.strokeStyle = pal[C_ORG]; ctx.lineWidth = 1; ctx.globalAlpha = 0.45; ctx.strokeRect(2.5, 2.5, vw - 5, vh - 5); ctx.globalAlpha = 1;
    ctx.font = "11px ui-monospace, Menlo, Consolas, monospace"; ctx.textAlign = "left"; ctx.textBaseline = "top";
    for (let gy = 0; gy < rows; gy += 1) {
      let rc = -1, rs = 0, buf = ""; const y = oy + gy * ch, fl = (): void => { if (buf && rc >= 0) tx(ctx, buf, ox + rs * cw, y, pal[rc]); buf = ""; };
      for (let gx = 0; gx < cols; gx += 1) {
        const i = gy * cols + gx, cc = this.cH[i] && !this.bM[i] ? this.cH[i] : this.bM[i] ? 0x2800 + this.bM[i] : 0;
        if (!cc) { if (buf) buf += " "; continue; }
        if (this.cC[i] !== rc) { fl(); rc = this.cC[i]; rs = gx; }
        buf += String.fromCharCode(cc);
      }
      fl();
    }
    if (inp.renderMode === "ascii") {
      ctx.font = "600 9.5px ui-monospace, monospace"; ctx.textBaseline = "middle";
      for (const l of s.lb) if (l[1] > 76 && l[1] < vh - 76 && l[0] > 10 && l[0] < vw - 10) tx(ctx, l[3], l[0], l[1], pal[l[4]], l[5]);
    }
  }

  private drawHuds(ctx: CanvasRenderingContext2D, s: Sc, w: number, pal: readonly string[], gl: readonly string[], ex: Rect[], inp: RendererRenderInput, fp: number): void {
    const sm = w < 540, c = inp.camera, f = inp.cl0To12, p = inp.cl13To16, x = inp.cl17To24, g = this.gov.snapshot(), fl = fp > 0.1 || f.frAnomalyFlag > 0;
    const [tl, tr, bl, br] = ex, rm = (inp.renderMode ?? "3d").toUpperCase();
    ctx.font = (sm ? "600 8.5px" : "600 9.5px") + " ui-monospace, monospace"; ctx.textBaseline = "top"; ctx.textAlign = "left";
    rr(ctx, tl[0], tl[1], tl[2] - tl[0], tl[3] - tl[1], gl[2], pal[C_HI]);
    tx(ctx, LCODE[inp.lensId] + " | " + (inp.fps ?? 60).toFixed(1) + " FPS", tl[0] + 7, tl[1] + 6, pal[C_ORG]);
    tx(ctx, "EP " + f.epoch + " Y" + c.yawRad.toFixed(1) + " P" + c.pitchRad.toFixed(1) + " Z" + c.distance.toFixed(1), tl[0] + 7, tl[1] + (sm ? 18 : 20), pal[C_INK]);
    const eqW = M.max(4, (tl[2] - tl[0] - 18) / 16);
    for (let i = 0; i < 16; i += 1) { const lv = 0.25 + 0.72 * M.abs(M.sin(inp.timeSec * 3.8 + i * 0.65)), bh = M.round(lv * (sm ? 16 : 22)); ctx.fillStyle = pal[lv > 0.8 ? C_ORG : lv > 0.55 ? C_GRN : C_AQA]; ctx.fillRect(tl[0] + 7 + i * eqW, tl[3] - 7 - bh, eqW - 1.5, bh); }
    rr(ctx, tr[0], tr[1], tr[2] - tr[0], tr[3] - tr[1], gl[2], pal[fl ? C_RED : C_HI]);
    const mk = "ML-KEM #" + p.cl16.mlkemHandshakesOk + " 1152B OK", fc = "FEC K=64/128 REC=" + p.cl16.fecBurstRecoveries;
    const ls: [string, number][] = fl
      ? [["ALERT " + (inp.faultKind || "BYZ").toUpperCase() + " CONTAINED", C_RED], ["RLN SLASH=" + x.cl22.rlnSybilsSlashed + " CLIP=OK", C_ORG], [mk, C_GRN], [fc, C_AQA]]
      : [["RX " + mk, C_GRN], ["FOLD 16-ARY d=5 |c|=1075", C_AQA], ["NTT Fp61 " + (x.cl18.lastNttUs || 184) + "us ZERO-DIFF", C_YLW], [fc, C_BLU]];
    for (let i = 0; i < (sm ? 3 : 4); i += 1) tx(ctx, ls[i][0], tr[0] + 7, tr[1] + 7 + i * (sm ? 14 : 15), pal[ls[i][1]]);
    rr(ctx, bl[0], bl[1], bl[2] - bl[0], bl[3] - bl[1], gl[2], pal[C_HI]);
    const sL = ["GPU", "SPSC", "KV", "L2"], sC = [C_GRN, C_BLU, C_AQA, fl ? C_RED : C_ORG], cw = (bl[2] - bl[0] - 18) / 2, ch = (bl[3] - bl[1] - 16) / 2;
    for (let i = 0; i < 4; i += 1) {
      const gx = bl[0] + 6 + (i % 2) * (cw + 6), gy = bl[1] + 6 + (i >> 1) * (ch + 4), d = this.spk[i];
      tx(ctx, sL[i], gx, gy, pal[C_MUT]); ctx.strokeStyle = pal[sC[i]]; ctx.lineWidth = 1.25; ctx.beginPath();
      for (let k = 0; k < d.length; k += 1) { const px = gx + 24 + (k / (d.length - 1)) * (cw - 26), py = gy + ch - 3 - d[k] * (ch - 7); if (k === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py); }
      ctx.stroke();
    }
    if (s.hX >= 0 && !sm) { ctx.strokeStyle = pal[fl ? C_RED : C_ORG]; ctx.lineWidth = 1.1; ctx.globalAlpha = 0.78; ctx.beginPath(); ctx.arc(s.hX, s.hY, 8, 0, PI2); ctx.stroke(); ctx.beginPath(); ctx.moveTo(s.hX, s.hY); ctx.lineTo(br[0], br[1] + 10); ctx.stroke(); ctx.globalAlpha = 1; }
    rr(ctx, br[0], br[1], br[2] - br[0], br[3] - br[1], gl[2], pal[fl ? C_RED : C_ORG]);
    tx(ctx, s.hT || LCODE[inp.lensId], br[0] + 7, br[1] + 6, pal[fl ? C_RED : C_ORG]);
    tx(ctx, s.hS || rm, br[0] + 7, br[1] + (sm ? 18 : 21), pal[C_INK]);
    tx(ctx, (this.getBackendStatus() === "webgpu_hw_ts" ? g.totalGpuUs.toFixed(1) + "us" : "~" + g.totalGpuUs.toFixed(0) + "us est") + " | " + g.agentCount + "ag | " + rm, br[0] + 7, br[1] + (sm ? 31 : 36), pal[C_MUT]);
    if (!sm && s.aj >= 0) {
      const cy = this.ch * 0.5, dl = (gx: number, fr: number, v: string, lb: string, cl: number): void => {
        ctx.textBaseline = "middle"; ctx.globalAlpha = 0.9; circ(ctx, gx, cy, 42, pal[C_CRD], true);
        ctx.globalAlpha = 1; ctx.lineWidth = 5; circ(ctx, gx, cy, 35, pal[C_RUL], false, PI * 0.75, PI * 2.25);
        circ(ctx, gx, cy, 35, pal[cl], false, PI * 0.75, PI * (0.75 + 1.5 * fr));
        tx(ctx, v, gx, cy - 5, pal[C_INK], "center"); tx(ctx, lb, gx, cy + 9, pal[C_MUT]);
      };
      const fr = clp(s.aj / 1664); dl(60, fr, String(s.aj), "AJTAI", fr > 0.85 ? C_RED : fr > 0.65 ? C_YLW : C_GRN); dl(w - 60, 0.92, "2^-102", "SOUND", C_AQA);
    }
  }
  public destroy(): void { this.dead = true; this.dropGpu("destroyed"); this.c2 = null; }
}