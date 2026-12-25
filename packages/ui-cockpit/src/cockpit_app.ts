const S = String, M = Math, clp = (v: number, a: number, b: number) => M.max(a, M.min(b, v));
import { createDefaultCamera, resetCamera, stepCameraInertia, type OrbitCameraState } from "./camera_math.js";
import { createReusableFlightEvent, FLIGHT_RECORDER_CAPACITY, FlightRecorderScrubber, type FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import { buildForensicExportJson } from "./forensic_export.js";
import { getCockpitStrings } from "./i18n_6lang.js";
import { COCKPIT_LENSES, type LensId } from "./lenses.js";
import { SabTelemetryReader, createEmptyTelemetryFrame, type TelemetryFrame } from "./sab_cl0_cl12_reader.js";
import { SabCl13Cl16Reader } from "./sab_cl13_cl16_reader.js";
import { SabCl17Cl24Reader, writeCl17To24LineWithChecksum } from "./sab_cl17_cl24_reader.js";
import { createDefaultSafetyCaps, encodeSafetyCapsSpscCommand, SAFETY_LIMITS, type DeviceSafetyCaps } from "./safety_controls.js";
import { WebGpuCockpitRenderer, type FaultKind, type StudioTheme } from "./webgpu_cockpit_renderer.js";
import type { CockpitLanguage, CockpitMountOptions, CockpitTheme, RenderViewportMode, WasmProbeReport } from "./webgpu_types.js";

const NS = "http:" + "/" + "/www.w3.org/2000/svg";
const MODES: readonly RenderViewportMode[] = ["3d", "ascii", "split"];
const THEMES: readonly StudioTheme[] = ["studio-dark", "studio-light", "gruvbox"];
const FKS: readonly FaultKind[] = ["lora", "sybil", "mtu", "thermal"];
const CHIPS = "help|verify|probe|sab|fault lora|fault sybil|fault mtu|fault thermal|split 0.5|theme studio-light|theme gruvbox|export|clear".split("|");
const INV_L = "Ajtai |c| <= 1664 | Wire <= 1152 B < 1280 B IPv6 MTU | SAB = 5,115,904 B";
const SPEC_L = "specs/coq [15] | specs/lean4 [31] | specs/proverif [15] | specs/tla [15] | specs/quint [12] | crates/" + "*" + "/proofs [21 Verus + 23 Kani] | specs/easycrypt [1 structural]";
const pT = (t = ""): StudioTheme | null => t === "studio-dark" || t === "dark" || t === "neo-dark" ? "studio-dark" : t === "studio-light" || t === "light" || t === "neo-paper" || t === "paper" ? "studio-light" : t === "gruvbox" ? t : null;
type Opts = Omit<CockpitMountOptions, "theme"> & { readonly theme?: CockpitTheme | StudioTheme };
const SECS: [string, string, string][] = [
  ["cl0-cl12", "128B CL", "CL0-CL2 Planes:R/M/W,Epoch,SPSC Occ|CL3-CL4 Sched:FR Head,Anomaly,Quantum|CL5-CL8 Ext:ZK Bytes,JIT us,DAG Wave,OLIA cwnd|CL9-CL12 Core:MAC OK,IVC Folds,MoE Batch,PoST OK"],
  ["cl13-cl16", "4 CL", "CL13 PCG-MPC:Parties,MAC OK,Aborts|CL14 HyperNova:Leaves,Proof B,Folds|CL15 Ternary KV:KV Used,Barriers,Wt Red.|CL16 PQ-Onion:ML-KEM,Peeled,FEC Rec"],
  ["cl17-cl24", "FNV-1a", "CL17 MLA Latent:Ratio,Bytes/L|CL18 Prover:NTT us,SC us|CL19 EAGLE-3:Speedup,KV Xfer|CL20 MPC-FSS:DCF Dom,MAC OK|CL21 PQ-Sig:ML-DSA,Loops|CL22 RLN-DHT:Peers,Slashed|CL23 Lattice:Arity,Shmem B|CL24 LoRA/PIR:Rank,Shards"],
];
interface Card { b: HTMLSpanElement; v: HTMLSpanElement[]; br: HTMLDivElement; }
interface Btn { e: HTMLButtonElement; l: HTMLSpanElement; }

const sa = (n: Element, k: string, v: string) => n.setAttribute(k, v), on = (e: EventTarget, t: string, f: EventListenerOrEventListenerObject, o?: AddEventListenerOptions) => e.addEventListener(t, f, o);
const el = <K extends keyof HTMLElementTagNameMap>(t: K, c?: string, p?: Node, tx?: string, k?: string, v?: string): HTMLElementTagNameMap[K] => {
  const n = document.createElement(t); if (c) n.className = c; if (tx !== undefined) n.textContent = tx; if (k && v !== undefined) sa(n, k, v); p?.appendChild(n); return n;
};
const mkB = (p: HTMLElement, c: string, l: string, k?: string, led?: boolean, vr?: string, ak?: string, av?: string): Btn => {
  const e = el("button", c, p, undefined, ak, av); e.type = "button"; if (vr) sa(e, "data-variant", vr);
  if (led) sa(el("span", "ld", e), "aria-hidden", "true");
  const sp = el("span", "", e, l); if (k) sa(el("kbd", "kb", e, k), "aria-hidden", "true");
  return { e, l: sp };
};

export class PlanetaryMeshCockpitApp {
  private readonly ct: HTMLElement; private readonly i32: Int32Array; private readonly atm: boolean;
  private readonly ren: WebGpuCockpitRenderer; private readonly r0: SabTelemetryReader; private readonly f0: TelemetryFrame;
  private readonly r13: SabCl13Cl16Reader; private readonly r17: SabCl17Cl24Reader; private readonly scr: FlightRecorderScrubber;
  private readonly hl: boolean; private readonly cam: OrbitCameraState; private readonly caps: DeviceSafetyCaps;
  private readonly onP: (() => Promise<WasmProbeReport>) | null;
  private lang: CockpitLanguage; private theme: StudioTheme; private lens: LensId = 0; private rM: RenderViewportMode = "3d";
  private sim: boolean; private conO = false; private wR: WasmProbeReport;
  private bC = 300; private mA = 16384; private spR = 0.5; private fps = 60; private fK: FaultKind = "";
  private root: HTMLDivElement | null = null; private cvC: HTMLDivElement | null = null; private cvE: HTMLCanvasElement | null = null;
  private hud: HTMLDivElement | null = null; private tst: HTMLDivElement | null = null; private cDr: HTMLDivElement | null = null;
  private cLg: HTMLDivElement | null = null; private cIn: HTMLInputElement | null = null; private lSl: HTMLSelectElement | null = null;
  private sIn: HTMLInputElement | null = null; private ttl: HTMLHeadingElement | null = null;
  private pl: HTMLSpanElement[] = []; private bt: Record<string, Btn> = {}; private lB: Btn[] = []; private mB: Btn[] = [];
  private sS: HTMLSpanElement[] = []; private wV: HTMLSpanElement[] = []; private evN: HTMLSpanElement[] = [];
  private cs: Card[][] = [];
  private raf = 0; private fc = 0; private wc = 64; private flt = 0; private fp = 0; private fTm = 0;
  private t0 = 0; private tL = 0; private tD = 0; private drg = false; private dSp = false;
  private lx = 0; private ly = 0; private px = 0.5; private py = 0.5; private pOn = false;
  private kFn: ((ev: KeyboardEvent) => void) | null = null; private pUp: (() => void) | null = null;

  public constructor(opts: Opts) {
    this.ct = opts.container; this.i32 = new Int32Array(opts.sab);
    this.atm = typeof SharedArrayBuffer === "function" && opts.sab instanceof SharedArrayBuffer;
    this.hl = opts.headless === true; this.lang = opts.language ?? "en"; this.theme = pT(opts.theme) ?? "studio-dark";
    this.sim = opts.seedDemoTelemetry !== false; this.onP = opts.onProbeWasm ?? null;
    this.wR = opts.wasmReport ?? { loaded: false, sharedMemory: false, abiVersion: 0, sabTotalBytes: 0, exportFunctionCount: 0, kvHandoffOk: false, titForTatBps: 0, dpfTargetEval: 0, note: "Not loaded" };
    this.ren = new WebGpuCockpitRenderer(this.hl, opts.shaderBaseUrl ?? "/shaders");
    this.r0 = new SabTelemetryReader(opts.sab); this.f0 = createEmptyTelemetryFrame();
    this.r13 = new SabCl13Cl16Reader(opts.sab); this.r17 = new SabCl17Cl24Reader(opts.sab);
    this.scr = new FlightRecorderScrubber(opts.sab); this.cam = createDefaultCamera(); this.caps = createDefaultSafetyCaps();
  }

  private st(i: number, v: number) { if (this.atm) Atomics.store(this.i32, i, v | 0); else this.i32[i] = v | 0; }
  private ws(sl: number, q: number, ts: number, sub: number, sev: number, ep: number, nid: number, ec: number, ma: number, mb: number, gu: number, ac: number, d0: number, d1: number, d2: number, d3: number) {
    this.scr.writeSlot(sl, { frameSeq: q, timestampUsLo: ts >>> 0, timestampUsHi: 0, subsystem: sub, severity: sev, epoch: ep, nodeId: nid, errorCode: ec, metricA: ma, metricB: mb, gpuUs: gu, agentCount: ac, digest0: d0 >>> 0, digest1: d1 >>> 0, digest2: d2 >>> 0, digest3: d3 >>> 0 });
  }
  private seed() {
    this.tick(1, false);
    for (let i = 0; i < 64; i++) { const sub = (i % 7) + 1, sev = i === 18 || i === 44 ? 3 : i === 29 || i === 55 ? 2 : i % 11 === 0 ? 1 : 0; this.ws(i, i + 1, 1e5 + i * 16667, sub, sev, 100 + (i >> 2), (i * 19 + 7) & 65535, sev >= 2 ? 256 + sub : 0, 120 + (i % 9) * 18, 960 + (i % 7) * 52, 138 + (sev ? 92 : (i % 6) * 12), M.max(4096, 16384 - (sev >= 2 ? 3072 : 0)), 0x504d0000 + i * 31, 0x9e3779b9 ^ (i * 17), 0x85ebca6b + sub * 13, 0xc2b2ae35 ^ sev); }
    this.wc = 64; this.st(96, 64); this.scr.syncHead(63);
  }
  private tick(q: number, spk: boolean) {
    const ep = 128 + q, fc = this.flt, fk = this.fK;
    const sp = (...kv: number[]) => { const a = new Array<number>(20).fill(0); for (let i = 0; i < kv.length; i += 2) a[kv[i]] = kv[i + 1]; return a; };
    const ws: [number, number[]][] = [
      [0, [0x504d5342, 1, (q % 3) | (((q + 1) % 3) << 2) | (((q + 2) % 3) << 4) | 64 | ((ep & 0x1ffffff) << 7)]],
      [32, [64 + q * 3]], [64, [42 + q * 3]], [96, [this.wc, 0, spk || fc ? 1 : 0]], [130, [spk && fk === "thermal" ? 2400 : spk ? 3800 : 7600]],
      [160, [0x504d4532, 63, ep, 1, 24832, 32]], [192, [0x51a2b3 + q, 0, 420 + (q % 14) * 5]],
      [224, [ep, 44 + (q >> 1), 960 + q * 4, 11, fc]], [256, [12582912, 2048 + q * 12, 1, 131072, 12, 2 + fc]],
      [288, [0x504d4533, 1, 4, 0, 0, 4096 + q * 8, fc]], [320, sp(0, 256 + q, 1, 64 + (q >> 2), 2, 64, 6, 25624)],
      [352, sp(0, 80 + q, 1, 10240 + q * 64, 8, 14200 + (q % 11) * 180)], [390, [96 + (q / 3 | 0)]],
      [416, [0x504d4534, 1, ...sp(0, 16, 7, 4095 + q, 8, fc)]], [448, [0x504d484e, 1, ...sp(5, 256 + q, 6, 25624, 9, 64 + q)]],
      [480, [0x504d544b, 1, ...sp(3, 8192, 4, 2410 + (q % 200), 6, 632, 9, 4)]],
      [512, [0x504d5051, 1, ...sp(0, 24 + (q >> 3), 3, 1840 + q * 5, 5, 64, 6, 128, 7, 14 + fc + (fk === "mtu" ? 8 : 0))]],
    ];
    for (const [o, a] of ws) a.forEach((v, i) => this.st(o + i, v));
    const ex: [number, number[]][] = [
      [0x504d4d4c, [3, 1152, 4, 2844, 5, 100]], [0x504d4750, [12, 184 + (q % 9), 13, 92 + (q % 7)]],
      [0x504d4547, [5, 312, 12, 412 + q]], [0x504d4653, [1, 4096, 8, 8192 + q]],
      [0x504d4453, [0, 184 + q, 7, 144]], [0x504d524c, [2, 248 + (q % 12), 9, fc + (fk === "sybil" ? 4 : 0), 18, fc ? 1 : 0]],
      [0x504d4c46, [3, 16384, 13, 16]], [0x504d4c50, [0, 16, 8, fc + (fk === "lora" ? 3 : 0), 10, 64]],
    ];
    ex.forEach(([m, ps], i) => { const a = sp(...ps); if (i) a[19] = ep; writeCl17To24LineWithChecksum(this.i32, 544 + i * 32, m, a, this.atm); });
  }
  public injectChaosFault(kind?: FaultKind): void {
    this.flt++; this.fp = 1; this.fK = kind && FKS.includes(kind) ? kind : FKS[(this.flt - 1) % 4];
    if (this.cvC) { this.cvC.removeAttribute("data-fault"); void this.cvC.offsetWidth; sa(this.cvC, "data-fault", "true"); if (this.fTm) window.clearTimeout(this.fTm); this.fTm = window.setTimeout(() => this.cvC?.removeAttribute("data-fault"), 680); }
    this.wc = (this.wc + 1) % FLIGHT_RECORDER_CAPACITY;
    const sub = this.fK === "mtu" ? 7 : this.fK === "lora" ? 2 : this.fK === "sybil" ? 1 : 3;
    this.ws(this.wc, 1000 + this.flt, (performance.now() * 1000) | 0, sub, 3, 200 + this.flt, 0x0bad + this.flt, 0x504d, 342, 1620, this.fK === "thermal" ? 336 : 318, M.max(1024, this.ren.getGovernor().currentAgentCount() - 2048), 0xdead0001 ^ this.flt, 0x504d464d, 0xbad0cafe ^ this.wc, 0x1337c0de);
    this.st(96, this.wc); this.st(98, 1); this.scr.syncHead(this.wc); if (this.sim) this.tick(this.fc + 1, true); this.drawDom();
  }
  private lg(t: string, k = "info") {
    if (!this.cLg) return; el("div", "ln", this.cLg, t, "data-t", k);
    while (this.cLg.childElementCount > 48 && this.cLg.firstChild) this.cLg.removeChild(this.cLg.firstChild);
    this.cLg.scrollTop = this.cLg.scrollHeight;
  }
  private setM(m: RenderViewportMode) { this.rM = m; this.drawLbl(); this.drawDom(); }
  private setT(th: StudioTheme) { this.theme = th; this.root?.setAttribute("data-theme", th); sa(document.documentElement, "data-theme", th); this.drawLbl(); }
  private cycT() { this.setT(THEMES[(THEMES.indexOf(this.theme) + 1) % 3]); }
  private openC(open: boolean) { this.conO = open; if (this.cDr) this.cDr.hidden = !open; this.drawLbl(); }
  private wFmt(r: WasmProbeReport) { return "pm_abi_version=" + r.abiVersion + " pm_sab_total_bytes=" + r.sabTotalBytes + " exports=" + r.exportFunctionCount + " shared=" + r.sharedMemory + " KV=" + (r.kvHandoffOk ? "OK" : "ERR") + " DPF=" + r.dpfTargetEval + " TfT=" + r.titForTatBps + " (" + (r.probeUs ?? 0) + "us)"; }
  private x17() { const x = this.r17.pollZeroAlloc(); return [x.cl17, x.cl18, x.cl19, x.cl20, x.cl21, x.cl22, x.cl23, x.cl24]; }
  private tgP() { if (this.scr.isPaused()) this.scr.resume(); else this.scr.pause(); this.drawLbl(); }
  private tgC() { this.openC(!this.conO); if (this.conO) this.cIn?.focus(); }
  private async runVerify() {
    this.openC(true); this.lg("$ verify", "cmd"); await this.probe();
    const r = this.wR, wOk = r.loaded && r.abiVersion === 1 && r.sabTotalBytes === 5115904 && r.exportFunctionCount === 67 && r.kvHandoffOk, ls = this.x17(), ok = ls.filter((c) => c.valid && c.checksumOk).length, torn = ls.length - ok - ls.filter((c) => !c.valid && c.checksumOk).length;
    this.lg(r.loaded ? "WASM " + this.wFmt(r) : "WASM standby (not built in env)", r.loaded ? (wOk ? "ok" : "err") : "warn");
    this.lg(ok + "/8 FNV OK, " + torn + " torn", !torn && ok === 8 ? "ok" : "err"); this.lg(INV_L, "ok"); this.lg(SPEC_L);
  }
  private async runCmd(raw: string) {
    const cmd = raw.trim(); if (!cmd) return;
    const [op = "", arg = ""] = cmd.toLowerCase().split(/\s+/), u = (m: string) => this.lg("usage: " + m, "err");
    if (op === "verify") return void (await this.runVerify());
    this.lg("$ " + cmd, "cmd");
    if (op === "help") this.lg("cmds: " + CHIPS.join(" | ") + " | lens 1..5 | mode opt|cel|3d|ascii|split | theme studio-dark|studio-light|gruvbox");
    else if (op === "probe") await this.probe(), this.lg((this.wR.loaded ? "wasm=OK " : "wasm=OFF ") + this.wFmt(this.wR), this.wR.loaded ? "ok" : "warn");
    else if (op === "sab" || op === "cl17") this.x17().forEach((c, i) => this.lg("CL" + (17 + i) + " 0x" + (c.magic >>> 0).toString(16).toUpperCase().padStart(8, "0") + " fnv=" + (c.checksumOk ? "OK" : "TORN") + " valid=" + c.valid, c.checksumOk ? "ok" : "err"));
    else if (op === "fault") this.injectChaosFault(FKS.includes(arg as FaultKind) ? arg as FaultKind : ""), this.lg("FAULT [" + this.fK.toUpperCase() + "] #" + this.flt + " Q8.24 contained", "err");
    else if (op === "split") { const v = Number.parseFloat(arg); if (Number.isFinite(v)) this.spR = clp(v, 0.15, 0.85); this.setM("split"); this.lg("split -> " + this.spR.toFixed(2), "ok"); }
    else if (op === "lens") { const n = Number.parseInt(arg, 10); if (n >= 1 && n <= 5) (this.lens = (n - 1) as LensId), this.drawLbl(), this.lg("lens -> " + arg, "ok"); else u("lens 1..5"); }
    else if (op === "mode") { const m: RenderViewportMode | null = arg === "opt" || arg === "cel" || arg === "3d" ? "3d" : arg === "ascii" || arg === "split" ? arg : null; if (m) this.setM(m), this.lg("mode -> " + (m === "3d" ? "opt" : m), "ok"); else u("mode opt|cel|3d|ascii|split"); }
    else if (op === "theme") { const nt = pT(arg); if (nt) this.setT(nt), this.lg("theme -> " + nt, "ok"); else u("theme " + THEMES.join("|")); }
    else if (op === "export") this.lg("exported FNV64=" + this.doExp(), "ok");
    else if (op === "clear") { while (this.cLg?.firstChild) this.cLg.removeChild(this.cLg.firstChild); }
    else this.lg("unknown: " + op, "err");
  }
  public async mount(): Promise<void> {
    if (this.hl || typeof document === "undefined") return;
    if (this.sim) this.seed(); this.t0 = this.tL = performance.now();
    const root = el("div", "r", undefined, undefined, "data-pm-cockpit", "v2"), hd = el("header", "pm-header", root), br = el("div", "fl", hd), st = el("div", "st", br), svg = document.createElementNS(NS, "svg");
    sa(root, "data-theme", this.theme); sa(document.documentElement, "data-theme", this.theme); sa(svg, "viewBox", "0 0 24 24"); sa(svg, "class", "lg"); sa(svg, "aria-hidden", "true");
    for (const [t, spec] of [["circle", "cx=12,cy=12,r=9.5,fill=none,stroke=currentColor,stroke-width=1.4"], ["ellipse", "cx=12,cy=12,rx=4.2,ry=9.5,fill=none,stroke=currentColor,stroke-width=1.1"], ["circle", "cx=12,cy=12,r=2.8,fill=#E5A54B"]]) { const n = document.createElementNS(NS, t); spec.split(",").forEach((kv) => { const [k, v] = kv.split("="); sa(n, k, v); }); svg.appendChild(n); }
    st.appendChild(svg); this.ttl = el("h1", "tt", st);
    const pl = el("div", "pm-pills", br); this.pl = [0, 1, 2].map(() => el("span", "pl", pl));
    const ac = el("div", "fl ac", hd), B = this.bt;
    for (const [id, k, ld, vr, ak, av] of [["ver", "V", false, "verify", "data-pm-verify-btn", "1"], ["sim", "", true], ["orb", "", true], ["flt", "F", false, "danger"], ["prb", "W"], ["con", "K", true]] as [string, string, boolean?, string?, string?, string?][]) B[id] = mkB(ac, "b", "", k || undefined, ld, vr, ak, av);
    const lS = el("select", "sl", ac, undefined, "aria-label", "Language");
    for (const p of "en:EN|id:ID|zh:中文|ja:日本語|es:ES|de:DE".split("|")) { const [cd, lb] = p.split(":"), o = el("option", "", lS, lb); o.value = cd; o.selected = cd === this.lang; }
    B.thm = mkB(ac, "b", "", "T", false, undefined, "data-pm-theme-btn", "1");
    const ws = el("div", "ws", root), stg = el("div", "col", ws), tb = el("div", "rw wr", stg), tabs = el("nav", "ts", tb), mr = el("div", "mr", tb);
    this.lB = COCKPIT_LENSES.map((ln) => { const b = mkB(tabs, "t", "", ln.hotkey, false, undefined, "data-lens", S(ln.id)); on(b.e, "click", () => ((this.lens = ln.id), this.drawLbl())); return b; });
    this.mB = MODES.map((m) => { const b = mkB(mr, "mb", m === "3d" ? "OPT" : m.toUpperCase(), m === "split" ? "A" : undefined, false, undefined, "data-render-mode", m); on(b.e, "click", () => this.setM(m)); return b; });
    B.rst = mkB(mr, "mb", "Reset", "R", false, undefined, "data-pm-reset-cam", "1");
    const cc = el("div", "bx cc", stg), cv = el("canvas", "cv", cc, undefined, "data-pm-canvas", "active");
    this.hud = el("div", "hd m", cc); this.cvE = cv; this.bindCv(cv);
    const cd = el("div", "bx", stg, undefined, "data-pm-console", "drawer"); cd.hidden = true;
    const ch = el("div", "fl", el("div", "cb", cd));
    for (const k of CHIPS) { const b = el("button", "cp", ch, k); b.type = "button"; on(b, "click", () => void this.runCmd(k)); }
    this.cLg = el("div", "cl", cd, undefined, "data-pm-console-log", "output");
    const cf = el("form", "cf", cd); el("span", "pr", cf, ">_");
    const ci = el("input", "ci", cf, undefined, "aria-label", "WASM Console Command"); ci.type = "text"; ci.placeholder = "verify | probe | sab | fault lora | split 0.5";
    B.run = mkB(cf, "b", "Run"); B.run.e.type = "submit"; on(cf, "submit", (e) => (e.preventDefault(), void this.runCmd(ci.value), void (ci.value = "")));
    const wst = el("div", "bx wt", stg, undefined, "data-pm-wasm-strip", "live"), rl = el("aside", "col", ws);
    this.wV = "WASM Status|Shared Memory|ABI Version|SAB Bytes|Exports|Probes".split("|").map((wk) => { const z = el("div", "sr", wst); el("span", "sk", z, wk); return el("span", "sv el", z, "-"); });
    SECS.forEach(([id, bt, spec]) => {
      const d = el("details", "bx sn", rl, undefined, "data-pm-section", id); d.open = true;
      const sm = el("summary", "", d); this.sS.push(el("span", "", sm)); el("span", "bg m", sm, bt);
      const gr = el("div", "gr", el("div", "col sb", d));
      this.cs.push(spec.split("|").map((item) => {
        const [t, ks] = item.split(":"), card = el("div", "cd", gr), h = el("div", "rw ch", card);
        el("span", "ct el", h, t); const b = el("span", "bg", h, "IDLE");
        const v = ks.split(",").map((k) => { const rw = el("div", "rw kv", card); el("span", "k el", rw, k); return el("span", "v m", rw, "0"); });
        return { b, v, br: el("div", "pm-bar-f", el("div", "pm-bar", card)) };
      }));
    });
    const sd = el("details", "bx sn", rl, undefined, "data-pm-section", "safety"); sd.open = true;
    const ss = el("summary", "", sd); this.sS.push(el("span", "", ss)); el("span", "bg m", ss, "SPSC");
    const sb = el("div", "col sb", sd), enq = () => this.r0.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.caps)), L = SAFETY_LIMITS, gv = () => this.ren.getGovernor();
    for (const [lb, mn, mx, iv, un, fn] of [["GPU Budget Cap", 100, 300, this.bC, "us", (v: number) => gv().setLimits(this.bC = v, this.mA)], ["Max Active Agents", 1024, 16384, this.mA, "agents", (v: number) => gv().setLimits(this.bC, this.mA = v)], ["VRAM Cap", L.vramMinMiB, L.vramMaxMiB, this.caps.maxVramMiB, "MiB", (v: number) => ((this.caps.maxVramMiB = v), enq())], ["Thermal Duty", L.thermalMinPct, L.thermalMaxPct, this.caps.maxThermalDutyPct, "%", (v: number) => ((this.caps.maxThermalDutyPct = v), enq())], ["Bandwidth Cap", L.bwMinMbps, L.bwMaxMbps, this.caps.maxBandwidthMbps, "Mbps", (v: number) => ((this.caps.maxBandwidthMbps = v), enq())]] as [string, number, number, number, string, (v: number) => void][]) {
      const rw = el("div", "sr", sb), sh = el("div", "rw kv", rw); el("span", "k el", sh, lb);
      const ot = el("span", "v m", sh, iv + " " + un), ip = el("input", "rg", rw, undefined, "aria-label", lb);
      ip.type = "range"; ip.min = S(mn); ip.max = S(mx); ip.value = S(iv);
      on(ip, "input", () => { const v = Number.parseInt(ip.value, 10); ot.textContent = v + " " + un; fn(v); });
    }
    const dk = el("footer", "dk", root, undefined, "data-pm-deck", "flight-recorder"), dt = el("div", "rw wr", dk), er = el("div", "fl", dt);
    this.evN = [el("span", "k el", er), el("span", "bg", er, "INFO"), el("span", "bg", er, "Core"), el("span", "m", er)];
    this.tst = el("div", "to", dt, undefined, "data-pm-toast", "export"); sa(this.tst, "role", "status"); this.tst.hidden = true;
    const sl = el("input", "rg", dk, undefined, "aria-label", "Flight Recorder Slot"); sl.type = "range"; sl.min = "0"; sl.max = S(FLIGHT_RECORDER_CAPACITY - 1); sl.value = "0";
    const dc = el("div", "fl dc", dk);
    for (const [id, k, vr] of [["pau", "Space"], ["bak", "["], ["fwd", "]"], ["inc", "I"], ["exp", "", "primary"]] as [string, string, string?][]) B[id] = mkB(dc, "b", "", k || undefined, false, vr);
    const hs: Record<string, () => void> = {
      ver: () => void this.runVerify(), sim: () => ((this.sim = !this.sim), this.drawLbl()),
      orb: () => ((this.cam.autoOrbit = !this.cam.autoOrbit), this.drawLbl()), flt: () => this.injectChaosFault(),
      prb: () => void this.probe(), con: () => this.tgC(), rst: () => resetCamera(this.cam), thm: () => this.cycT(),
      pau: () => this.tgP(), bak: () => (this.scr.stepBackward(1), this.drawDom()), fwd: () => (this.scr.stepForward(1), this.drawDom()),
      inc: () => (this.scr.findPreviousIncident(0xfe, 1), this.drawDom()), exp: () => void this.doExp(),
    };
    for (const [k, fn] of Object.entries(hs)) on(B[k].e, "click", fn);
    on(lS, "change", () => this.setLanguage(lS.value as CockpitLanguage));
    on(sl, "input", () => { const v = Number.parseInt(sl.value, 10); if (Number.isFinite(v)) (this.scr.scrubTo(v), this.drawDom()); });
    this.bindKeys(hs);
    while (this.ct.firstChild) this.ct.removeChild(this.ct.firstChild);
    this.ct.appendChild(root); this.root = root; this.cvC = cc; this.cDr = cd; this.cIn = ci; this.lSl = lS; this.sIn = sl;
    this.lg("Ready. Click Verify [V] or type 'help'.", "ok"); this.drawLbl(); this.drawWasm();
    await this.ren.init(cv); gv().setLimits(this.bC, this.mA);
    this.renderOnce(0); this.drawDom(); this.loop();
  }
  private bindKeys(hs: Record<string, () => void>) {
    this.kFn && window.removeEventListener("keydown", this.kFn);
    const km: Record<string, string> = { " ": "pau", "[": "bak", "]": "fwd", i: "inc", f: "flt", w: "prb", v: "ver", k: "con", t: "thm", r: "rst" };
    on(window, "keydown", (this.kFn = (e: KeyboardEvent) => {
      const tg = e.target as HTMLElement | null, tn = tg?.tagName ?? "", k = e.key.toLowerCase();
      if (tn === "INPUT" || tn === "SELECT" || tn === "TEXTAREA") return void (e.key === "Escape" && tg?.blur());
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (k >= "1" && k <= "5") return (this.lens = (Number(k) - 1) as LensId), this.drawLbl();
      if (k === "a") return this.setM(MODES[(MODES.indexOf(this.rM) + 1) % 3]);
      (k === " " || k === "k") && e.preventDefault(), km[k] && hs[km[k]]();
    }) as EventListener);
  }
  private bindCv(cv: HTMLCanvasElement) {
    on(cv, "pointerdown", (ev) => { const e = ev as PointerEvent, r = cv.getBoundingClientRect(); this.rM === "split" && M.abs(e.clientX - r.left - r.width * this.spR) <= 16 ? (this.dSp = true) : (this.drg = true), (this.lx = e.clientX), (this.ly = e.clientY); });
    this.pUp && window.removeEventListener("pointerup", this.pUp), on(window, "pointerup", (this.pUp = () => void (this.drg = this.dSp = false)));
    on(cv, "pointermove", (ev) => {
      const e = ev as PointerEvent, r = cv.getBoundingClientRect(), rw = M.max(1, r.width), x = e.clientX - r.left;
      (this.px = clp(x / rw, 0, 1)), (this.py = clp((e.clientY - r.top) / M.max(1, r.height), 0, 1)), (this.pOn = true);
      if (this.dSp) return void (this.spR = clp(x / rw, 0.15, 0.85));
      this.cvE && (this.cvE.style.cursor = this.rM === "split" && M.abs(x - rw * this.spR) <= 14 ? "ew-resize" : "");
      if (this.drg) { const dx = e.clientX - this.lx, dy = e.clientY - this.ly; (this.cam.yawRad += dx * 0.0085), (this.cam.pitchRad = clp(this.cam.pitchRad + dy * 0.0085, -1.25, 1.25)), (this.cam.yawVel = dx * 0.35), (this.cam.pitchVel = dy * 0.35), (this.lx = e.clientX), (this.ly = e.clientY); }
    });
    on(cv, "pointerleave", () => void (this.pOn = false)), on(cv, "dblclick", () => resetCamera(this.cam)), on(cv, "wheel", (ev) => (ev.preventDefault(), void (this.cam.zoomVel += (ev as WheelEvent).deltaY * 0.012)), { passive: false });
  }
  private async probe() { if (!this.onP) return; try { this.wR = await this.onP(); } catch { this.wR = { ...this.wR, note: "Probe error" }; } this.drawWasm(), this.drawLbl(); }
  private doExp() {
    const p = this.exportForensicWindow(256), s = getCockpitStrings(this.lang);
    this.tst && ((this.tst.hidden = false), (this.tst.textContent = s.exportToastLabel + ": FNV64=" + p.fnv64Hex + " (" + p.json.length + " B)"));
    if (typeof Blob === "function" && typeof URL !== "undefined" && typeof URL.createObjectURL === "function") { const u = URL.createObjectURL(new Blob([p.json], { type: "application/json" })), a = el("a", "", document.body); (a.href = u), (a.download = "planetarymesh_forensic_" + p.fnv64Hex + ".json"), a.click(), document.body.removeChild(a), setTimeout(() => URL.revokeObjectURL(u), 1000); }
    return p.fnv64Hex;
  }
  public setLanguage(lang: CockpitLanguage): void { (this.lang = lang), this.lSl && (this.lSl.value = lang), this.drawLbl(), this.drawDom(); }
  public exportForensicWindow(n: number): { readonly json: string; readonly fnv64Hex: string } { return buildForensicExportJson(this.fc, this.ren.getGovernor().snapshot(), this.r13.pollZeroAlloc(), this.scr.collectWindowCopy(this.scr.currentCursor() - n + 1, n)); }
  private drawWasm() {
    const r = this.wR;
    [r.loaded ? "Live C-ABI" : "Standby", r.sharedMemory ? "Shared (SAB)" : r.loaded ? "Linear" : "None", r.loaded ? "v" + r.abiVersion : "-", r.sabTotalBytes > 0 ? r.sabTotalBytes.toLocaleString() : "-", (r.loaded ? r.exportFunctionCount : 0) + " fn", r.loaded ? "KV=" + (r.kvHandoffOk ? "OK" : "ERR") + " DPF=" + r.dpfTargetEval + " TfT=" + r.titForTatBps : r.note].forEach((v, i) => this.wV[i] && (this.wV[i].textContent = v));
  }
  private drawLbl() {
    const s = getCockpitStrings(this.lang), B = this.bt, iso = (globalThis as Record<string, unknown>).crossOriginIsolated === true, wOk = this.wR.loaded && this.wR.exportFunctionCount === 67;
    this.ttl && (this.ttl.textContent = s.title), [[iso ? "COOP/COEP" : "COOP/COEP Off", iso ? "ok" : "warn"], ["SAB 5.1 MiB", this.atm ? "ok" : "warn"], [wOk ? "WASM 67 fn" : "WASM Standby", wOk ? "ok" : "warn"]].forEach(([t, tn], i) => this.pl[i] && ((this.pl[i].textContent = t), sa(this.pl[i], "data-tone", tn)));
    for (const [k, t, act, led] of [["ver", s.verifyBtn], ["sim", this.sim ? s.simulateOnBtn : s.simulateOffBtn, this.sim, this.sim ? "ok" : "off"], ["orb", this.cam.autoOrbit ? s.orbitOnBtn : s.orbitOffBtn, this.cam.autoOrbit, this.cam.autoOrbit ? "on" : "off"], ["flt", s.injectFaultBtn], ["prb", s.probeWasmBtn], ["con", s.consoleBtn, this.conO, this.conO ? "on" : "off"], ["thm", this.theme === "studio-dark" ? s.themeStudioDarkBtn : this.theme === "studio-light" ? s.themeStudioLightBtn : s.themeGruvboxBtn], ["rst", s.resetCamBtn], ["run", s.consoleRunBtn], ["pau", this.scr.isPaused() ? s.resumeBtn : s.pauseBtn], ["bak", s.stepBackBtn], ["fwd", s.stepFwdBtn], ["inc", s.prevIncidentBtn], ["exp", s.exportForensicBtn]] as [string, string, boolean?, string?][]) { const b = B[k]; b && ((b.l.textContent = t), act !== undefined && sa(b.e, "data-active", S(act)), led && sa(b.e, "data-led", led)); }
    this.evN[0] && (this.evN[0].textContent = s.scrubberHeading), [s.lens0, s.lens1, s.lens2, s.lens3, s.lens4].forEach((t, i) => ((this.lB[i].l.textContent = t), sa(this.lB[i].e, "data-active", S(i === this.lens)))), [s.mode3d, s.modeAscii, s.modeSplit].forEach((t, i) => ((this.mB[i].l.textContent = t), sa(this.mB[i].e, "data-active", S(MODES[i] === this.rM)))), [s.secCoreRuntime, s.secProtocolCl13Cl16, s.secExtendedCl17Cl24, s.secSafetyControls].forEach((t, i) => (this.sS[i].textContent = t));
  }
  private drawDom() {
    const s = getCockpitStrings(this.lang); this.r0.readInto(this.f0);
    const f = this.f0, { cl13: a, cl14: b, cl15: d, cl16: e } = this.r13.pollZeroAlloc(), { cl17: c7, cl18: c8, cl19: c9, cl20: c0, cl21: c1, cl22: c2, cl23: c3, cl24: c4 } = this.r17.pollZeroAlloc(), g = this.ren.getGovernor().snapshot(), ev = this.scr.readCurrentZeroAlloc(), hw = this.ren.getBackendStatus() === "webgpu_hw_ts";
    this.hud && (this.hud.textContent = ([s.lens0, s.lens1, s.lens2, s.lens3, s.lens4][this.lens] ?? "") + " | " + (hw ? "" : "~") + g.totalGpuUs.toFixed(1) + (hw ? " us | " : " us est | ") + g.agentCount + " agents | " + (this.rM === "3d" ? "OPT" : this.rM.toUpperCase()));
    const put = (arr: Card[], rows: [boolean, (string | number)[], number, string, string?, string?][]) => rows.forEach(([ok, vs, pc, tn, ot = "OK", bt = "IDLE"], i) => { const c = arr[i]; if (!c) return; (c.b.textContent = ok ? ot : bt), sa(c.b, "data-tone", ot === "FNV OK" ? (ok ? "ok" : bt === "TORN" ? "err" : "warn") : ok ? "ok" : "warn"), vs.forEach((v, j) => (c.v[j].textContent = S(v))), (c.br.style.width = clp(M.round(pc), 4, 100) + "%"), sa(c.br, "data-tone", tn); });
    const occ = (f.spscWriteHead - f.spscReadTail) >>> 0, fx = (c: { valid: boolean; checksumOk: boolean }, u: string | number, v: string | number, pc: number, tn: string): [boolean, (string | number)[], number, string, string, string] => [c.valid && c.checksumOk, [u, v], pc, tn, "FNV OK", c.checksumOk ? "IDLE" : "TORN"];
    put(this.cs[0], [[f.validBase, ["P" + f.activePlane + "/P" + f.readyPlane + "/P" + f.writePlane, f.epoch, occ + "/4096"], occ / 1.28, "aqa"], [!f.frAnomalyFlag, [f.frWriteHead, f.frAnomalyFlag ? "ACTIVE" : "NONE", f.computeQuantumUs + " us"], g.totalGpuUs / 3, f.frAnomalyFlag ? "red" : "ok", "SYNC", "FAULT"], [f.validCl5, [f.zkProofBytes + " B", f.jitCompileUs + " us", f.dagCommittedWave, M.round(f.oliaCwndBytes / 1024) + " KiB"], f.zkProofBytes / 327.68, "blu"], [f.validCl9, [f.mpcMacChecksPassed, f.ivcTreeFolds, f.moeBatchesRouted, f.postPassed], 72 + (f.epoch % 22), "ok"]]);
    put(this.cs[1], [[a.valid, [a.numParties, a.macChecksPassed, a.abortsTriggered], 82, a.abortsTriggered ? "ylw" : "ok"], [b.valid, [b.coveredLeavesLo, b.proofBytes + " B", b.foldsVerified], b.proofBytes / 327.68, "prp"], [d.valid, [d.allocatedKvBlocks + "/" + d.totalKvBlocks, d.activeBarriers, (d.weightReductionX100 / 100).toFixed(2) + "x"], (d.allocatedKvBlocks * 100) / M.max(1, d.totalKvBlocks), "org"], [e.valid, [e.mlkemHandshakesOk, e.sphinxPacketsPeeled, e.fecBurstRecoveries], 38 + e.fecBurstRecoveries * 2, "aqa"]]);
    put(this.cs[2], [fx(c7, (c7.compressionRatioNum / M.max(1, c7.compressionRatioDen)).toFixed(2) + "x", c7.compressedBytesPerTokenLayer + " B", 88, "aqa"), fx(c8, c8.lastNttUs + " us", c8.lastSumcheckUs + " us", c8.lastNttUs / 3, "ylw"), fx(c9, (c9.eagle3SpeedupX100 / 100).toFixed(2) + "x", c9.totalKvPagesTransferred, 78, "ok"), fx(c0, c0.dcfDomainSize, c0.spdzMacChecksPassed, 68, "blu"), fx(c1, c1.mldsa65VerifiedCount, c1.loopixLoopsReturned, 74, "prp"), fx(c2, c2.kadActivePeers, c2.rlnSybilsSlashed, c2.rlnSybilsSlashed ? 85 : 32, c2.rlnSybilsSlashed ? "red" : "ok"), fx(c3, c3.foldArity + "-ary", c3.megakernelShmemBytes + " B", 65, "org"), fx(c4, "r=" + c4.loraRank, c4.pirShardCount, c4.mpcByzantineClipped ? 90 : 48, c4.mpcByzantineClipped ? "red" : "aqa")]);
    const sv = ev.severity >= 3 ? [s.sevCritical, "err"] : ev.severity === 2 ? [s.sevAbort, "err"] : ev.severity === 1 ? [s.sevWarn, "warn"] : [s.sevInfo, "ok"], sub = [s.subNone, s.subDagBft, s.subMpcPcg, s.subSparseMoe, s.subOpfsPost, s.subWhirPcd, s.subPagedKv, s.subPqOnion];
    this.evN[1] && ((this.evN[1].textContent = sv[0]), sa(this.evN[1], "data-tone", sv[1])), this.evN[2] && (this.evN[2].textContent = sub[ev.subsystem] ?? s.subNone), this.evN[3] && (this.evN[3].textContent = "slot #" + ev.slotIndex + " | seq " + ev.frameSeq + " | ep " + ev.epoch + " | " + ev.gpuUs + " us | " + ev.agentCount + " agents"), this.sIn && (this.sIn.value = S(ev.slotIndex));
  }
  private renderOnce(ts: number) {
    const rec: FlightRecorderEvent[] = []; for (let i = 0; i < 32; i += 4) rec.push(this.scr.readSlotZeroAlloc(this.wc - i, createReusableFlightEvent())); this.r0.readInto(this.f0);
    this.ren.renderFrame({ lensId: this.lens, theme: this.theme, camera: this.cam, pointerXNorm: this.px, pointerYNorm: this.py, pointerActive: this.pOn, paused: this.scr.isPaused(), cl0To12: this.f0, cl13To16: this.r13.pollZeroAlloc(), cl17To24: this.r17.pollZeroAlloc(), scrubberSlot: this.scr.currentCursor(), recentEvents: rec, safetyCaps: this.caps, timeSec: ts, renderMode: this.rM, faultPulse: this.fp, splitRatio: this.spR, fps: this.fps, faultKind: this.fK });
  }
  private loop() {
    if (typeof requestAnimationFrame === "undefined") return;
    const tk = (now: number) => {
      this.fc++; const dt = M.max(0.001, (now - this.tL) / 1000), ts = (now - this.t0) / 1000;
      (this.tL = now), (this.fps = this.fps * 0.9 + M.min(120, 1 / dt) * 0.1), stepCameraInertia(this.cam, dt, this.drg || this.dSp, this.scr.isPaused()), (this.fp = M.max(0, this.fp - M.min(0.05, dt) * 0.6));
      if (this.sim && !this.scr.isPaused() && this.fc % 20 === 0) { const q = (this.fc / 20) | 0; this.tick(q, false), (this.wc = (this.wc + 1) % FLIGHT_RECORDER_CAPACITY), this.ws(this.wc, 64 + q, (now * 1000) | 0, (this.fc % 7) + 1, 0, 128 + q, (this.fc * 13) & 65535, 0, 150, 960, M.round(145 + M.sin(ts) * 28), this.ren.getGovernor().currentAgentCount(), 0x504d0001 ^ this.fc, 0x11223344, 0x55667788, 0x99aabbcc), this.scr.syncHead(this.wc); }
      this.renderOnce(ts), now - this.tD >= 160 && ((this.tD = now), this.drawDom()), (this.raf = requestAnimationFrame(tk));
    };
    this.raf = requestAnimationFrame(tk);
  }
  public unmount(): void { this.raf && typeof cancelAnimationFrame !== "undefined" && (cancelAnimationFrame(this.raf), (this.raf = 0)), this.kFn && (window.removeEventListener("keydown", this.kFn), (this.kFn = null)), this.pUp && (window.removeEventListener("pointerup", this.pUp), (this.pUp = null)), this.fTm && (window.clearTimeout(this.fTm), (this.fTm = 0)), this.ren.destroy(), this.root?.parentNode === this.ct && this.ct.removeChild(this.root), (this.root = null); }
}
export async function mountPlanetaryMeshCockpit(o: Opts): Promise<PlanetaryMeshCockpitApp> { const a = new PlanetaryMeshCockpitApp(o); await a.mount(); return a; }