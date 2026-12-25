import { makeProjector, mat4Invert, mat4LookAt, mat4Mul, mat4PerspectiveWebGpu, projectPoint, type OrbitCameraState, type ProjBasis } from "./camera_math.js";
import type { FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import type { LensId } from "./lenses.js";
import { MAX_OVERLAY_PRIMITIVES, OverlayBatchBuilder } from "./overlay_builder.js";
import type { TelemetryFrame } from "./sab_cl0_cl12_reader.js";
import type { Cl13ToCl16Snapshot } from "./sab_cl13_cl16_reader.js";
import type { Cl17ToCl24Snapshot } from "./sab_cl17_cl24_reader.js";
import type { DeviceSafetyCaps } from "./safety_controls.js";
import { PASS_BUDGETS_US, PASS_COUNT, TimestampGovernor, type GovernorSnapshot } from "./timestamp_governor.js";
import type { CockpitTheme, GpuBufferLike, GpuCanvasContextLike, GpuDeviceLike, GpuNavigatorEntryLike, RenderViewportMode } from "./webgpu_types.js";

export type RendererBackendStatus = "webgpu_hw_ts" | "webgpu_ts_pending" | "fallback_2d" | "headless";
export type StudioTheme = "studio-dark" | "studio-light" | "gruvbox";
export type FaultKind = "" | "lora" | "sybil" | "mtu" | "thermal";
export interface RendererRenderInput {
  readonly lensId: LensId; readonly theme: CockpitTheme | StudioTheme; readonly camera: OrbitCameraState;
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
type R4 = [number, number, number, number];
type V3 = [number, number, number];
type N8 = [number, number, number, number, number, number, number, number];
type Q14 = [...N8, number, number, number, number, number, number];
type LB = [number, number, number, string, number, CanvasTextAlign, number];
type Sc = { l: N8[]; q: Q14[]; p: number[][]; t: LB[]; gR: number; gX: number; gY: number; gM: number; aj: number; sy: number; rx: number; ry: number; hx: number; hy: number; ht: string; hs: string; rl: [number, number, string, string, number][]; };
const M = Math, PI = M.PI, T = PI * 2, P = projectPoint, mn = M.min, mx = M.max, sn = M.sin, cs = M.cos, flr = M.floor, rnd = M.round, hyp = M.hypot;
const cl = (v: number, a = 0, b = 1): number => (Number.isFinite(v) ? mx(a, mn(b, v)) : a);
const rd = (d: number): number => (d * PI) / 180;
const nTh = (t: CockpitTheme | StudioTheme): StudioTheme => (t === "studio-light" || t === "neo-paper" ? "studio-light" : t === "gruvbox" || (t as string) === "warm-charcoal" ? "gruvbox" : "studio-dark");
const PL: Record<StudioTheme, string[]> = {
  "studio-dark": "#ECEEF2|#8C919F|#1A1D24|#22252E|#050608|#DFA44E|#5A93F8|#353D4E|#DFA44E|#39B578|#E0524B|#13151A|#090A0D|#2B5443|#131F32|#404A60".split("|"),
  "studio-light": "#14161B|#5C6270|#DFE2EA|#C8CDD8|#14161B|#B47114|#2563EB|#8E9BB2|#B47114|#1E8E5A|#C93B2B|#FFFFFF|#ECEEF2|#7BA693|#BDD0E8|#7F8A9E".split("|"),
  gruvbox: "#E7E2D5|#9E988D|#2B2E30|#34373A|#0B0D0E|#DFA44E|#789EC4|#484B4E|#E89248|#66B07B|#E0524B|#242628|#151718|#465B4B|#1F2D33|#5C5E5C".split("|"),
};
const PP: [number, number, string][] = [[38,-122,"SFO"],[41,-74,"NYC"],[52,0,"LON"],[50,9,"FRA"],[36,140,"TYO"],[1,104,"SIN"],[-34,151,"SYD"],[-24,-47,"GRU"],[-26,28,"JNB"],[19,73,"BOM"],[38,127,"ICN"],[52,5,"AMS"],[47,9,"ZRH"],[44,-79,"YYZ"],[39,-78,"IAD"],[30,31,"CAI"]];
const LC = "L1 POINCARE|L2 EARTH|L3 LATTICE|L4 SAB-5.1M|L5 CHAOS-8CH".split("|");
const CL = "GPU us|LoRA L2|RLN Slash|TfT Cred|FEC Rec|KV Fill|NTT us|Jitter".split("|");
const AL = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const CE = "q3r7rEpIlLiIgHcHeFcEaFXHZFbCfBk9n7o5 oNrLuJvOtRrQ YIXKWLUMSOOOJLDJCJGIOISHWH gTiTkTlUmVnVpVrYraoZmYkZiZhYhXjWiVgT gTgWfXeZbaYbYdVcQbLaJYJXOWSWVWWTYRbReS rasgsmrsqxovlrhphoeobnbmXmVlXkZkbjZhXhbfceYbdagaiZjana QqQsNtLuItHsJqInNnPp WkUlSmTl SmRnSnTm WoUoTnUmVn eqgrhsisirgq";
const BR = [1, 8, 2, 16, 4, 32, 64, 128], RM = " ·░▒▓█", CC = [9, 8, 10, 6, 7, 5, 9, 1];
const A = [0, 0, 0, 1], B = [0, 0, 0, 1], C = [0, 0, 0, 1], D = [0, 0, 0, 1];
const ll = (la: number, lo: number, r = 1): V3 => { const a = rd(la), o = rd(lo), c = cs(a) * r; return [c * sn(o), sn(a) * r, c * cs(o)]; };
const CT: V3[][] = CE.split(" ").map((s) => {
  const o: V3[] = [], n = s.length >> 1;
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n, a = ll((AL.indexOf(s[i * 2]) - 30) * 3, (AL.indexOf(s[i * 2 + 1]) - 30) * 6, 1.004), b = ll((AL.indexOf(s[j * 2]) - 30) * 3, (AL.indexOf(s[j * 2 + 1]) - 30) * 6, 1.004);
    o.push(a);
    const ml = hyp(a[0] + b[0], a[1] + b[1], a[2] + b[2]) || 1;
    if (hyp(a[0] - b[0], a[1] - b[1], a[2] - b[2]) > 0.16) o.push([((a[0] + b[0]) / ml) * 1.004, ((a[1] + b[1]) / ml) * 1.004, ((a[2] + b[2]) / ml) * 1.004]);
  }
  return o;
});
const pv = (b: ProjBasis, p: V3, o: number[]) => P(b, p[0], p[1], p[2], o);
const aq = (s: Sc, co: number, fa: number, sc: number, sa: number, zb = 0, lw = 0.85) => s.q.push([A[0], A[1], B[0], B[1], C[0], C[1], D[0], D[1], (A[2] + B[2] + C[2] + D[2]) * 0.25 + zb, co, fa, sc, sa, lw]);
const pq = (s: Sc, b: ProjBasis, p0: V3, p1: V3, p2: V3, p3: V3, co: number, fa: number, sc = 15, sa = 0.72, zb = 0, lw = 0.85) => { pv(b, p0, A); pv(b, p1, B); pv(b, p2, C); pv(b, p3, D); aq(s, co, fa, sc, sa, zb, lw); };
const ln = (s: Sc, a: number[], b: number[], co: number, w: number, al: number, z?: number) => s.l.push([a[0], a[1], b[0], b[1], z ?? (a[2] + b[2]) * 0.5, co, w, al]);
const l3 = (s: Sc, b: ProjBasis, p0: V3, p1: V3, co: number, w: number, al: number, z?: number) => { pv(b, p0, A); pv(b, p1, B); ln(s, A, B, co, w, al, z); };
const crv = (s: Sc, b: ProjBasis, fn: (u: number) => V3, n: number, co: number, w: number, al: (z: number) => number, z0?: number) => {
  for (let k = 0, lx = 0, ly = 0; k <= n; k++) { pv(b, fn(k / n), A); if (k) s.l.push([lx, ly, A[0], A[1], z0 ?? A[2], co, w, al(A[2])]); lx = A[0]; ly = A[1]; }
};
const nv = (c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, f: string, k: string, r = 5, al = 0.88) => {
  c.save(); c.globalAlpha = al; c.beginPath(); c.roundRect(x, y, w, h, mn(r, w * 0.5, h * 0.5));
  c.fillStyle = f; c.fill(); c.globalAlpha = 1; c.strokeStyle = k; c.lineWidth = 1; c.stroke(); c.restore();
};
const ar = (c: CanvasRenderingContext2D, x: number, y: number, r: number, col: string, f: boolean, lw = 0, a0 = 0, a1 = T) => {
  c.beginPath(); c.arc(x, y, r, a0, a1);
  if (f) { c.fillStyle = col; c.fill(); } else { c.strokeStyle = col; if (lw) c.lineWidth = lw; c.stroke(); }
};
const tx = (c: CanvasRenderingContext2D, s: string, x: number, y: number, col: string, al?: CanvasTextAlign, mw?: number) => {
  if (al) c.textAlign = al; c.fillStyle = col; mw ? c.fillText(s, x, y, mw) : c.fillText(s, x, y);
};
const rg = (s: Sc, b: ProjBasis, r: number, y: number, x0: number, z0: number, n: number, co: number, w: number, al: number, tk = 0, ox = 0, oz = 0, rs = 1) => {
  const cx = cs(x0), sx = sn(x0), cz = cs(z0), sz = sn(z0);
  const tr = (a: number, q: number): V3 => { const u = cs(a) * q, v = sn(a) * q * rs, y1 = -v * sx; return [u * cz - y1 * sz + ox, u * sz + y1 * cx + y, v * cx + oz]; };
  for (let i = 0; i < n; i++) {
    pv(b, tr((i / n) * T, r), A); pv(b, tr(((i + 1) / n) * T, r), B);
    const z = (A[2] + B[2]) * 0.5; ln(s, A, B, co, w, cl(al * (0.65 + z * 0.35), 0.14, 1), z);
    if (tk && i % tk === 0) { pv(b, tr((i / n) * T, r * 1.07), C); ln(s, A, C, co, w * 0.85, al * 0.8, z); }
  }
};
const pT = (s: Sc, b: ProjBasis, fn: (u: number) => V3, u0: number, n: number, dt: number, sz: number, c0: number, c1: number) => {
  for (let k = 0; k < n; k++) { pv(b, fn(mx(0, u0 - k * dt)), A); if (A[2] >= -0.25) s.p.push([A[0], A[1], A[2] + 0.04, sz * (1 - k * 0.1) * A[3], k ? c1 : c0, 1 - k / (n + 1), k ? 0 : 1]); }
};
const iQ = (px: number, py: number, q: Q14) => {
  const c = (ax: number, ay: number, bx: number, by: number) => (bx - ax) * (py - ay) - (by - ay) * (px - ax);
  const s0 = c(q[0], q[1], q[2], q[3]), s1 = c(q[2], q[3], q[4], q[5]), s2 = c(q[4], q[5], q[6], q[7]), s3 = c(q[6], q[7], q[0], q[1]);
  return (s0 >= 0 && s1 >= 0 && s2 >= 0 && s3 >= 0) || (s0 <= 0 && s1 <= 0 && s2 <= 0 && s3 <= 0);
};
const sd = (h: string, k: number) => "rgb(" + [1, 3, 5].map((o) => cl(rnd(parseInt(h.slice(o, o + 2), 16) * k), 0, 255)).join(",") + ")";
const MF = " ui-monospace, monospace", ln2 = (k: CanvasRenderingContext2D, x0: number, y0: number, x1: number, y1: number, col: string, lw: number) => { k.strokeStyle = col; k.lineWidth = lw; k.beginPath(); k.moveTo(x0, y0); k.lineTo(x1, y1); k.stroke(); };

export class WebGpuCockpitRenderer {
  private cv: HTMLCanvasElement | null = null; private dv: GpuDeviceLike | null = null; private gc: GpuCanvasContextLike | null = null; private c2: CanvasRenderingContext2D | null = null;
  private gv = new TimestampGovernor(null); private uB: GpuBufferLike | null = null; private oB: GpuBufferLike | null = null;
  private gP: unknown = null; private oP: unknown = null; private gG: unknown = null; private oG: unknown = null;
  private readonly ob = new OverlayBatchBuilder();
  private readonly pM = new Float32Array(16); private readonly vM = new Float32Array(16); private readonly vp = new Float32Array(16); private readonly iv = new Float32Array(16); private readonly uD = new Float32Array(48);
  private readonly wf: number[][] = []; private readonly sp: number[][] = []; private readonly pn: R4[] = [];
  private bM = new Uint8Array(0); private cC = new Uint8Array(0); private cZ = new Float32Array(0); private cH = new Uint16Array(0);
  private cw = 640; private ch = 420; private dp = 1; private lr = ""; private dd = false; private tk = 0; private md: RendererBackendStatus;

  public constructor(private readonly hl = false, private readonly sB = "/shaders") {
    this.md = hl ? "headless" : "fallback_2d";
    for (let i = 0; i < 288; i++) { const sh = i < 24 ? 0.24 : i < 72 ? 0.45 : i < 144 ? 0.64 : i < 224 ? 0.8 : 0.93, y = 1 - (2 * (i + 0.5)) / 288, sr = M.sqrt(mx(0, 1 - y * y)), th = i * 2.3999632; this.pn.push([sr * cs(th) * sh, y * sh, sr * sn(th) * sh, sh]); }
    for (let r = 0; r < 8; r++) this.wf.push(Array.from({ length: 48 }, (_, k) => 0.26 + 0.14 * sn(k * 0.24 + r * 0.85) + (r ? 0 : 0.18)));
    for (let c = 0; c < 4; c++) this.sp.push(Array.from({ length: 36 }, (_, k) => 0.35 + 0.2 * sn(k * 0.3 + c * 1.4)));
  }
  public async init(canvas: HTMLCanvasElement | null): Promise<boolean> {
    if (this.hl || !canvas || typeof navigator === "undefined") { this.md = this.hl ? "headless" : "fallback_2d"; return false; }
    this.cv = canvas; this.c2 = canvas.getContext("2d", { willReadFrequently: true }); this.sz();
    if (typeof document !== "undefined") { const a = document.createElement("canvas"); a.width = a.height = 128; void this.gpu(a); }
    return true;
  }
  private sz(): void {
    const cv = this.cv; if (!cv) return;
    const rc = cv.getBoundingClientRect(); this.cw = mx(260, rnd(rc.width > 0 ? rc.width : cv.clientWidth || 640)); this.ch = mx(240, rnd(rc.height > 0 ? rc.height : cv.clientHeight || 420));
    this.dp = cl(typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1, 1, 2);
    const pw = rnd(this.cw * this.dp), ph = rnd(this.ch * this.dp);
    if (cv.width !== pw || cv.height !== ph) { cv.width = pw; cv.height = ph; }
  }
  private async gpu(aux: HTMLCanvasElement): Promise<boolean> {
    const g = (navigator as unknown as { readonly gpu?: GpuNavigatorEntryLike }).gpu; if (!g) return false;
    let dv: GpuDeviceLike | null = null, uB: GpuBufferLike | null = null, oB: GpuBufferLike | null = null;
    const fail = (): boolean => (uB?.destroy(), oB?.destroy(), dv && this.dv !== dv && dv.destroy(), false);
    try {
      const ad = await g.requestAdapter(); if (!ad || this.dd) return false;
      dv = await ad.requestDevice({ requiredFeatures: ad.features.has("timestamp-query") ? ["timestamp-query"] : [] });
      const dr = dv;
      if (this.dd || !dr.createShaderModule || !dr.createRenderPipeline || !dr.createBindGroupLayout || !dr.createPipelineLayout || !dr.createBindGroup || !dr.queue.writeBuffer) return fail();
      dr.addEventListener?.("uncapturederror", (e: Event) => (e.preventDefault(), !this.dd && this.dv === dr && this.drop("err")));
      void dr.lost?.then((i) => !this.dd && this.dv === dr && this.drop(i.reason || "lost"), () => undefined);
      const [wG, wO] = await Promise.all(["pass_02_globe_projection.wgsl", "pass_05_telemetry_overlays.wgsl"].map(async (n) => { try { const r = await fetch(this.sB + "/" + n); return r.ok ? await r.text() : null; } catch { return null; } }));
      if (!wG || !wO) return fail();
      const mG = dr.createShaderModule({ code: wG }), mO = dr.createShaderModule({ code: wO });
      for (const m of [mG, mO]) if (m.getCompilationInfo && (await m.getCompilationInfo()).messages.some((x) => x.type === "error")) return fail();
      if (this.dd) return fail();
      const fmt = g.getPreferredCanvasFormat?.() ?? "bgra8unorm", rc = aux.getContext("webgpu") as unknown as GpuCanvasContextLike | null; if (!rc) return fail();
      uB = dr.createBuffer({ size: 192, usage: 0x48 }); oB = dr.createBuffer({ size: MAX_OVERLAY_PRIMITIVES * 64, usage: 0x88 });
      const e0 = { binding: 0, visibility: 3, buffer: { type: "uniform" } }, lG = dr.createBindGroupLayout({ entries: [e0] }), lO = dr.createBindGroupLayout({ entries: [e0, { binding: 1, visibility: 3, buffer: { type: "read-only-storage" } }] });
      const cp = { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha", operation: "add" }, r0 = { binding: 0, resource: { buffer: uB } };
      const mk = (ly: unknown, md: unknown, vs: string, fs: string, bl?: unknown): unknown => dr.createRenderPipeline!({ layout: dr.createPipelineLayout!({ bindGroupLayouts: [ly] }), vertex: { module: md, entryPoint: vs }, fragment: { module: md, entryPoint: fs, targets: [{ format: fmt, ...(bl ? { blend: bl } : {}) }] }, primitive: { topology: "triangle-list" } });
      rc.configure({ device: dr, format: fmt, alphaMode: "opaque" });
      this.gP = mk(lG, mG, "vs_fullscreen", "fs_globe_projection"); this.oP = mk(lO, mO, "vs_overlay", "fs_overlay", { color: cp, alpha: { ...cp, srcFactor: "one" } });
      this.gG = dr.createBindGroup({ layout: lG, entries: [r0] }); this.oG = dr.createBindGroup({ layout: lO, entries: [r0, { binding: 1, resource: { buffer: oB } }] });
      this.dv = dr; this.gc = rc; this.uB = uB; this.oB = oB; this.gv.destroy(); this.gv = new TimestampGovernor(dr); this.md = "webgpu_ts_pending"; return true;
    } catch { return fail(); }
  }
  private drop(r: string): void {
    this.lr = r; this.uB?.destroy(); this.oB?.destroy(); this.uB = this.oB = null;
    if (this.dv) { try { this.dv.destroy(); } catch { void 0; } this.dv = null; }
    this.gc = this.gP = this.oP = this.gG = this.oG = null; this.gv.destroy(); this.gv = new TimestampGovernor(null); this.md = "fallback_2d";
  }
  public getGovernor(): TimestampGovernor { return this.gv; }
  public getFallbackReason(): string { return this.lr; }
  public getBackendStatus(): RendererBackendStatus {
    if (this.md === "webgpu_ts_pending" && this.gv.snapshot().hardwareTimestampsActive) this.md = "webgpu_hw_ts";
    return this.md;
  }
  public renderFrame(inp: RendererRenderInput): CockpitRenderFrameResult {
    if (this.hl || !this.cv) return { rendered: false, backend: this.md, governor: this.gv.snapshot() };
    const fp = cl(inp.faultPulse ?? 0), gs = this.gv.snapshot();
    if (!inp.paused && ++this.tk % 3 === 0) {
      const f = inp.cl0To12, p = inp.cl13To16, an = f.frAnomalyFlag > 0 || fp > 0.12, fk = inp.faultKind;
      for (let r = 0; r < 8; r++) { const pk = an && (!r || (fk === "lora" && r === 1) || (fk === "sybil" && r === 2) || (fk === "mtu" && r === 4)); this.wf[r].pop(); this.wf[r].unshift(cl(0.24 + (r ? r * 0.02 : 0.22) + 0.14 * sn(inp.timeSec * (2.6 + r * 0.35) + r * 1.1) + (pk ? 0.56 + 0.2 * fp : 0), 0.08, 0.99)); }
      [gs.totalGpuUs / 320 + (an ? 0.25 : 0), 0.18 + ((f.spscWriteHead - f.spscReadTail) >>> 0) / 512 + 0.08 * sn(inp.timeSec * 2.1), p.cl15.allocatedKvBlocks / mx(1, p.cl15.totalKvBlocks) + 0.12 * sn(inp.timeSec * 1.3), 0.42 + (an ? 0.48 : 0.1 * cs(inp.timeSec * 3.1))].forEach((v, i) => { this.sp[i].shift(); this.sp[i].push(cl(v, 0.06, 1)); });
    }
    if (this.dv && this.gc && this.gP && this.oP) try { this.gStep(inp); } catch { this.drop("exc"); }
    if (!this.gv.isHardwareEnabled()) this.gv.ingestSyntheticPassUs(PASS_BUDGETS_US.slice(0, PASS_COUNT).map((v, i) => v * (i === 2 ? 0.42 + 0.48 * cl(this.gv.currentAgentCount() / 16384) : 0.68 + fp * 0.22)));
    this.sz(); if (!this.c2) this.c2 = this.cv.getContext("2d", { willReadFrequently: true }); if (this.c2) this.paint(this.c2, inp, fp);
    return { rendered: true, backend: this.getBackendStatus(), governor: this.gv.snapshot() };
  }
  private gStep(inp: RendererRenderInput): void {
    const { dv, gc, uB, oB } = this; if (!dv || !gc || !uB || !oB || !dv.queue.writeBuffer) return;
    const c = inp.camera, y = Number.isFinite(c.yawRad) ? c.yawRad : 0.45, p = Number.isFinite(c.pitchRad) ? c.pitchRad : 0.34, ds = Number.isFinite(c.distance) ? c.distance : 2.75, ex = sn(y) * cs(p) * ds, ey = sn(p) * ds, ez = cs(y) * cs(p) * ds;
    mat4PerspectiveWebGpu(this.pM, 0.82, this.cw / mx(1, this.ch), 0.1, 40); mat4LookAt(this.vM, ex, ey, ez, 0, 0, 0); mat4Mul(this.vp, this.pM, this.vM); mat4Invert(this.iv, this.vp);
    this.uD.set(this.vp, 0); this.uD.set(this.iv, 16); this.uD.set([ex, ey, ez, inp.lensId === 1 ? 0.85 : c.projBlend, this.cw, this.ch, inp.timeSec, this.dp, inp.pointerXNorm, inp.pointerYNorm, inp.lensId, inp.pointerActive ? 1 : 0, this.gv.currentAgentCount(), 0, 0, 0], 32);
    dv.queue.writeBuffer(uB, 0, this.uD); this.ob.buildForLens(inp.lensId, inp.cl0To12); if (this.ob.count > 0) dv.queue.writeBuffer(oB, 0, this.ob.data);
    const enc = dv.createCommandEncoder(), ts = this.gv.timestampWritesForPass(0), hx = PL[nTh(inp.theme)][12], ch = (o: number) => parseInt(hx.slice(o, o + 2), 16) / 255, bg = { r: ch(1), g: ch(3), b: ch(5), a: 1 }, ca = [{ view: gc.getCurrentTexture().createView(), clearValue: bg, loadOp: "clear" as const, storeOp: "store" as const }];
    const ps = enc.beginRenderPass(ts ? { colorAttachments: ca, timestampWrites: ts } : { colorAttachments: ca });
    ps.setPipeline?.(this.gP); ps.setBindGroup?.(0, this.gG); ps.draw(3, 1, 0, 0); if (this.ob.count > 0) ps.setPipeline?.(this.oP), ps.setBindGroup?.(0, this.oG), ps.draw(6, this.ob.count, 0, 0);
    ps.end(); this.gv.encodeResolve(enc); dv.queue.submit([enc.finish()]); this.gv.scheduleReadbackNMinus2();
  }
  private paint(k: CanvasRenderingContext2D, inp: RendererRenderInput, fp: number): void {
    const w = this.cw, h = this.ch, pal = PL[nTh(inp.theme)], m = inp.renderMode ?? "3d";
    const mid = rnd(w * cl(inp.splitRatio ?? 0.5, 0.15, 0.85)), sm = w < 540, lw = sm ? mn(168, w * 0.44) : 206, rw = sm ? mn(176, w * 0.46) : 230;
    const ex: R4[] = [[8, 8, 12 + lw, sm ? 62 : 74], [w - rw - 12, 8, w - 8, sm ? 64 : 78], [8, h - (sm ? 66 : 78), 12 + lw, h - 8], [w - rw - 12, h - (sm ? 56 : 64), w - 8, h - 8]];
    const sc = this.scene(inp, w, h, fp, ex, mid); k.save(); k.scale(this.dp, this.dp);
    const cel = (cm: number): void => {
      const bg = k.createRadialGradient(w * 0.5, h * 0.46, mn(w, h) * 0.08, w * 0.5, h * 0.5, mx(w, h) * 0.72);
      bg.addColorStop(0, pal[11]); bg.addColorStop(1, pal[12]); k.fillStyle = bg; k.fillRect(0, 0, w, h); this.d3(k, sc, w, h, pal, inp, cm, ex);
    };
    if (m === "split") {
      k.save(); k.beginPath(); k.rect(0, 0, mid, h); k.clip(); cel(mid); k.restore();
      k.save(); k.beginPath(); k.rect(mid, 0, w - mid, h); k.clip(); this.dA(k, sc, w, h, pal, inp); k.restore();
      k.fillStyle = pal[5]; k.fillRect(mid - 0.5, 0, 1, h); k.font = "600 9.5px" + MF; k.textAlign = "center"; k.textBaseline = "middle";
      const lbl = "OPT ◄ | ► ASCII", pw = k.measureText(lbl).width + 18;
      nv(k, mid - pw * 0.5, 9, pw, 20, pal[11], pal[3], 10); tx(k, lbl, mid, 19, pal[0]);
      nv(k, mid - 23, h * 0.5 - 11, 46, 22, pal[11], pal[5], 11); tx(k, "◄ | ►", mid, h * 0.5, pal[5]);
    } else if (m === "ascii") this.dA(k, sc, w, h, pal, inp); else cel(-1);
    this.dH(k, sc, w, pal, ex, inp, fp); k.restore();
  }

  private scene(inp: RendererRenderInput, vw: number, vh: number, fp: number, ex: R4[], mid: number): Sc {
    const s: Sc = { l: [], q: [], p: [], t: [], gR: 0, gX: 0, gY: 0, gM: 0, aj: -1, sy: 0, rx: 0, ry: 0, hx: -1, hy: -1, ht: "", hs: "", rl: [] };
    const cx = vw * 0.5, id = inp.lensId, cy = vh * [0.51, 0.5, 0.55, 0.56, 0.55][id], c = inp.camera, sc = mn(vw, vh) * [0.76, 0.71, 0.74, 0.78, 0.8][id];
    const b = makeProjector(c.yawRad, c.pitchRad, c.distance * [1.16, 1.18, 1.1, 1.28, 1.1][id], cx, cy, sc, c.fov), t = inp.paused ? 0 : inp.timeSec;
    const fy = [-1.1, -1.16, -0.82, -0.6, -0.64][id], fr = [1.45, 1.5, 1.48, 1.55, 1.48][id], f0 = inp.cl0To12, p13 = inp.cl13To16, x17 = inp.cl17To24, fl = f0.frAnomalyFlag > 0 || fp > 0.1;
    const sh = (x: number, y: number, ht: string, hs: string): void => { s.hx = x; s.hy = y; s.ht = ht; s.hs = hs; };
    const sd0 = (y: number, r1: number, r2: number): void => { s.sy = y; s.rx = r1; s.ry = r2; };
    for (let i = -3; i <= 3; i++) { const q = (i / 3) * fr, co = i ? 2 : 3, w = i ? 0.7 : 1.1, al = i ? 0.28 : 0.36; l3(s, b, [q, fy, -fr], [q, fy, fr], co, w, al, -1.8); l3(s, b, [-fr, fy, q], [fr, fy, q], co, w, al, -1.8); }
    rg(s, b, fr * 0.58, fy, 0, 0, 28, 2, 0.9, 0.32, 4); rg(s, b, fr * 0.92, fy, 0, 0, 36, 3, 1.1, 0.32, 4);
    if (id < 2) {
      s.gX = cx; s.gY = cy; s.gR = sc * (b.fov / mx(0.8, b.dist)); s.gM = id + 1; sd0(cy + s.gR * 1.12, s.gR * 0.85, s.gR * 0.14);
      for (let k = -2; k <= 2; k++) { const e = rd(k * (id ? 30 : 28)), rr = id ? 1 : 1.01; rg(s, b, cs(e) * rr, sn(e) * rr, 0, 0, 32, k ? 15 : 6, k ? 0.65 : 1.6, k ? 0.18 : 0.6, k ? 0 : 4); }
      for (let m = 0; m < 6; m++) rg(s, b, id ? 1 : 1.01, 0, PI * 0.5, rd(m * 30), 32, m % 3 ? 15 : 6, m % 3 ? 0.65 : 1.4, 0.2);
      if (!id) {
        const px = inp.pointerXNorm * vw, py = inp.pointerYNorm * vh; let bD = 9999, bI = -1, bX = 0, bY = 0, bS = 0;
        for (let i = 0; i < 288; i++) {
          const n = this.pn[i], dr = t * (i < 24 ? 0.16 : i < 144 ? -0.06 : 0.03), cd = cs(dr), sn0 = sn(dr);
          P(b, n[0] * cd + n[2] * sn0, n[1], -n[0] * sn0 + n[2] * cd, A);
          const df = cl(0.62 + A[2] * 0.45, 0.25, 1), al = fl && i % 23 === 0;
          s.p.push([A[0], A[1], A[2], (i < 24 ? 4.4 : i < 72 ? 3 : 2.1) * A[3] * (0.7 + 0.45 * df), al ? 10 : i < 24 ? 8 : i % 7 === 0 ? 5 : i % 5 === 0 ? 9 : i % 3 === 0 ? 6 : 7, df, i < 24 || al ? 1 : 0]);
          if (i === 7 || i === 14) s.rl.push([A[0], A[1], i === 7 ? "RELAY-07" : "RELAY-14", "|z|=" + n[3].toFixed(2) + (i === 7 ? " 3-HOP" : " ML-KEM"), i === 7 ? 8 : 6]);
          if (inp.pointerActive && A[2] > -0.45) { const d = hyp(A[0] - px, A[1] - py); if (d < bD) { bD = d; bI = i; bX = A[0]; bY = A[1]; bS = n[3]; } }
        }
        for (let i = 0; i < 24; i++) {
          const na = this.pn[(i * 5) % 288], nb = this.pn[(i * 11 + 37) % 288], o = i % 3 === 0;
          const bf = (u: number): V3 => { const q = 1 - u, h = (k: number) => q * q * na[k] + 0.44 * q * u * (na[k] + nb[k]) + u * u * nb[k]; return [h(0), h(1), h(2)]; };
          crv(s, b, bf, 10, o ? 8 : i % 2 ? 15 : 6, o ? 1.8 : 0.85, () => (o ? 0.82 : 0.28));
          if (o) pT(s, b, bf, ((t * 0.36 + i * 0.13) % 1 + 1) % 1, 6, 0.025, 4.2, 5, 8);
        }
        if (bI >= 0 && bD < 56) sh(bX, bY, "NODE #" + bI + " |z|=" + bS.toFixed(3), "hop=" + ((bI % 3) + 1) + " lat=" + (118 + (bI % 19) * 11) + "us");
        else { pv(b, [this.pn[7][0], this.pn[7][1], this.pn[7][2]], A); sh(A[0], A[1], "RELAY-07 |z|=0.240", "SPHINX 3-HOP ACTIVE"); }
      } else {
        for (let g = 0; g < 2; g++) {
          const r = 1.2 + g * 0.14, x0 = PI * 0.5 - (g ? -0.56 : 0.42), tz = 0.18 * g;
          rg(s, b, r, 0, x0, tz, 40, g ? 6 : 15, 1.35, 0.58, 4);
          const sp = (a: number): V3 => { const u = cs(a) * r, v = sn(a) * r, y1 = -v * sn(x0); return [u * cs(tz) - y1 * sn(tz), u * sn(tz) + y1 * cs(tz), v * cs(x0)]; };
          for (let st = 0; st < 3; st++) pT(s, b, sp, t * (g ? -0.44 : 0.55) + (st * T) / 3, 4, 0.06, 4.4, g ? 5 : 8, 9);
        }
        const px = PP.map((p) => ll(p[0], p[1], 1.014)), vis: [number, number, number, string][] = [];
        for (let i = 0; i < 16; i++) { pv(b, px[i], A); if (A[2] >= 0) s.p.push([A[0], A[1], A[2] + 0.03, 4.6 * A[3], i % 4 ? 5 : 8, 1, 1]), vis.push([A[0], A[1], A[2], PP[i][2]]); }
        vis.sort((a, d) => d[2] - a[2]); const pl: R4[] = [...ex];
        for (const [lx, ly, lz, nm] of vis) for (const [ox, oy] of [[8, -6], [-36, -6], [-14, -18], [-14, 12]]) {
          const rc: R4 = [lx + ox - 3, ly + oy - 8, lx + ox + nm.length * 6.5 + 5, ly + oy + 8];
          if (rc[0] < 8 || rc[2] > vw - 8 || pl.some((r) => rc[0] < r[2] && rc[2] > r[0] && rc[1] < r[3] && rc[3] > r[1])) continue;
          pl.push(rc); s.t.push([lx + ox, ly + oy, lz + 0.04, nm, 0, "left", 1]); break;
        }
        for (let i = 0; i < 16; i++) {
          const a = px[i], d = px[(i * 5 + 3) % 16], f = i % 3 === 0, cc = f ? 8 : i % 2 ? 9 : 6;
          const gp = (u: number): V3 => { const m0 = a[0] * (1 - u) + d[0] * u, m1 = a[1] * (1 - u) + d[1] * u, m2 = a[2] * (1 - u) + d[2] * u, lf = (1.014 + sn(u * PI) * 0.34) / mx(0.01, hyp(m0, m1, m2)); return [m0 * lf, m1 * lf, m2 * lf]; };
          crv(s, b, gp, 12, cc, f ? 2.1 : 1.3, (z) => (z >= -0.2 ? 0.88 : 0.14)); pT(s, b, gp, ((t * 0.3 + i * 0.17) % 1 + 1) % 1, 4, 0.03, 4, 5, cc);
        }
        if (vis.length) sh(vis[0][0], vis[0][1], vis[0][3] + " PoP | K=64/128", "GF(256) 3-PATH RELAY");
      }
    } else if (id === 2) {
      P(b, 0, -0.82, 0, A); sd0(A[1] + 6, 1.04 * A[3] * b.sc, 0.3 * A[3] * b.sc);
      s.aj = mn(1664, 920 + rnd(sn(t * 1.1) * 260) + (fl ? 520 : 0));
      const tr = [[16, -0.7, 0.96, 9], [12, -0.34, 0.72, 7], [8, 0.02, 0.48, 6], [4, 0.38, 0.25, 5], [1, 0.78, 0, 8]];
      const tp: V3[][] = tr.map(([n, y, r]) => Array.from({ length: n }, (_, i) => { const a = (i / mx(1, n)) * T + 0.22; return [cs(a) * r, y, sn(a) * r]; }));
      const act = flr(t * 3.2) % 16;
      for (let l = 0; l < 4; l++) for (let i = 0, sr = tp[l], ds = tp[l + 1]; i < sr.length; i++) {
        const p0 = ds[flr((i * ds.length) / sr.length)], p1 = ds[flr((((i + 1) % sr.length) * ds.length) / sr.length)], h = !l && i === act;
        pq(s, b, sr[i], sr[(i + 1) % sr.length], p1, p0, h ? 8 : tr[l][3], 0.92, 15, 1, 0, 1.8);
        if (h || i % 2 === 0) { const u = ((t * 0.95 + i * 0.19 + l * 0.31) % 1 + 1) % 1; P(b, sr[i][0] * (1 - u) + p0[0] * u, sr[i][1] * (1 - u) + p0[1] * u, sr[i][2] * (1 - u) + p0[2] * u, A); s.p.push([A[0], A[1], A[2] + 0.06, (h ? 4.8 : 2.9) * A[3], h ? 5 : 11, 1, 1]); }
      }
      for (let l = 0; l < 5; l++) for (const q of tp[l]) { pv(b, q, A); s.p.push([A[0], A[1], A[2] + 0.04, (l === 4 ? 8.6 : l === 3 ? 4.8 : 3.2) * A[3], tr[l][3], 1, l >= 3 ? 1 : 0]); }
      for (let ti = 0; ti < 2; ti++) {
        const tf = (u: number, v: number): V3 => { const cu = cs(u + t * (ti ? -0.35 : 0.42)), su = sn(u + t * (ti ? -0.35 : 0.42)), q = (ti ? 0.92 : 1.06) + 0.15 * cs(v + t * 0.72), y = 0.15 * sn(v + t * 0.72), x = q * cu, z = q * su; return ti ? [x * 0.7 - y * 0.7, x * 0.7 + y * 0.7 - 0.06, z] : [x, y * 0.9 - z * 0.32 - 0.1, y * 0.32 + z * 0.9]; };
        for (let iu = 0; iu < 24; iu++) {
          const u0 = (iu / 24) * T, u1 = ((iu + 1) / 24) * T;
          for (let iv = 0; iv < 8; iv += 2) l3(s, b, tf(u0, (iv / 8) * T), tf(u1, (iv / 8) * T), ti ? 8 : 6, iv ? 0.9 : 1.8, 0.8);
          pv(b, tf(u0, t * 2 + iu * 0.5), A); s.p.push([A[0], A[1], A[2] + 0.03, 3.2 * A[3], ti ? 9 : 5, 1, 1]);
        }
      }
      const c18 = x17.cl18, sp = inp.renderMode === "split"; P(b, 0, 0.78, 0, A);
      sh(A[0], A[1], "AJTAI APEX | d=5", "NTT " + (c18.lastNttUs || 184) + "us SC " + (c18.lastSumcheckUs || 92) + "us");
      s.t.push([sp ? mn(A[0] - 12, mid - 36) : A[0], mx(sp ? 92 : 88, A[1] - (sp ? 20 : 24)), A[2] + 0.2, "16-ARY | 1,048,576 LEAVES", 0, sp ? "right" : "center", 2]);
    } else if (id === 3) {
      const yF = -0.58; P(b, 0, yF - 0.04, 0.06, A); sd0(A[1] + 10, 1.3 * A[3] * b.sc, 0.42 * A[3] * b.sc);
      const oks = [...Object.values(p13), ...Object.values(x17)].map((v) => v.valid);
      pq(s, b, [-1.26, yF, -0.78], [1.26, yF, -0.78], [1.26, yF, 0.9], [-1.26, yF, 0.9], 11, 1, 15, 1, -1.6, 2);
      let pkX = 0, pkY = 0, pkI = 0;
      for (let i = 0; i < 32; i++) {
        const ok = i < 5 ? f0.validBase : i < 9 ? f0.validCl5 : i < 13 ? f0.validCl9 : (oks[i - 13] ?? false), fi = (i === 3 || i === 24) && fl;
        const h = fi ? 0.94 : ok ? 0.24 + 0.42 * M.abs(sn(t * 2.1 + i * 0.61)) + (i >= 17 && i <= 24 ? 0.2 : 0) : 0.07;
        const bx = -0.94 + (i % 8) * 0.27, bz = -0.54 + (i >> 3) * 0.25;
        this.bx(s, b, bx, bz, 0.092, h, yF, fi ? 10 : !ok ? 2 : h > 0.66 ? 8 : h > 0.5 ? 5 : h > 0.34 ? 9 : 7, 1.45);
        if (fi || i % 7 === flr(t * 2) % 7) { l3(s, b, [bx, yF + h, bz], [bx, yF + h + 0.34, bz], 15, 2.2, 0.9, A[2] + 0.1); this.bx(s, b, bx, bz, 0.042, 0.084, yF + h + 0.34, fi ? 10 : 5, 1.6); if (fi || !pkI) { pkX = B[0]; pkY = B[1]; pkI = i; } }
      }
      const rx = -0.78, rz = 0.62, rr = 0.32; rg(s, b, rr, yF + 0.04, 0, 0, 28, 6, 2, 0.85, 0, rx, rz, 0.78);
      for (let k = 0; k < 16; k++) { const a = t * 1.15 + (k / 16) * T; this.bx(s, b, rx + cs(a) * rr, rz + sn(a) * rr * 0.78, 0.028, k % 8 ? 0.068 : 0.12, yF + 0.03, !k ? 8 : k === 8 ? 5 : k % 3 ? 9 : 6, 1.2); }
      P(b, rx, yF + 0.28, rz, A); s.t.push([A[0], A[1], 0.9, "SPSC " + ((f0.spscWriteHead - f0.spscReadTail) >>> 0) + "/4096", 0, "center", 1]);
      [f0.activePlane, f0.readyPlane, f0.writePlane].forEach((pi, q) => {
        const ox = -0.02 + q * 0.48, oz = 0.62, pw = 0.4, pt = (u: number, v: number): V3 => [ox + (u - 0.5) * pw, yF + 0.1 + 0.06 * sn(u * 6 + t * 2.6 + q * 1.8) * cs(v * 6 - t * 2), oz + (v - 0.5) * pw * 0.85];
        for (let gx = 0; gx < 5; gx++) for (let gz = 0; gz < 5; gz++) { const u0 = gx / 5, v0 = gz / 5; pq(s, b, pt(u0, v0), pt(u0 + 0.2, v0), pt(u0 + 0.2, v0 + 0.2), pt(u0, v0 + 0.2), [9, 7, 8][q], 0.9, 15, 0.85, 0.1, 1); }
        P(b, ox, yF + 0.28, oz, A); s.t.push([A[0], A[1], 0.9, ["READ", "READY", "WRITE"][q] + " P" + pi, 0, "center", 1]);
        if (q < 2) crv(s, b, (u) => [ox + 0.12 + 0.24 * u, yF + 0.18 + sn(u * PI) * 0.22, oz], 8, 8, 2.1, () => 0.92, 0.8);
      });
      for (let i = 0; i < 4; i++) { P(b, -1.34, yF + 0.18, -0.54 + i * 0.27, A); s.t.push([A[0], A[1], 0.4, "0x" + "048C"[i] + "00", 0, "right", 1]); }
      sh(pkX, pkY, "CL" + pkI + " WRITE BEAM", "5.1 MiB ZERO-COPY");
    } else {
      const y0 = -0.62, yC = y0 + 0.88, fk = inp.faultKind || "", fc = fk === "lora" ? 1 : fk === "sybil" ? 2 : fk === "mtu" ? 4 : 0, xP = -1.2 + (30 / 47) * 2.4, zP = 0.78 - fc * 0.22;
      P(b, 0, y0 - 0.04, 0, A); sd0(A[1] + 8, 1.25 * A[3] * b.sc, 0.36 * A[3] * b.sc);
      pq(s, b, [-1.25, yC, -0.82], [1.25, yC, -0.82], [1.25, yC, 0.82], [-1.25, yC, 0.82], 5, fl ? 0.26 : 0.14, 15, 0.85, 0.05, 1.8);
      P(b, 1.2, yC + 0.1, 0.65, A); s.t.push([A[0], A[1], 0.9, "Q8.24 CLIP CEILING (300 us)", 0, "right", 1]);
      for (let r = 7; r >= 0; r -= 1) {
        const z = 0.78 - r * 0.22, vs = this.wf[r], n = vs.length, col = r === fc && fl ? 10 : CC[r];
        const sk = (k: number): number => (fl && r === fc ? 0.62 * M.exp(-M.pow((k - 30) / 3.5, 2)) : 0);
        for (let k = 0; k < n - 1; k++) {
          const x0 = -1.2 + (k / (n - 1)) * 2.4, x1 = -1.2 + ((k + 1) / (n - 1)) * 2.4, h0 = y0 + cl(vs[k] + sk(k), 0.08, 1.1) * 1.04, h1 = y0 + cl(vs[k + 1] + sk(k + 1), 0.08, 1.1) * 1.04;
          pq(s, b, [x0, y0, z], [x1, y0, z], [x1, h1, z], [x0, h0, z], mx(h0, h1) >= yC - 0.02 ? 10 : col, mx(0.45, 0.88 - r * 0.06), 15, 0, z - 0.01, 0); ln(s, D, C, 15, r === fc || !r ? 2.1 : 1.35, 1, z + 0.01);
        }
        P(b, -1.24, y0 + 0.58, z, A); s.t.push([A[0], A[1], z + 0.05, CL[r], 0, "right", 1]);
      }
      if (fl) { rg(s, b, 0.16 + (1 - fp) * 0.6, yC + 0.02, 0, 0, 28, 10, 2.2, mx(0.4, fp), 0, xP, zP, 1); l3(s, b, [xP, y0, zP], [xP, yC + 0.28, zP], 10, 2.6, 1, zP + 0.3); s.p.push([B[0], B[1], zP + 0.35, 6.2 + sn(t * 14) * 1.4, 10, 1, 1]); sh(B[0], B[1], fk === "sybil" ? "ZK-RLN SLASH" : fk === "mtu" ? "FEC BURST REC" : fk === "thermal" ? "THERMAL CAP" : "L2 CLIP + RLN", "CONTAINED Q8.24"); }
      else { P(b, xP, y0 + this.wf[0][30] * 1.04, 0.78, A); sh(A[0], A[1], "CH0 GPU PASS", "WITHIN 300 us CAP"); }
    }
    return s;
  }

  private bx(s: Sc, b: ProjBasis, cx: number, cz: number, hw: number, h: number, y0: number, co: number, lw: number): void {
    const v: V3[] = []; for (let i = 0; i < 8; i++) { P(b, cx + (i & 1 ? hw : -hw), y0 + (i & 4 ? h : 0), cz + (i & 2 ? hw : -hw), A); v.push([A[0], A[1], A[2]]); }
    for (const [f, sh] of [["4576", 1], ["0154", 0.88], ["1375", 0.72], ["3267", 0.78], ["2046", 0.66]] as const) { const a = v[+f[0]], e = v[+f[1]], c = v[+f[2]], d = v[+f[3]]; s.q.push([a[0], a[1], e[0], e[1], c[0], c[1], d[0], d[1], (a[2] + e[2] + c[2] + d[2]) * 0.25, co, sh, 15, 0.55, lw * 0.55]); }
  }

  private d3(k: CanvasRenderingContext2D, s: Sc, vw: number, vh: number, pal: string[], inp: RendererRenderInput, mid: number, ex: R4[]): void {
    const lt = pal[12] === "#ECEEF2", cx0 = s.gR > 0 ? s.gX : vw * 0.5;
    if (s.rx > 0) k.save(), (k.globalAlpha = lt ? 0.08 : 0.3), (k.fillStyle = pal[4]), k.beginPath(), k.ellipse(cx0, s.sy, s.rx, s.ry, 0, 0, T), k.fill(), k.restore();
    if (s.gR > 0) {
      const f = s.gM === 2, cx = s.gX, cy = s.gY, R = s.gR, bs = f ? pal[14] : pal[7];
      const sg = k.createRadialGradient(cx - R * 0.34, cy - R * 0.34, R * 0.04, cx, cy, R);
      sg.addColorStop(0, lt ? pal[11] : sd(bs, 1.8)); sg.addColorStop(0.55, bs); sg.addColorStop(1, sd(bs, lt ? 0.8 : 0.4));
      k.save(); k.beginPath(); k.arc(cx, cy, R, 0, T); k.fillStyle = sg; k.fill(); k.clip();
      if (f) { const c = inp.camera, b = makeProjector(c.yawRad, c.pitchRad, c.distance * 1.18, cx, cy, mn(vw, vh) * 0.71, c.fov); for (const poly of CT) { let vis = 0; k.beginPath(); poly.forEach((pt, i) => { pv(b, pt, A); let px = A[0], py = A[1]; if (A[2] >= 0) vis++; else { const d = hyp(px - cx, py - cy) || 1; px = cx + ((px - cx) / d) * R; py = cy + ((py - cy) / d) * R; } i ? k.lineTo(px, py) : k.moveTo(px, py); }); k.closePath(); if (vis >= 2) (k.globalAlpha = lt ? 0.72 : 0.82), (k.fillStyle = pal[13]), k.fill(), (k.globalAlpha = 0.65), (k.strokeStyle = pal[15]), (k.lineWidth = 0.85), k.stroke(); } }
      const fg = k.createRadialGradient(cx, cy, R * 0.72, cx, cy, R); fg.addColorStop(0, "#0000"); fg.addColorStop(1, pal[6] + "38");
      k.globalAlpha = 1; k.fillStyle = fg; k.fillRect(cx - R, cy - R, R * 2, R * 2); k.restore(); ar(k, cx, cy, R, pal[f ? 6 : 15], false, 1.1);
    }
    s.q.sort((a, b) => a[8] - b[8]);
    for (const q of s.q) { k.beginPath(); k.moveTo(q[0], q[1]); k.lineTo(q[2], q[3]); k.lineTo(q[4], q[5]); k.lineTo(q[6], q[7]); k.closePath(); if (q[10] > 0) { const ce = q[10] >= 0.65 && q[12] >= 0.5; k.globalAlpha = ce ? 0.9 : q[10] * 0.82; k.fillStyle = ce && q[10] < 0.95 ? sd(pal[q[9]], q[10]) : pal[q[9]]; k.fill(); } if (q[12] > 0 && q[13] > 0) (k.globalAlpha = mn(0.75, q[12] * 0.75)), (k.strokeStyle = pal[q[11]]), (k.lineWidth = cl(q[13] * 0.65, 0.55, 1.1)), (k.lineJoin = "round"), k.stroke(); }
    s.l.sort((a, b) => a[4] - b[4]); let bk = -1;
    for (const l of s.l) { if (l[7] < 0.08) continue; const ab = rnd(l[7] * 8), wb = rnd(cl(l[6] * 0.65, 0.65, 1.25) * 4), ky = (l[5] << 8) | (wb << 4) | ab; if (ky !== bk) bk !== -1 && k.stroke(), (bk = ky), (k.globalAlpha = ab / 8), (k.strokeStyle = pal[l[5]]), (k.lineWidth = wb / 4), k.beginPath(); k.moveTo(l[0], l[1]), k.lineTo(l[2], l[3]); }
    bk !== -1 && k.stroke(), s.p.sort((a, b) => a[2] - b[2]);
    for (const p of s.p) { const r = mx(1.6, p[3] * 0.92); k.globalAlpha = p[5], ar(k, p[0], p[1], r, pal[p[4]], true), p[6] && ((k.globalAlpha = 0.65), ar(k, p[0], p[1], r + 1.4, pal[p[4]], false, 0.8)); }
    k.globalAlpha = 1, (k.font = "600 9.5px" + MF), (k.textBaseline = "middle");
    const pl: R4[] = [...ex];
    for (const l of s.t) { if (mid > 0 && l[5] === "left" && l[0] > mid - 46) continue; const tw = k.measureText(l[3]).width + 10, q = l[6] === 2, hh = q ? 18 : 14, px = mx(3, (44 - tw) * 0.5), r0 = l[5] === "right", c0 = l[5] === "center", bx = cl(l[0] - (r0 ? tw - 4 : c0 ? tw * 0.5 : 4), 6, vw - tw - 6); let by = -1; for (const d of [0, -17, 17, -34, 34]) { const y = l[1] + d - hh * 0.5, rc: R4 = [bx - px, y - 1.5, bx + tw + px, y + hh + 1.5]; if (y >= 6 && y + hh <= vh - 6 && !pl.some((r) => rc[0] < r[2] && rc[2] > r[0] && rc[1] < r[3] && rc[3] > r[1])) { by = y; pl.push(rc); break; } } if (by < 0) continue; l[6] && nv(k, bx, by, tw, hh, pal[11], pal[3], 3), tx(k, l[3], bx + (r0 ? tw - 5 : c0 ? tw * 0.5 : 5), by + hh * 0.5, pal[l[4]], l[5]); }
    vw >= 520 && s.rl.forEach(([rx, ry, t0, t1, c0], i) => { if (mid > 0 && i) return; const bx = i ? vw - 130 : 16, by = vh * 0.44 + i * 26; ln2(k, rx, ry, i ? bx : bx + 114, by, pal[15], 0.9), nv(k, bx, by - 15, 114, 30, pal[11], pal[3]), tx(k, t0, bx + 7, by - 5, pal[c0], "left", 100), tx(k, t1, bx + 7, by + 7, pal[0], "left", 100); });
  }

  private dA(k: CanvasRenderingContext2D, s: Sc, vw: number, vh: number, pal: string[], inp: RendererRenderInput): void {
    const cw = vw < 460 ? 6.2 : 6.8, ch = vw < 460 ? 10.6 : 11.4, cols = mx(18, flr((vw - 12) / cw)), rows = mx(12, flr((vh - 12) / ch)), tot = cols * rows, ox = 6, oy = 6;
    this.bM.length < tot && ((this.bM = new Uint8Array(tot)), (this.cC = new Uint8Array(tot)), (this.cZ = new Float32Array(tot)), (this.cH = new Uint16Array(tot)));
    this.bM.fill(0, 0, tot), this.cC.fill(3, 0, tot), this.cZ.fill(-99, 0, tot), this.cH.fill(0, 0, tot);
    const sb = (px: number, py: number, z: number, col: number): void => { const sx = flr(((px - ox) / cw) * 2), sy = flr(((py - oy) / ch) * 4); if (sx < 0 || sy < 0 || sx >= cols * 2 || sy >= rows * 4) return; const i = (sy >> 2) * cols + (sx >> 1); this.bM[i] |= BR[((sy & 3) << 1) | (sx & 1)], z >= this.cZ[i] && ((this.cZ[i] = z), (this.cC[i] = col)); };
    if (s.gR > 0) for (let gy = 0; gy < rows; gy++) for (let gx = 0; gx < cols; gx++) { const dx = (ox + (gx + 0.5) * cw - s.gX) / s.gR, dy = (oy + (gy + 0.5) * ch - s.gY) / s.gR, d2 = dx * dx + dy * dy; if (d2 <= 1) { const dz = M.sqrt(1 - d2), nd = mx(0.2, -dx * 0.45 - dy * 0.45 + dz * 0.72), lm = d2 > 0.84, i = gy * cols + gx; this.cZ[i] = dz * 0.4 - 0.5, (this.cC[i] = lm ? (s.gM === 2 ? 8 : 6) : nd > 0.72 ? 9 : 7), (this.cH[i] = RM.charCodeAt(cl(flr(nd * (lm ? 5.6 : 4.2)), 1, 5))); } }
    for (const q of s.q) if (q[10] >= 0.08) { const x0 = mx(0, flr((mn(q[0], q[2], q[4], q[6]) - ox) / cw)), x1 = mn(cols - 1, flr((mx(q[0], q[2], q[4], q[6]) - ox) / cw)), y0 = mx(0, flr((mn(q[1], q[3], q[5], q[7]) - oy) / ch)), y1 = mn(rows - 1, flr((mx(q[1], q[3], q[5], q[7]) - oy) / ch)), cd = RM.charCodeAt(cl(M.ceil(q[10] * 5.2), 1, 5)); for (let gy = y0; gy <= y1; gy++) for (let gx = x0; gx <= x1; gx++) { const i = gy * cols + gx; q[8] > this.cZ[i] && iQ(ox + (gx + 0.5) * cw, oy + (gy + 0.5) * ch, q) && ((this.cZ[i] = q[8]), (this.cC[i] = q[9]), (this.cH[i] = cd)); } }
    for (const l of s.l) if (l[7] >= 0.16) { const st = cl(M.ceil(hyp(l[2] - l[0], l[3] - l[1]) / 3), 1, 48); for (let i = 0; i <= st; i++) sb(l[0] + (l[2] - l[0]) * (i / st), l[1] + (l[3] - l[1]) * (i / st), l[4], l[5]); }
    for (const p of s.p) sb(p[0], p[1], p[2] + 0.08, p[4]), p[3] > 2.4 && (sb(p[0] + 2.2, p[1], p[2] + 0.08, p[4]), sb(p[0], p[1] + 2.2, p[2] + 0.08, p[4]), sb(p[0] + 2.2, p[1] + 2.2, p[2] + 0.08, p[4]));
    (k.fillStyle = pal[12]), k.fillRect(0, 0, vw, vh), (k.strokeStyle = pal[3]), (k.lineWidth = 1), k.strokeRect(0.5, 0.5, vw - 1, vh - 1), (k.font = "11px monospace"), (k.textAlign = "left"), (k.textBaseline = "top");
    for (let gy = 0; gy < rows; gy++) {
      let rc = -1, rs = 0, bf = ""; const y = oy + gy * ch, fl = (): void => { bf && rc >= 0 && tx(k, bf, ox + rs * cw, y, pal[rc]), (bf = ""); };
      for (let gx = 0; gx < cols; gx++) { const i = gy * cols + gx, cc = this.cH[i] && !this.bM[i] ? this.cH[i] : this.bM[i] ? 0x2800 + this.bM[i] : 0; if (!cc) { bf && (bf += " "); continue; } this.cC[i] !== rc && (fl(), (rc = this.cC[i]), (rs = gx)), (bf += String.fromCharCode(cc)); }
      fl();
    }
    if (inp.renderMode === "ascii") { k.font = "600 9.5px" + MF, (k.textBaseline = "middle"); for (const l of s.t) if (l[1] > 80 && l[1] < vh - 78 && l[0] > 12 && l[0] < vw - 12) { const tw = k.measureText(l[3]).width + 8, bx = l[5] === "right" ? l[0] - tw + 4 : l[5] === "center" ? l[0] - tw * 0.5 : l[0] - 4; (k.fillStyle = pal[12]), k.fillRect(bx, l[1] - 7, tw, 14), tx(k, l[3], l[0], l[1], pal[0], l[5]); } }
  }

  private dH(k: CanvasRenderingContext2D, s: Sc, w: number, pal: string[], ex: R4[], inp: RendererRenderInput, fp: number): void {
    const sm = w < 540, c = inp.camera, f = inp.cl0To12, p = inp.cl13To16, x = inp.cl17To24, g = this.gv.snapshot(), fl = fp > 0.1 || f.frAnomalyFlag > 0;
    const [tl, tr, bl, br] = ex, rm = !inp.renderMode || inp.renderMode === "3d" ? "OPT" : inp.renderMode.toUpperCase(), cd = (rc: R4, ac = 3): void => nv(k, rc[0], rc[1], rc[2] - rc[0], rc[3] - rc[1], pal[11], pal[ac], 6, 0.86);
    (k.font = (sm ? "600 8.5px" : "600 9.5px") + MF), (k.textBaseline = "top"), (k.textAlign = "left"), cd(tl);
    const tW = tl[2] - tl[0] - 14, eW = mx(4, (tW - 4) / 16);
    tx(k, LC[inp.lensId] + " | " + (inp.fps ?? 60).toFixed(1) + " FPS", tl[0] + 7, tl[1] + 6, pal[5], "left", tW), tx(k, "EP " + f.epoch + " Y" + c.yawRad.toFixed(1) + " P" + c.pitchRad.toFixed(1) + " Z" + c.distance.toFixed(1), tl[0] + 7, tl[1] + (sm ? 18 : 20), pal[0], "left", tW);
    for (let i = 0; i < 16; i++) { const lv = 0.25 + 0.72 * M.abs(sn(inp.timeSec * 3.8 + i * 0.65)), bh = rnd(lv * (sm ? 16 : 22)); k.fillStyle = pal[lv > 0.8 ? 8 : lv > 0.55 ? 5 : 9]; k.fillRect(tl[0] + 7 + i * eW, tl[3] - 7 - bh, mx(2, eW - 2.5), bh); }
    cd(tr, fl ? 10 : 3); const rW = tr[2] - tr[0] - 14, mk = "ML-KEM #" + p.cl16.mlkemHandshakesOk + " 1152B OK", fc = "FEC K=64/128 REC=" + p.cl16.fecBurstRecoveries;
    (fl ? [["ALERT " + (inp.faultKind || "BYZ").toUpperCase() + " CONTAINED", 10], ["RLN SLASH=" + x.cl22.rlnSybilsSlashed + " CLIP=OK", 8], [mk, 9], [fc, 6]] : [["RX " + mk, 9], ["FOLD 16-ARY d=5 |c|=1075", 6], ["NTT Fp61 " + (x.cl18.lastNttUs || 184) + "us ZERO-DIFF", 0], [fc, 1]]).slice(0, sm ? 3 : 4).forEach(([s0, co], i) => tx(k, s0 as string, tr[0] + 7, tr[1] + 7 + i * (sm ? 14 : 15), pal[co as number], "left", rW));
    cd(bl); const cw = (bl[2] - bl[0] - 18) / 2, ch = (bl[3] - bl[1] - 16) / 2;
    ["GPU", "SPSC", "KV", "L2"].forEach((lb, i) => { const gx = bl[0] + 6 + (i % 2) * (cw + 6), gy = bl[1] + 6 + (i >> 1) * (ch + 4), d = this.sp[i]; nv(k, gx, gy, cw, ch, pal[12], pal[2], 3, 1), tx(k, lb, gx + 4, gy + 2, pal[1], "left", 24), (k.strokeStyle = pal[[9, 6, 8, fl ? 10 : 5][i]]), (k.lineWidth = 1.25), k.beginPath(), d.forEach((v, j) => { const px = gx + 25 + (j / (d.length - 1)) * (cw - 28), py = gy + ch - 3 - v * (ch - 7); j ? k.lineTo(px, py) : k.moveTo(px, py); }), k.stroke(); });
    s.hx >= 0 && !sm && (ar(k, s.hx, s.hy, 7, pal[fl ? 10 : 5], false, 1.2), ln2(k, s.hx, s.hy, br[0], br[1] + 10, pal[15], 0.9)), cd(br, fl ? 10 : 3);
    const bW = br[2] - br[0] - 14;
    tx(k, s.ht || LC[inp.lensId], br[0] + 7, br[1] + 6, pal[fl ? 10 : 5], "left", bW), tx(k, s.hs || rm, br[0] + 7, br[1] + (sm ? 18 : 21), pal[0], "left", bW), tx(k, (this.getBackendStatus() === "webgpu_hw_ts" ? g.totalGpuUs.toFixed(1) + "us" : "~" + g.totalGpuUs.toFixed(0) + "us est") + " | " + g.agentCount + "ag | " + rm, br[0] + 7, br[1] + (sm ? 31 : 36), pal[1], "left", bW);
    if (!sm && s.aj >= 0) { const cy = this.ch * 0.5, dl = (gx: number, fr: number, v: string, lb: string, co: number): void => (nv(k, gx - 42, cy - 42, 84, 84, pal[11], pal[3]), (k.textBaseline = "middle"), ar(k, gx, cy, 31, pal[2], false, 3.5, PI * 0.75, PI * 2.25), ar(k, gx, cy, 31, pal[co], false, 3.5, PI * 0.75, PI * (0.75 + 1.5 * fr)), tx(k, v, gx, cy - 5, pal[0], "center", 56), tx(k, lb, gx, cy + 9, pal[1], "center", 56)), fr = cl(s.aj / 1664); dl(58, fr, String(s.aj), "AJTAI", fr > 0.85 ? 10 : fr > 0.65 ? 8 : 9), dl(w - 58, 0.92, "2^-102", "SOUND", 6); }
  }
  public destroy(): void { this.dd = true, this.drop("destroyed"), (this.cv = this.c2 = null); }
}