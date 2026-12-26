const S = String, M = Math, cl = (v: number, a: number, b: number) => M.max(a, M.min(b, v));
import { createDefaultCamera, resetCamera, stepCameraInertia, type OrbitCameraState } from "./camera_math.js";
import { createReusableFlightEvent, FlightRecorderScrubber, type FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import { buildForensicExportJson } from "./forensic_export.js";
import { getCockpitStrings } from "./i18n_6lang.js";
import { COCKPIT_LENSES, type LensId } from "./lenses.js";
import { SabTelemetryReader, createEmptyTelemetryFrame, type TelemetryFrame } from "./sab_cl0_cl12_reader.js";
import { SabCl13Cl16Reader } from "./sab_cl13_cl16_reader.js";
import { SabCl17Cl24Reader, writeCl17To24LineWithChecksum } from "./sab_cl17_cl24_reader.js";
import { createDefaultSafetyCaps, encodeSafetyCapsSpscCommand, SAFETY_LIMITS, type DeviceSafetyCaps } from "./safety_controls.js";
import { WebGpuCockpitRenderer, type FaultKind, type StudioTheme } from "./webgpu_cockpit_renderer.js";
import type { CockpitLanguage, CockpitMountOptions, CockpitTheme, RenderViewportMode, WasmProbeReport } from "./webgpu_types.js";

export interface WasmOpResult {
  readonly ok: boolean; readonly op: string; readonly rc: number; readonly us: number;
  readonly witness: string; readonly detail?: string; readonly spec?: string;
  readonly val?: number; readonly aux?: number; readonly aux2?: number;
}
type OpFn = (op: string, arg?: number) => Promise<WasmOpResult> | WasmOpResult;
type UiCfg = Readonly<Record<string, string>>;
type Opts = Omit<CockpitMountOptions, "theme"> & { readonly theme?: CockpitTheme | StudioTheme; readonly onRunWasmOp?: OpFn; readonly uiCfg?: UiCfg };
type Cd = { b: HTMLSpanElement; v: HTMLSpanElement[]; br: HTMLDivElement };
type Bt = { e: HTMLButtonElement; l: HTMLSpanElement };
type OR = { b: HTMLSpanElement; w: HTMLSpanElement; lt: HTMLSpanElement; sp: HTMLDivElement };
const NS = "http:" + "/" + "/www.w3.org/2000/svg";
const MS: readonly RenderViewportMode[] = ["3d", "ascii", "split"];
const TH: readonly StudioTheme[] = ["studio-dark", "studio-light", "gruvbox"];
const FK: readonly FaultKind[] = ["lora", "sybil", "mtu", "thermal"];
const pT = (t = ""): StudioTheme | null => t === "studio-dark" || t === "dark" || t === "neo-dark" ? "studio-dark" : t === "studio-light" || t === "light" || t === "neo-paper" || t === "paper" ? "studio-light" : t === "gruvbox" || t === "warm-charcoal" ? "gruvbox" : null;
const sp = (c: UiCfg, k: string, d = "|"): string[] => (c[k] ?? "").split(d).filter(Boolean);
const sa = (n: Element, k: string, v: string) => n.setAttribute(k, v);
const on = (e: EventTarget, t: string, f: EventListenerOrEventListenerObject, o?: AddEventListenerOptions) => e.addEventListener(t, f, o);
const el = <K extends keyof HTMLElementTagNameMap>(t: K, c?: string, p?: Node, s?: string, k?: string, v?: string): HTMLElementTagNameMap[K] => {
  const n = document.createElement(t); if (c) n.className = c; if (s !== undefined) n.textContent = s; if (k && v !== undefined) sa(n, k, v); p?.appendChild(n); return n;
};
const mB = (p: HTMLElement, c: string, l: string, k?: string, ld?: boolean, vr?: string, ak?: string, av?: string): Bt => {
  const e = el("button", c, p, undefined, ak, av); e.type = "button"; vr && sa(e, "data-variant", vr);
  ld && sa(el("span", "ld", e), "aria-hidden", "true"); const q = el("span", "", e, l); k && sa(el("kbd", "kb", e, k), "aria-hidden", "true"); return { e, l: q };
};
const z20 = (...kv: number[]) => { const a = new Array<number>(20).fill(0); for (let i = 0; i < kv.length; i += 2) a[kv[i]] = kv[i + 1]; return a; };
const tx = (n: Element | null | undefined, v: string) => n && (n.textContent = v);
const dt = (n: Element | null | undefined, v: string) => n && sa(n, "data-tone", v);

export class PlanetaryMeshCockpitApp {
  private readonly ct: HTMLElement; private readonly i32: Int32Array; private readonly at: boolean; private readonly cf: UiCfg;
  private readonly rn: WebGpuCockpitRenderer; private readonly r0: SabTelemetryReader; private readonly f0: TelemetryFrame;
  private readonly r1: SabCl13Cl16Reader; private readonly r2: SabCl17Cl24Reader; private readonly sc: FlightRecorderScrubber;
  private readonly hl: boolean; private readonly cm: OrbitCameraState; private readonly cp: DeviceSafetyCaps;
  private readonly oP: (() => Promise<WasmProbeReport>) | null; private readonly oO: OpFn | null;
  private lg_: CockpitLanguage; private th: StudioTheme; private ln: LensId = 0; private rm: RenderViewportMode = "3d";
  private sm: boolean; private cO?: boolean; private wR: WasmProbeReport; private pqT = false;
  private bC = 300; private mA = 16384; private sR = 0.5; private fp_ = 60; private fK: FaultKind = "";
  private rt?: HTMLDivElement | null; private sg?: HTMLDivElement | null; private cv?: HTMLCanvasElement | null;
  private hd?: HTMLDivElement | null; private ts?: HTMLDivElement | null; private dw?: HTMLDivElement | null;
  private cL?: HTMLDivElement | null; private cI?: HTMLInputElement | null; private lS?: HTMLSelectElement | null;
  private sI?: HTMLInputElement | null; private tR?: HTMLDivElement | null; private fE?: HTMLSpanElement | null; private tt?: HTMLHeadingElement | null;
  private pl: HTMLSpanElement[] = []; private bt: Record<string, Bt> = {}; private lB: Bt[] = []; private mB_: Bt[] = [];
  private tB: HTMLButtonElement[] = []; private pN: HTMLElement[] = []; private oE: Record<string, OR> = {}; private oV: Record<string, WasmOpResult> = {};
  private sS: HTMLSpanElement[] = []; private wV: HTMLSpanElement[] = []; private eN: HTMLSpanElement[] = []; private cs: Cd[][] = []; private ik: [number, number][] = [];
  private rf = 0; private fc = 0; private wc = 64; private fl = 0; private fp = 0; private fT?: number; private fK_ = -1; private fH = ""; private sC = 0; private cC = 0; private um = false;
  private t0!: number; private tL!: number; private tD = 0; private dr?: boolean; private dS?: boolean; private lx!: number; private ly!: number; private px = 0.5; private py = 0.5; private pO?: boolean;
  private kF?: ((ev: KeyboardEvent) => void) | null; private pU?: (() => void) | null;

  public constructor(o: Opts) {
    this.ct = o.container; this.i32 = new Int32Array(o.sab); this.at = typeof SharedArrayBuffer === "function" && o.sab instanceof SharedArrayBuffer; this.cf = o.uiCfg ?? {};
    this.hl = o.headless === true; this.lg_ = o.language ?? "en"; this.th = pT(o.theme) ?? "studio-dark";
    this.sm = o.seedDemoTelemetry !== false; this.oP = o.onProbeWasm ?? null; this.oO = o.onRunWasmOp ?? null;
    this.wR = o.wasmReport ?? { loaded: false, sharedMemory: false, abiVersion: 0, sabTotalBytes: 0, exportFunctionCount: 0, kvHandoffOk: false, titForTatBps: 0, dpfTargetEval: 0, note: "Standby" };
    this.rn = new WebGpuCockpitRenderer(this.hl, o.shaderBaseUrl ?? "/shaders"); this.r0 = new SabTelemetryReader(o.sab); this.f0 = createEmptyTelemetryFrame();
    this.r1 = new SabCl13Cl16Reader(o.sab); this.r2 = new SabCl17Cl24Reader(o.sab); this.sc = new FlightRecorderScrubber(o.sab);
    this.cm = createDefaultCamera(); this.cp = createDefaultSafetyCaps();
  }
  private st(i: number, v: number) { if (this.at) Atomics.store(this.i32, i, v | 0); else this.i32[i] = v | 0; }
  private ws(sl: number, q: number, ts: number, sub: number, sev: number, ep: number, nid: number, ec: number, ma: number, mb: number, gu: number, ac: number, d0: number, d1: number, d2: number, d3: number) {
    this.sc.writeSlot(sl, { frameSeq: q, timestampUsLo: ts >>> 0, timestampUsHi: 0, subsystem: sub, severity: sev, epoch: ep, nodeId: nid, errorCode: ec, metricA: ma, metricB: mb, gpuUs: gu, agentCount: ac, digest0: d0 >>> 0, digest1: d1 >>> 0, digest2: d2 >>> 0, digest3: d3 >>> 0 });
    sev >= 1 && this.ik.length < 96 && this.ik.push([sl, sev]);
  }
  private dTk() { if (!this.tR) return; tx(this.tR, ""); for (const [sl, sv] of this.ik) el("i", "tk-m", this.tR, undefined, "data-sev", S(sv)).style.left = cl((sl / 16383) * 100, 0, 99.7).toFixed(2) + "%"; }
  private async rOp(op: string, a = 0): Promise<WasmOpResult> {
    if (!this.oO) return { ok: false, op, rc: -1, us: 0, witness: "STANDBY" };
    let r: WasmOpResult; try { const v = this.oO(op, a); r = v instanceof Promise ? await v : v; } catch { r = { ok: false, op, rc: -1, us: 0, witness: "ERR" }; }
    this.oV[op] = r; const e = this.oE[op];
    e && (tx(e.b, r.ok ? "PASS" : "FAIL"), dt(e.b, r.ok ? "ok" : "err"), tx(e.w, r.witness), tx(e.lt, r.us + " us"), r.spec && tx(e.sp, r.spec + (r.detail ? " | " + r.detail : "")));
    return r;
  }
  private seed() {
    this.ik = []; this.tk(1, false);
    for (let i = 0; i < 64; i++) { const sb = (i % 7) + 1, sv = i === 18 || i === 44 ? 3 : i === 29 || i === 55 ? 2 : i % 11 === 0 ? 1 : 0; this.ws(i, i + 1, 1e5 + i * 16667, sb, sv, 100 + (i >> 2), (i * 19 + 7) & 65535, sv >= 2 ? 256 + sb : 0, 120 + (i % 9) * 18, 960 + (i % 7) * 52, 138 + (sv ? 92 : (i % 6) * 12), M.max(4096, 16384 - (sv >= 2 ? 3072 : 0)), 0x504d0000 + i * 31, 0x9e3779b9 ^ (i * 17), 0x85ebca6b + sb * 13, 0xc2b2ae35 ^ sv); }
    this.wc = 64; this.st(96, 64); this.sc.syncHead(63);
  }
  private tk(q: number, spk: boolean) {
    const ep = 128 + q, fc = this.fl, fk = this.fK, o = this.oV, PM = 0x504d0000, w = (of: number, a: number[]) => a.forEach((v, i) => this.st(of + i, v));
    w(0, [PM | 0x5342, 1, (q % 3) | (((q + 1) % 3) << 2) | (((q + 2) % 3) << 4) | 64 | ((ep & 0x1ffffff) << 7)]);
    w(32, [64 + q * 3]); w(64, [42 + q * 3]); w(96, [this.wc, 0, spk || fc ? 1 : 0]); w(130, [spk && fk === "thermal" ? 2400 : spk ? 3800 : 7600]);
    w(160, [PM | 0x4532, 63, ep, 1, 24832, 32]); w(192, [0x51a2b3 + q, 0, 420 + (q % 14) * 5]); w(224, [ep, 44 + (q >> 1), 960 + q * 4, 11, fc]);
    w(256, [12582912, 2048 + q * 12, 1, 131072, 12, 2 + fc]); w(288, [PM | 0x4533, 1, 4, 0, 0, 4096 + q * 8, fc]);
    w(320, z20(0, 256 + q, 1, 64 + (q >> 2), 2, 64, 6, 25624)); w(352, z20(0, 80 + q, 1, 10240 + q * 64, 8, 14200 + (q % 11) * 180)); w(390, [96 + (q / 3 | 0)]);
    w(416, [PM | 0x4534, 1, ...z20(0, 16, 7, 4095 + q, 8, fc)]); w(448, [PM | 0x484e, 1, ...z20(5, 256 + q, 6, 25624, 9, 64 + q)]);
    w(480, [PM | 0x544b, 1, ...z20(3, 8192, 4, 2410 + (q % 200), 6, 632, 9, 4)]); w(512, [PM | 0x5051, 1, ...z20(0, 24 + (q >> 3), 3, 1840 + q * 5, 5, 64, 6, 128, 7, (o.fec?.ok ? 1 : 0) + 14 + fc + (fk === "mtu" ? 8 : 0))]);
    [[0x4d4c, [3, 1152, 4, 2844, 5, 100]], [0x4750, [12, o.ajtai?.us || 184 + (q % 9), 13, o.mla?.us || 92 + (q % 7)]], [0x4547, [5, o.eagle3?.ok && o.eagle3.rc > 100 ? o.eagle3.rc : 312, 12, 412 + q]], [0x4653, [1, 4096, 8, 8192 + q]], [0x4453, [0, 184 + q, 7, 144]], [0x524c, [2, 248 + (q % 12), 9, this.sC + (fk === "sybil" ? 1 : 0), 18, fc ? 1 : 0]], [0x4c46, [3, o.mega?.aux || 16384, 13, 16]], [0x4c50, [0, 16, 8, this.cC + (fk === "lora" ? 1 : 0), 10, 64]]].forEach(([m, ps], i) => { const a = z20(...(ps as number[])); if (i) a[19] = ep; writeCl17To24LineWithChecksum(this.i32, 544 + i * 32, PM | (m as number), a, this.at); });
  }
  public injectChaosFault(k?: FaultKind): void {
    this.fl++; this.fp = 1; const fk = this.fK = k && FK.includes(k) ? k : FK[(this.fl - 1) % 4];
    fk === "lora" ? (this.cC++, void this.rOp("lora", 12 + (this.fl % 12))) : fk === "sybil" ? (this.sC++, void this.rOp("rln", 200 + this.fl)) : void this.rOp(fk === "mtu" ? "fec" : "eagle3", fk === "mtu" ? (this.fl % 250) + 2 : 1);
    this.sg && (this.sg.removeAttribute("data-fault"), void this.sg.offsetWidth, sa(this.sg, "data-fault", "true"), this.fT && clearTimeout(this.fT), (this.fT = window.setTimeout(() => this.sg?.removeAttribute("data-fault"), 680)));
    this.wc = (this.wc + 1) % 16384;
    this.ws(this.wc, 1000 + this.fl, (performance.now() * 1000) | 0, fk === "mtu" ? 7 : fk === "lora" ? 2 : fk === "sybil" ? 1 : 3, 3, 200 + this.fl, 0x0bad + this.fl, 0x504d, 342, 1620, fk === "thermal" ? 336 : 318, M.max(1024, this.rn.getGovernor().currentAgentCount() - 2048), 0xdead0001 ^ this.fl, 0x504d464d, 0xbad0cafe ^ this.wc, 0x1337c0de);
    this.st(96, this.wc); this.st(98, 1); this.sc.syncHead(this.wc); this.sm && this.tk(this.fc + 1, true); this.dTk(); this.dDom();
  }
  private lg(t: string, k = "info") {
    if (!this.cL) return; el("div", "ln", this.cL, t, "data-t", k);
    while (this.cL.childElementCount > 48 && this.cL.firstChild) this.cL.removeChild(this.cL.firstChild); this.cL.scrollTop = this.cL.scrollHeight;
  }
  private sTab(tb: string) { sp(this.cf, "tb").forEach((s, i) => { const a = s.startsWith(tb + ":"); this.tB[i] && sa(this.tB[i], "data-active", S(a)); if (this.pN[i]) this.pN[i].hidden = !a; }); }
  private sM(m: RenderViewportMode) { this.rm = m; this.dLbl(); this.dDom(); }
  private sT(th: StudioTheme) { this.th = th; this.rt && sa(this.rt, "data-theme", th); sa(document.documentElement, "data-theme", th); this.dLbl(); }
  private oC(o: boolean) { this.cO = o; if (this.dw) this.dw.hidden = !o; this.dLbl(); }
  private wF(r: WasmProbeReport) { const f = sp(this.cf, "wf"); return (f[0] ?? "") + r.abiVersion + (f[1] ?? "") + r.sabTotalBytes + (f[2] ?? "") + r.exportFunctionCount + (f[3] ?? "") + r.sharedMemory + (f[4] ?? "") + (r.kvHandoffOk ? "OK" : "ERR") + (f[5] ?? "") + r.dpfTargetEval + (f[6] ?? "") + r.titForTatBps + " (" + (r.probeUs ?? 0) + "us)"; }
  private x17() { const x = this.r2.pollZeroAlloc(); return [x.cl17, x.cl18, x.cl19, x.cl20, x.cl21, x.cl22, x.cl23, x.cl24]; }
  private async rVer(opn = false) {
    this.sTab("wasm"); opn && this.oC(true); this.lg("$ verify", "cmd"); await this.prb();
    for (const s of [...sp(this.cf, "op"), ...sp(this.cf, "vs"), "rln:0:1", ...sp(this.cf, "ek")]) { const [op, , ag] = s.split(":"), r = await this.rOp(op, op === "pqr" ? (this.pqT ? 1 : 0) : +ag); this.lg(op + ": " + r.witness + " (" + r.us + " us)", r.ok ? "ok" : "err"); }
    const r = this.wR, ls = this.x17(), ok = ls.filter((c) => c.valid && c.checksumOk).length, tn = ls.filter((c) => !c.checksumOk).length;
    this.lg(r.loaded ? "WASM " + this.wF(r) : "WASM standby", r.loaded && r.exportFunctionCount === 73 && r.kvHandoffOk ? "ok" : "warn");
    this.lg(ok + "/8 FNV OK, " + tn + " torn", !tn && ok === 8 ? "ok" : "err"); this.lg(this.cf.iv ?? "", "ok"); this.lg(this.cf.sp ?? "");
  }
  private async rCmd(raw: string) {
    const cmd = raw.trim(); if (!cmd) return; const [op = "", arg = ""] = cmd.toLowerCase().split(/\s+/);
    if (op === "verify") return void (await this.rVer(true)); this.lg("$ " + cmd, "cmd");
    if (op === "help") this.lg(sp(this.cf, "ch").join(" | "));
    else if (op === "probe") await this.prb(), this.lg((this.wR.loaded ? "wasm=OK " : "wasm=OFF ") + this.wF(this.wR), this.wR.loaded ? "ok" : "warn");
    else if (op === "sab" || op === "cl17") this.x17().forEach((c, i) => this.lg("CL" + (17 + i) + " 0x" + (c.magic >>> 0).toString(16).toUpperCase().padStart(8, "0") + " fnv=" + (c.checksumOk ? "OK" : "TORN"), c.checksumOk ? "ok" : "err"));
    else if (op === "fault") this.injectChaosFault(FK.includes(arg as FaultKind) ? arg as FaultKind : ""), this.lg("FAULT [" + this.fK.toUpperCase() + "] #" + this.fl, "err");
    else if (op === "split") { const v = parseFloat(arg); Number.isFinite(v) && (this.sR = cl(v, 0.15, 0.85)); this.sM("split"); }
    else if (op === "lens") { const n = parseInt(arg, 10); n >= 1 && n <= 5 && ((this.ln = (n - 1) as LensId), this.dLbl()); }
    else if (op === "mode") { const m: RenderViewportMode | null = arg === "opt" || arg === "cel" || arg === "3d" ? "3d" : arg === "ascii" || arg === "split" ? arg : null; m && this.sM(m); }
    else if (op === "theme") { const t = pT(arg); t && this.sT(t); }
    else if (op === "export") this.lg("FNV64=" + this.dExp(), "ok");
    else if (op === "clear") tx(this.cL, "");
    else this.lg("unknown: " + op, "err");
  }
  public async mount(): Promise<void> {
    if (this.hl || typeof document === "undefined") return; this.um = false; this.sm && this.seed(); this.t0 = this.tL = performance.now();
    const cf_ = this.cf, rt = el("div", "r", undefined, undefined, "data-pm-cockpit", "v2"), hd = el("header", "pm-header", rt), br = el("div", "fl", hd), st = el("div", "st", br), sg = document.createElementNS(NS, "svg");
    sa(rt, "data-theme", this.th); sa(document.documentElement, "data-theme", this.th); sa(sg, "viewBox", "0 0 24 24"); sa(sg, "class", "lg"); sa(sg, "aria-hidden", "true");
    for (const q of sp(cf_, "sv")) { const [t, p] = q.split(":"), n = document.createElementNS(NS, t); p.split(",").forEach((kv) => { const [k, v] = kv.split("="); sa(n, k, v); }); sg.appendChild(n); }
    st.appendChild(sg); this.tt = el("h1", "tt", st); const pl = el("div", "pm-pills", br); this.pl = [0, 1, 2].map(() => el("span", "pl", pl));
    const nv = el("nav", "ts hd-c", hd), ac = el("div", "fl ac", hd), mr = el("div", "mr", ac), B = this.bt;
    this.lB = COCKPIT_LENSES.map((l) => { const b = mB(nv, "t", "", l.hotkey, false, undefined, "data-lens", S(l.id)); on(b.e, "click", () => ((this.ln = l.id), this.dLbl())); return b; });
    this.mB_ = MS.map((m) => { const b = mB(mr, "mb", m === "3d" ? "OPT" : m.toUpperCase(), m === "split" ? "A" : undefined, false, undefined, "data-render-mode", m); on(b.e, "click", () => this.sM(m)); return b; });
    B.flt = mB(ac, "b", "", "F", false, "danger"); B.con = mB(ac, "b", "", "K", true);
    const lS = el("select", "sl", ac, undefined, "aria-label", "Language");
    for (const p of sp(cf_, "lg")) { const [cd, lb] = p.split(":"), o = el("option", "", lS, lb); o.value = cd; o.selected = cd === this.lg_; }
    B.thm = mB(ac, "b", "", "T", false, undefined, "data-pm-theme-btn", "1");
    const ws = el("div", "ws", rt), stg = el("div", "stg", ws), cv = el("canvas", "cv", stg, undefined, "data-pm-canvas", "active");
    this.hd = el("div", "hd m", stg); this.cv = cv; this.bCv(cv);
    const sB = el("div", "sb-bar", stg); B.sim = mB(sB, "mb", "", undefined, true); B.orb = mB(sB, "mb", "", undefined, true); B.rst = mB(sB, "mb", "Reset", "R", false, undefined, "data-pm-reset-cam", "1");
    const dw = el("div", "dw", stg, undefined, "data-pm-console", "drawer"); dw.hidden = true;
    const ch = el("div", "fl", el("div", "cb", dw)); for (const k of sp(cf_, "ch")) { const b = el("button", "cp", ch, k); b.type = "button"; on(b, "click", () => void this.rCmd(k)); }
    this.cL = el("div", "cl", dw, undefined, "data-pm-console-log", "output");
    const cf = el("form", "cf", dw); el("span", "pr", cf, ">_");
    const ci = el("input", "ci", cf, undefined, "aria-label", "WASM Console Command"); ci.type = "text"; ci.placeholder = cf_.ph ?? "";
    B.run = mB(cf, "b", "Run"); B.run.e.type = "submit"; B.cls = mB(cf, "b", "×"); on(cf, "submit", (e) => (e.preventDefault(), void this.rCmd(ci.value), void (ci.value = "")));
    const ip = el("aside", "insp", ws), iT = el("div", "ts", el("div", "it", ip)), ib = el("div", "ib", ip), tbs = sp(cf_, "tb");
    this.tB = tbs.map((s) => { const [id, lb] = s.split(":"), b = el("button", "t", iT, lb, "data-pm-tab", id); b.type = "button"; on(b, "click", () => this.sTab(id)); return b; });
    this.pN = tbs.map((_, i) => el("div", "col sb-s", ib, undefined, i === 2 ? "data-pm-wasm-strip" : undefined, i === 2 ? "live" : undefined));
    sp(cf_, "sc", ";").forEach((raw, ci) => {
      const [id, bt, s0] = raw.split("~"), d = el("details", "bx sn", this.pN[ci ? 1 : 0], undefined, "data-pm-section", id); d.open = true;
      const sm = el("summary", "", d); on(sm, "click", (e) => e.preventDefault()); this.sS.push(el("span", "", sm)); el("span", "bg m", sm, bt);
      const gr = el("div", "gr", el("div", "col sb", d));
      this.cs[ci] = s0.split("|").map((it) => { const [t, ks] = it.split(":"), cd = el("div", "cd", gr), h = el("div", "rw ch", cd); el("span", "ct el", h, t); const b = el("span", "bg", h, "IDLE"); return { b, v: ks.split(",").map((k) => { const rw = el("div", "rw kv", cd); el("span", "k el", rw, k); return el("span", "v m", rw, "0"); }), br: el("div", "pm-bar-f", el("div", "pm-bar", cd)) }; });
    });
    const pW = this.pN[2], wg = el("div", "gr", pW);
    this.wV = sp(cf_, "wv").map((k) => { const z = el("div", "cd sr", wg); el("span", "sk", z, k); return el("span", "sv el m", z, "-"); });
    const wa = el("div", "rw", pW); B.ver = mB(wa, "b", "", "V", false, "verify", "data-pm-verify-btn", "1"); B.prb = mB(wa, "b", "", "W");
    const mkOp = (par: HTMLElement, s: string) => {
      const [op, lb, ag] = s.split(":"), cd = el("div", "wr col", par), tp = el("div", "rw", cd), lG = el("div", "fl", tp), tb = mB(lG, "cp", lb);
      on(tb.e, "click", () => void this.rOp(op, op === "pqr" ? (this.pqT ? 1 : 0) : +ag));
      if (op === "pqr") { const tg = mB(lG, "cp", "Clean", undefined, false, undefined, "data-pm-pq-tamper", "0"); on(tg.e, "click", () => { this.pqT = !this.pqT; sa(tg.e, "data-pm-pq-tamper", this.pqT ? "1" : "0"); tx(tg.l, this.pqT ? "Tamper" : "Clean"); void this.rOp("pqr", this.pqT ? 1 : 0); }); }
      const r = el("div", "fl", tp); this.oE[op] = { lt: el("span", "k m", r, "-"), b: el("span", "bg", r, "IDLE"), w: el("span", "wr-v el", cd, "-"), sp: el("div", "sp", cd, "") };
    };
    for (const s of sp(cf_, "op")) mkOp(pW, s);
    const vS = sp(cf_, "vs");
    if (vS.length) { const bx = el("details", "bx sn", pW, undefined, "data-pm-verify-suite", "v120"); bx.open = true; const sm = el("summary", "", bx); on(sm, "click", (e) => e.preventDefault()); el("span", "", sm, "Verify Suite"); el("span", "bg m", sm, "73 fn"); const vC = el("div", "col sb", bx); for (const s of vS) mkOp(vC, s); }
    el("div", "cd sp", pW, cf_.sp ?? "");
    const sd = el("details", "bx sn", this.pN[3], undefined, "data-pm-section", "safety"); sd.open = true;
    const ss = el("summary", "", sd); on(ss, "click", (e) => e.preventDefault()); this.sS.push(el("span", "", ss)); el("span", "bg m", ss, "SPSC");
    const sb = el("div", "col sb", sd), gv = this.rn.getGovernor(), enq = () => this.r0.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.cp)), L = SAFETY_LIMITS, slL = sp(cf_, "sl");
    ([[100, 300, this.bC, (v: number) => gv.setLimits(this.bC = v, this.mA)], [1024, 16384, this.mA, (v: number) => gv.setLimits(this.bC, this.mA = v)], [L.vramMinMiB, L.vramMaxMiB, this.cp.maxVramMiB, (v: number) => ((this.cp.maxVramMiB = v), enq())], [L.thermalMinPct, L.thermalMaxPct, this.cp.maxThermalDutyPct, (v: number) => ((this.cp.maxThermalDutyPct = v), enq())], [L.bwMinMbps, L.bwMaxMbps, this.cp.maxBandwidthMbps, (v: number) => ((this.cp.maxBandwidthMbps = v), enq())]] as [number, number, number, (v: number) => void][]).forEach(([mn, mx, iv, fn], i) => {
      const [lb, un] = (slL[i] ?? ":").split(":"), rw = el("div", "sr", sb), sh = el("div", "rw kv", rw); el("span", "k el", sh, lb);
      const ot = el("span", "v m", sh, iv + " " + un), ip_ = el("input", "rg", rw, undefined, "aria-label", lb);
      ip_.type = "range"; ip_.min = S(mn); ip_.max = S(mx); ip_.value = S(iv); on(ip_, "input", () => { const v = parseInt(ip_.value, 10); tx(ot, v + " " + un); fn(v); });
    });
    const dk = el("footer", "dk", rt, undefined, "data-pm-deck", "flight-recorder"), dT = el("div", "dk-t", dk), dc = el("div", "fl dk-c", dT), er = el("div", "fl dk-e", dT), dr = el("div", "fl dk-r", dT);
    for (const s of sp(cf_, "dk")) { const [id, k] = s.split(":"); B[id] = mB(dc, "b", "", k); }
    this.eN = [el("span", "k el", er), el("span", "bg", er, "INFO"), el("span", "bg", er, "Core"), el("span", "m", er)];
    this.fE = el("span", "fnv", dr, "FNV64=-", "data-pm-fnv", "live"); this.ts = el("div", "to", dr, undefined, "data-pm-toast", "export"); sa(this.ts, "role", "status"); this.ts.hidden = true;
    B.exp = mB(dr, "b", "", undefined, false, "primary");
    const dks = el("div", "dk-s", dk); this.tR = el("div", "tk-r", dks);
    const sI = el("input", "rg", dks, undefined, "aria-label", "Flight Recorder Slot"); sI.type = "range"; sI.min = "0"; sI.max = "16383"; sI.value = "0";
    const hs: Record<string, () => void> = {
      ver: () => void this.rVer(false), sim: () => ((this.sm = !this.sm), this.dLbl()), orb: () => ((this.cm.autoOrbit = !this.cm.autoOrbit), this.dLbl()),
      flt: () => this.injectChaosFault(), prb: () => void this.prb(), con: () => (this.oC(!this.cO), this.cO && this.cI?.focus()), cls: () => this.oC(false),
      rst: () => resetCamera(this.cm), thm: () => this.sT(TH[(TH.indexOf(this.th) + 1) % 3]),
      pau: () => ((this.sc.isPaused() ? this.sc.resume() : this.sc.pause()), this.dLbl()),
      bak: () => (this.sc.stepBackward(1), this.dDom()), fwd: () => (this.sc.stepForward(1), this.dDom()), inc: () => (this.sc.findPreviousIncident(0xfe, 1), this.dDom()), exp: () => void this.dExp(),
    };
    Object.entries(hs).forEach(([k, fn]) => B[k] && on(B[k].e, "click", fn));
    on(lS, "change", () => this.setLanguage(lS.value as CockpitLanguage));
    on(sI, "input", () => { const v = parseInt(sI.value, 10); Number.isFinite(v) && (this.sc.scrubTo(v), this.dDom()); });
    this.kF && removeEventListener("keydown", this.kF);
    const km: Record<string, string> = { " ": "pau", "[": "bak", "]": "fwd", i: "inc", f: "flt", w: "prb", v: "ver", k: "con", t: "thm", r: "rst" };
    on(window, "keydown", (this.kF = (e: KeyboardEvent) => {
      const tg = e.target as HTMLElement | null, tn = tg?.tagName ?? "", k = e.key.toLowerCase();
      if (tn === "INPUT" || tn === "SELECT" || tn === "TEXTAREA") return void (e.key === "Escape" && tg?.blur());
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (k >= "1" && k <= "5") return (this.ln = (+k - 1) as LensId), this.dLbl();
      if (k === "a") return this.sM(MS[(MS.indexOf(this.rm) + 1) % 3]);
      (k === " " || k === "k") && e.preventDefault(), km[k] && hs[km[k]]();
    }) as EventListener);
    tx(this.ct, ""); this.ct.appendChild(rt); this.rt = rt; this.sg = stg; this.dw = dw; this.cI = ci; this.lS = lS; this.sI = sI;
    this.sTab("core"); this.dTk(); this.lg(cf_.rd ?? "", "ok"); this.dLbl(); this.dW();
    if (this.oO) for (const s of [...sp(cf_, "op"), ...sp(cf_, "vs"), ...sp(cf_, "ek")]) { const [op, , ag] = s.split(":"); void this.rOp(op, op === "pqr" ? (this.pqT ? 1 : 0) : +ag); }
    await this.rn.init(cv); if (this.um) return; gv.setLimits(this.bC, this.mA); this.rOnce(0); this.dDom(); this.loop();
  }
  private bCv(cv: HTMLCanvasElement) {
    on(cv, "pointerdown", (ev) => { const e = ev as PointerEvent, r = cv.getBoundingClientRect(); this.rm === "split" && M.abs(e.clientX - r.left - r.width * this.sR) <= 16 ? (this.dS = true) : (this.dr = true), (this.lx = e.clientX), (this.ly = e.clientY); });
    this.pU && (removeEventListener("pointerup", this.pU), removeEventListener("pointercancel", this.pU)), this.pU = () => void (this.dr = this.dS = false), on(window, "pointerup", this.pU), on(window, "pointercancel", this.pU);
    on(cv, "pointermove", (ev) => {
      const e = ev as PointerEvent, r = cv.getBoundingClientRect(), w = M.max(1, r.width), x = e.clientX - r.left;
      this.px = cl(x / w, 0, 1); this.py = cl((e.clientY - r.top) / M.max(1, r.height), 0, 1); this.pO = true;
      if (this.dS) return void (this.sR = cl(x / w, 0.15, 0.85));
      this.cv && (this.cv.style.cursor = this.rm === "split" && M.abs(x - w * this.sR) <= 14 ? "ew-resize" : "");
      if (this.dr) { const dx = e.clientX - this.lx, dy = e.clientY - this.ly; this.cm.yawRad += dx * 0.0085; this.cm.pitchRad = cl(this.cm.pitchRad + dy * 0.0085, -1.25, 1.25); this.cm.yawVel = dx * 0.35; this.cm.pitchVel = dy * 0.35; this.lx = e.clientX; this.ly = e.clientY; }
    });
    on(cv, "pointerleave", () => void (this.pO = false)), on(cv, "dblclick", () => resetCamera(this.cm)), on(cv, "wheel", (ev) => (ev.preventDefault(), void (this.cm.zoomVel += (ev as WheelEvent).deltaY * 0.012)), { passive: false });
  }
  private async prb() { if (!this.oP) return; try { this.wR = await this.oP(); } catch { this.wR = { ...this.wR, note: "Error" }; } this.dW(); this.dLbl(); }
  private dExp() {
    const p = this.exportForensicWindow(256), s = getCockpitStrings(this.lg_);
    this.fH = p.fnv64Hex; tx(this.fE, "FNV64=" + p.fnv64Hex); this.ts && ((this.ts.hidden = false), tx(this.ts, s.exportToastLabel + ": " + p.fnv64Hex));
    if (typeof Blob === "function" && typeof URL !== "undefined" && typeof URL.createObjectURL === "function") { const u = URL.createObjectURL(new Blob([p.json], { type: "application/json" })), a = el("a", "", document.body); a.href = u; a.download = "planetarymesh_forensic_" + p.fnv64Hex + ".json"; a.click(); document.body.removeChild(a); setTimeout(() => URL.revokeObjectURL(u), 1000); }
    return p.fnv64Hex;
  }
  public setLanguage(l: CockpitLanguage): void { this.lg_ = l; this.lS && (this.lS.value = l); this.dLbl(); this.dDom(); }
  public exportForensicWindow(n: number): { readonly json: string; readonly fnv64Hex: string } { return buildForensicExportJson(this.fc, this.rn.getGovernor().snapshot(), this.r1.pollZeroAlloc(), this.sc.collectWindowCopy(this.sc.currentCursor() - n + 1, n)); }
  private dW() { const r = this.wR, l = sp(this.cf, "wl"); [r.loaded ? l[0] : l[1], r.sharedMemory ? l[2] : r.loaded ? l[3] : l[4], r.loaded ? "v" + r.abiVersion : "-", r.sabTotalBytes > 0 ? r.sabTotalBytes.toLocaleString() : "-", (r.loaded ? r.exportFunctionCount : 0) + l[5], r.loaded ? l[6] + (r.kvHandoffOk ? "OK" : "ERR") + l[7] + r.dpfTargetEval + l[8] + r.titForTatBps : r.note].forEach((v, i) => tx(this.wV[i], v)); }
  private dLbl() {
    const s = getCockpitStrings(this.lg_), B = this.bt, p = sp(this.cf, "pl"), iso = (globalThis as Record<string, unknown>).crossOriginIsolated === true, wO = this.wR.loaded && this.wR.exportFunctionCount === 73;
    tx(this.tt, s.title); [[iso ? p[0] : p[1], iso ? "ok" : "warn"], [p[2], this.at ? "ok" : "warn"], [wO ? p[3] : p[4], wO ? "ok" : "warn"]].forEach(([t, tn], i) => (tx(this.pl[i], t), dt(this.pl[i], tn)));
    for (const [k, t, act, ld] of [["ver", s.verifyBtn], ["sim", this.sm ? s.simulateOnBtn : s.simulateOffBtn, this.sm, this.sm ? "ok" : "off"], ["orb", this.cm.autoOrbit ? s.orbitOnBtn : s.orbitOffBtn, this.cm.autoOrbit, this.cm.autoOrbit ? "on" : "off"], ["flt", s.injectFaultBtn], ["prb", s.probeWasmBtn], ["con", s.consoleBtn, !!this.cO, this.cO ? "on" : "off"], ["thm", this.th === "studio-dark" ? s.themeStudioDarkBtn : this.th === "studio-light" ? s.themeStudioLightBtn : s.themeGruvboxBtn], ["rst", s.resetCamBtn], ["run", s.consoleRunBtn], ["pau", this.sc.isPaused() ? s.resumeBtn : s.pauseBtn], ["bak", s.stepBackBtn], ["fwd", s.stepFwdBtn], ["inc", s.prevIncidentBtn], ["exp", s.exportForensicBtn]] as [string, string, boolean?, string?][]) { const b = B[k]; b && (tx(b.l, t), act !== undefined && sa(b.e, "data-active", S(act)), ld && sa(b.e, "data-led", ld)); }
    tx(this.eN[0], s.scrubberHeading); [s.lens0, s.lens1, s.lens2, s.lens3, s.lens4].forEach((t, i) => (tx(this.lB[i].l, t), sa(this.lB[i].e, "data-active", S(i === this.ln))));
    [s.mode3d, s.modeAscii, s.modeSplit].forEach((t, i) => (tx(this.mB_[i].l, t), sa(this.mB_[i].e, "data-active", S(MS[i] === this.rm)))); [s.secCoreRuntime, s.secProtocolCl13Cl16, s.secExtendedCl17Cl24, s.secSafetyControls].forEach((t, i) => tx(this.sS[i], t));
  }
  private dDom() {
    const s = getCockpitStrings(this.lg_); this.r0.readInto(this.f0);
    const f = this.f0, { cl13: a, cl14: b, cl15: d, cl16: e } = this.r1.pollZeroAlloc(), { cl17: c7, cl18: c8, cl19: c9, cl20: c0, cl21: c1, cl22: c2, cl23: c3, cl24: c4 } = this.r2.pollZeroAlloc(), g = this.rn.getGovernor().snapshot(), ev = this.sc.readCurrentZeroAlloc();
    tx(this.hd, ([s.lens0, s.lens1, s.lens2, s.lens3, s.lens4][this.ln] ?? "") + " | " + g.totalGpuUs.toFixed(1) + " us | " + g.agentCount);
    const put = (ar: Cd[], rw: [boolean, (string | number)[], number, string, string?, string?][]) => rw.forEach(([ok, vs, pc, tn, ot = "OK", bt = "IDLE"], i) => { const c = ar[i]; if (!c) return; tx(c.b, ok ? ot : bt); dt(c.b, ot === "FNV OK" ? (ok ? "ok" : bt === "TORN" ? "err" : "warn") : ok ? "ok" : "warn"); vs.forEach((v, j) => tx(c.v[j], S(v))); c.br.style.width = cl(M.round(pc), 4, 100) + "%"; dt(c.br, tn); });
    const oc = (f.spscWriteHead - f.spscReadTail) >>> 0, fx = (c: { valid: boolean; checksumOk: boolean }, u: string | number, v: string | number, pc: number, tn: string): [boolean, (string | number)[], number, string, string, string] => [c.valid && c.checksumOk, [u, v], pc, tn, "FNV OK", c.checksumOk ? "IDLE" : "TORN"];
    put(this.cs[0] ?? [], [[f.validBase, ["P" + f.activePlane + "/P" + f.readyPlane + "/P" + f.writePlane, f.epoch, oc + "/4096"], oc / 1.28, "aqa"], [!f.frAnomalyFlag, [f.frWriteHead, f.frAnomalyFlag ? "ACTIVE" : "NONE", f.computeQuantumUs + " us"], g.totalGpuUs / 3, f.frAnomalyFlag ? "red" : "ok", "SYNC", "FAULT"], [f.validCl5, [f.zkProofBytes + " B", f.jitCompileUs + " us", f.dagCommittedWave, M.round(f.oliaCwndBytes / 1024) + " KiB"], f.zkProofBytes / 327.68, "blu"], [f.validCl9, [f.mpcMacChecksPassed, f.ivcTreeFolds, f.moeBatchesRouted, f.postPassed], 72 + (f.epoch % 22), "ok"]]);
    put(this.cs[1] ?? [], [[a.valid, [a.numParties, a.macChecksPassed, a.abortsTriggered], 82, a.abortsTriggered ? "ylw" : "ok"], [b.valid, [b.coveredLeavesLo, b.proofBytes + " B", b.foldsVerified], b.proofBytes / 327.68, "prp"], [d.valid, [d.allocatedKvBlocks + "/" + d.totalKvBlocks, d.activeBarriers, (d.weightReductionX100 / 100).toFixed(2) + "x"], (d.allocatedKvBlocks * 100) / M.max(1, d.totalKvBlocks), "org"], [e.valid, [e.mlkemHandshakesOk, e.sphinxPacketsPeeled, e.fecBurstRecoveries], 38 + e.fecBurstRecoveries * 2, "aqa"]]);
    put(this.cs[2] ?? [], [fx(c7, (c7.compressionRatioNum / M.max(1, c7.compressionRatioDen)).toFixed(2) + "x", c7.compressedBytesPerTokenLayer + " B", 88, "aqa"), fx(c8, c8.lastNttUs + " us", c8.lastSumcheckUs + " us", c8.lastNttUs / 3, "ylw"), fx(c9, (c9.eagle3SpeedupX100 / 100).toFixed(2) + "x", c9.totalKvPagesTransferred, 78, "ok"), fx(c0, c0.dcfDomainSize, c0.spdzMacChecksPassed, 68, "blu"), fx(c1, c1.mldsa65VerifiedCount, c1.loopixLoopsReturned, 74, "prp"), fx(c2, c2.kadActivePeers, c2.rlnSybilsSlashed, c2.rlnSybilsSlashed ? 85 : 32, c2.rlnSybilsSlashed ? "red" : "ok"), fx(c3, c3.foldArity + "-ary", c3.megakernelShmemBytes + " B", 65, "org"), fx(c4, "r=" + c4.loraRank, c4.pirShardCount, c4.mpcByzantineClipped ? 90 : 48, c4.mpcByzantineClipped ? "red" : "aqa")]);
    const sv = ev.severity >= 3 ? [s.sevCritical, "err"] : ev.severity === 2 ? [s.sevAbort, "err"] : ev.severity === 1 ? [s.sevWarn, "warn"] : [s.sevInfo, "ok"], sb = [s.subNone, s.subDagBft, s.subMpcPcg, s.subSparseMoe, s.subOpfsPost, s.subWhirPcd, s.subPagedKv, s.subPqOnion];
    tx(this.eN[1], sv[0]); dt(this.eN[1], sv[1]); tx(this.eN[2], sb[ev.subsystem] ?? s.subNone); tx(this.eN[3], "#" + ev.slotIndex + " ep" + ev.epoch + " " + ev.gpuUs + "us"); this.sI && (this.sI.value = S(ev.slotIndex));
    const fk = (this.wc << 14) ^ ev.slotIndex; if (fk !== this.fK_) { this.fK_ = fk; this.fH = this.exportForensicWindow(64).fnv64Hex; } tx(this.fE, "FNV64=" + this.fH);
  }
  private rOnce(ts: number) {
    const rec: FlightRecorderEvent[] = []; for (let i = 0; i < 32; i += 4) rec.push(this.sc.readSlotZeroAlloc(this.wc - i, createReusableFlightEvent())); this.r0.readInto(this.f0);
    this.rn.renderFrame({ lensId: this.ln, theme: this.th, camera: this.cm, pointerXNorm: this.px, pointerYNorm: this.py, pointerActive: !!this.pO, paused: this.sc.isPaused(), cl0To12: this.f0, cl13To16: this.r1.pollZeroAlloc(), cl17To24: this.r2.pollZeroAlloc(), scrubberSlot: this.sc.currentCursor(), recentEvents: rec, safetyCaps: this.cp, timeSec: ts, renderMode: this.rm, faultPulse: this.fp, splitRatio: this.sR, fps: this.fp_, faultKind: this.fK });
  }
  private loop() {
    if (typeof requestAnimationFrame === "undefined") return;
    const tk = (nw: number) => {
      this.fc++; const dt_ = M.max(0.001, (nw - this.tL) / 1000), ts = (nw - this.t0) / 1000;
      this.tL = nw; this.fp_ = this.fp_ * 0.9 + M.min(120, 1 / dt_) * 0.1; stepCameraInertia(this.cm, dt_, !!(this.dr || this.dS), this.sc.isPaused()); this.fp = M.max(0, this.fp - M.min(0.05, dt_) * 0.6);
      if (this.sm && !this.sc.isPaused() && this.fc % 20 === 0) {
        const q = (this.fc / 20) | 0;
        if (this.oO) for (const [op, a] of [["ajtai", 3329 + q * 17], ["mla", q & 255], ["mega", q & 31], ["eagle3", 0], ["fec", (q % 254) + 1]] as [string, number][]) void this.rOp(op, a);
        this.tk(q, false); this.wc = (this.wc + 1) % 16384; this.ws(this.wc, 64 + q, (nw * 1000) | 0, (this.fc % 7) + 1, 0, 128 + q, (this.fc * 13) & 65535, 0, 150, 960, M.round(145 + M.sin(ts) * 28), this.rn.getGovernor().currentAgentCount(), 0x504d0001 ^ this.fc, 0x11223344, 0x55667788, 0x99aabbcc); this.sc.syncHead(this.wc);
        this.oO && void this.rOp("sab", 0);
      }
      this.rOnce(ts); nw - this.tD >= 160 && ((this.tD = nw), this.dDom()); this.rf = requestAnimationFrame(tk);
    };
    this.rf = requestAnimationFrame(tk);
  }
  public unmount(): void { this.um = true; this.rf && typeof cancelAnimationFrame !== "undefined" && (cancelAnimationFrame(this.rf), (this.rf = 0)); this.kF && (removeEventListener("keydown", this.kF), (this.kF = null)); this.pU && (removeEventListener("pointerup", this.pU), removeEventListener("pointercancel", this.pU), (this.pU = null)); this.fT && (clearTimeout(this.fT), (this.fT = 0)); this.rn.destroy(); this.rt?.parentNode === this.ct && this.ct.removeChild(this.rt); this.rt = null; }
}
export async function mountPlanetaryMeshCockpit(o: Opts): Promise<PlanetaryMeshCockpitApp> { const a = new PlanetaryMeshCockpitApp(o); await a.mount(); return a; }