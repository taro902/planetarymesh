const S = String;
import { createDefaultCamera, resetCamera, stepCameraInertia, type OrbitCameraState } from "./camera_math.js";
import { createReusableFlightEvent, FLIGHT_RECORDER_CAPACITY, FlightRecorderScrubber, FlightSubsystem, type FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import { buildForensicExportJson } from "./forensic_export.js";
import { getCockpitStrings, type CockpitI18nStrings } from "./i18n_6lang.js";
import { COCKPIT_LENSES, type LensId } from "./lenses.js";
import {
  CL3_FR_WRITE_HEAD, SAB_MAGIC_BASE, SAB_MAGIC_CL5, SAB_MAGIC_CL9,
  SabTelemetryReader, createEmptyTelemetryFrame, type TelemetryFrame,
} from "./sab_cl0_cl12_reader.js";
import { CL13_MAGIC, CL14_MAGIC, CL15_MAGIC, CL16_MAGIC, SabCl13Cl16Reader } from "./sab_cl13_cl16_reader.js";
import {
  CL17_MAGIC, CL18_MAGIC, CL19_MAGIC, CL20_MAGIC, CL21_MAGIC, CL22_MAGIC, CL23_MAGIC, CL24_MAGIC,
  SabCl17Cl24Reader, writeCl17To24LineWithChecksum,
} from "./sab_cl17_cl24_reader.js";
import { createDefaultSafetyCaps, encodeSafetyCapsSpscCommand, SAFETY_LIMITS, type DeviceSafetyCaps } from "./safety_controls.js";
import { WebGpuCockpitRenderer } from "./webgpu_cockpit_renderer.js";
import type { CockpitLanguage, CockpitMountOptions, CockpitTheme, RenderViewportMode, WasmProbeReport } from "./webgpu_types.js";

const NS = "http:" + "/" + "/www.w3.org/2000/svg";
const MODES: readonly RenderViewportMode[] = ["3d", "ascii", "split"];
const CHIPS = ["help", "probe", "sab", "fault", "lens 3", "mode split", "export", "clear"];
const CORE_S: readonly [string, readonly string[]][] = [
  ["CL0-CL2 Planes", ["R/M/W", "Epoch", "SPSC Occ"]], ["CL3-CL4 Sched", ["FR Head", "Anomaly", "Quantum"]],
  ["CL5-CL8 Ext", ["ZK Bytes", "JIT us", "DAG Wave", "OLIA cwnd"]], ["CL9-CL12 Core", ["MAC OK", "IVC Folds", "MoE Batch", "PoST OK"]],
];
const PROTO_S: readonly [string, readonly string[]][] = [
  ["CL13 PCG-MPC", ["Parties", "MAC OK", "Aborts"]], ["CL14 HyperNova", ["Leaves", "Proof B", "Folds"]],
  ["CL15 Ternary KV", ["KV Used", "Barriers", "Wt Red."]], ["CL16 PQ-Onion", ["ML-KEM", "Peeled", "FEC Rec"]],
];
const EXT_S: readonly [string, readonly string[]][] = [
  ["CL17 MLA Latent", ["Ratio", "Bytes/L"]], ["CL18 Prover", ["NTT us", "SC us"]],
  ["CL19 EAGLE-3", ["Speedup", "KV Xfer"]], ["CL20 MPC-FSS", ["DCF Dom", "MAC OK"]],
  ["CL21 PQ-Sig", ["ML-DSA", "Loops"]], ["CL22 RLN-DHT", ["Peers", "Slashed"]],
  ["CL23 Lattice", ["Arity", "Shmem B"]], ["CL24 LoRA/PIR", ["Rank", "Shards"]],
];
interface Card { b: HTMLSpanElement; v: HTMLSpanElement[]; }
interface Btn { e: HTMLButtonElement; l: HTMLSpanElement; }

const el = <K extends keyof HTMLElementTagNameMap>(t: K, c?: string, tx?: string, p?: Node): HTMLElementTagNameMap[K] => {
  const n = document.createElement(t);
  if (c) n.className = c;
  if (tx !== undefined) n.textContent = tx;
  p?.appendChild(n);
  return n;
};
const sa = (n: Element, k: string, v: string): void => n.setAttribute(k, v);
const mkBtn = (p: HTMLElement, c: string, l: string, k?: string, led = false, vr?: string): Btn => {
  const e = el("button", c, undefined, p); e.type = "button";
  if (vr) sa(e, "data-variant", vr);
  if (led) sa(el("span", "pm-led", undefined, e), "aria-hidden", "true");
  const sp = el("span", undefined, l, e);
  if (k) sa(el("kbd", "pm-kbd", k, e), "aria-hidden", "true");
  return { e, l: sp };
};
const mkSec = (p: HTMLElement, id: string, bt: string, sp: readonly [string, readonly string[]][]): { s: HTMLSpanElement; c: Card[] } => {
  const d = el("details", "pm-section", undefined, p); d.open = true; sa(d, "data-pm-section", id);
  const sm = el("summary", undefined, undefined, d), st = el("span", undefined, undefined, sm);
  el("span", "pm-badge pm-mono", bt, sm);
  const gr = el("div", "pm-card-grid", undefined, el("div", "pm-section-body", undefined, d));
  const c = sp.map(([ct, ks]) => {
    const cd = el("div", "pm-cl-card", undefined, gr), hd = el("div", "pm-cl-head", undefined, cd);
    el("span", "pm-cl-title", ct, hd);
    const b = el("span", "pm-badge", "IDLE", hd);
    const v = ks.map((k) => { const rw = el("div", "pm-kv", undefined, cd); el("span", "pm-k", k, rw); return el("span", "pm-v pm-num", "0", rw); });
    return { b, v };
  });
  return { s: st, c };
};

export class PlanetaryMeshCockpitApp {
  private readonly ct: HTMLElement;
  private readonly i32: Int32Array;
  private readonly atm: boolean;
  private readonly ren: WebGpuCockpitRenderer;
  private readonly r0: SabTelemetryReader;
  private readonly f0: TelemetryFrame;
  private readonly r13: SabCl13Cl16Reader;
  private readonly r17: SabCl17Cl24Reader;
  private readonly scr: FlightRecorderScrubber;
  private readonly hl: boolean;
  private readonly cam: OrbitCameraState;
  private readonly caps: DeviceSafetyCaps;
  private readonly onProbe: (() => Promise<WasmProbeReport>) | null;
  private lang: CockpitLanguage;
  private theme: CockpitTheme;
  private lens: LensId = 0;
  private rMode: RenderViewportMode = "3d";
  private sim: boolean;
  private conOpen = false;
  private wRep: WasmProbeReport;
  private bCap = 300;
  private mAgt = 16384;
  private root: HTMLDivElement | null = null;
  private cvCard: HTMLDivElement | null = null;
  private hud: HTMLDivElement | null = null;
  private toast: HTMLDivElement | null = null;
  private conDr: HTMLDivElement | null = null;
  private conLg: HTMLDivElement | null = null;
  private conIn: HTMLInputElement | null = null;
  private lSel: HTMLSelectElement | null = null;
  private sIn: HTMLInputElement | null = null;
  private ttl: HTMLHeadingElement | null = null;
  private pills: HTMLSpanElement[] = [];
  private btns: Record<string, Btn> = {};
  private lB: Btn[] = [];
  private mB: Btn[] = [];
  private sS: HTMLSpanElement[] = [];
  private wV: HTMLSpanElement[] = [];
  private evN: HTMLSpanElement[] = [];
  private cC: Card[] = [];
  private pC: Card[] = [];
  private eC: Card[] = [];
  private raf = 0;
  private fc = 0;
  private wc = 64;
  private flt = 0;
  private fp = 0;
  private fTmr = 0;
  private t0 = 0;
  private tL = 0;
  private tDom = 0;
  private drg = false;
  private lx = 0;
  private ly = 0;
  private px = 0.5;
  private py = 0.5;
  private pOn = false;
  private kFn: ((ev: KeyboardEvent) => void) | null = null;

  public constructor(opts: CockpitMountOptions) {
    this.ct = opts.container;
    this.i32 = new Int32Array(opts.sab);
    this.atm = typeof SharedArrayBuffer === "function" && opts.sab instanceof SharedArrayBuffer;
    this.hl = opts.headless === true;
    this.lang = opts.language ?? "en";
    this.theme = opts.theme ?? "dark";
    this.sim = opts.seedDemoTelemetry !== false;
    this.onProbe = opts.onProbeWasm ?? null;
    this.wRep = opts.wasmReport ?? { loaded: false, sharedMemory: false, abiVersion: 0, sabTotalBytes: 0, exportFunctionCount: 0, kvHandoffOk: false, titForTatBps: 0, dpfTargetEval: 0, note: "Not loaded" };
    this.ren = new WebGpuCockpitRenderer(this.hl, opts.shaderBaseUrl ?? "/shaders");
    this.r0 = new SabTelemetryReader(opts.sab); this.f0 = createEmptyTelemetryFrame();
    this.r13 = new SabCl13Cl16Reader(opts.sab); this.r17 = new SabCl17Cl24Reader(opts.sab);
    this.scr = new FlightRecorderScrubber(opts.sab);
    this.cam = createDefaultCamera(); this.caps = createDefaultSafetyCaps();
  }

  private st(i: number, v: number): void { if (this.atm) Atomics.store(this.i32, i, v | 0); else this.i32[i] = v | 0; }
  private ws(sl: number, q: number, ts: number, sub: number, sev: number, ep: number, nid: number, ec: number, ma: number, mb: number, gu: number, ac: number, d0: number, d1: number, d2: number, d3: number): void {
    this.scr.writeSlot(sl, { frameSeq: q, timestampUsLo: ts >>> 0, timestampUsHi: 0, subsystem: sub, severity: sev, epoch: ep, nodeId: nid, errorCode: ec, metricA: ma, metricB: mb, gpuUs: gu, agentCount: ac, digest0: d0 >>> 0, digest1: d1 >>> 0, digest2: d2 >>> 0, digest3: d3 >>> 0 });
  }

  private seed(): void {
    this.tickSab(1, false);
    for (let i = 0; i < 64; i += 1) {
      const sub = (i % 7) + 1, sev = i === 18 || i === 44 ? 3 : i === 29 || i === 55 ? 2 : i % 11 === 0 ? 1 : 0;
      this.ws(i, i + 1, 100000 + i * 16667, sub, sev, 100 + (i >> 2), (i * 19 + 7) & 0xffff, sev >= 2 ? 0x100 + sub : 0, 120 + (i % 9) * 18, 960 + (i % 7) * 52, 138 + (sev >= 1 ? 92 : (i % 6) * 12), Math.max(4096, 16384 - (sev >= 2 ? 3072 : 0)), 0x504d0000 + i * 31, 0x9e3779b9 ^ (i * 17), 0x85ebca6b + sub * 13, 0xc2b2ae35 ^ sev);
    }
    this.wc = 64; this.st(CL3_FR_WRITE_HEAD, 64); this.scr.syncHead(63);
  }

  private tickSab(q: number, spk: boolean): void {
    const ep = 128 + q, fc = this.flt, psw = (q % 3) | (((q + 1) % 3) << 2) | (((q + 2) % 3) << 4) | 64 | ((ep & 0x01ffffff) << 7);
    const lines: [number, number[]][] = [
      [0, [SAB_MAGIC_BASE, 1, psw]], [32, [64 + q * 3]], [64, [42 + q * 3]], [96, [this.wc, 0, spk || fc > 0 ? 1 : 0]], [130, [spk ? 3800 : 7600]],
      [160, [SAB_MAGIC_CL5, 0x3f, ep, 1, 24832, 32]], [192, [0x41a2b3c4, 0, 420 + (q % 14) * 5, ep, 4, 16]],
      [224, [ep, 44 + (q >> 1), 960 + q * 4, 11, fc]], [256, [12582912, 2048 + q * 12, 1, 131072, 12, 2 + fc]],
      [288, [SAB_MAGIC_CL9, 1, 4, 0, 0, 4096 + q * 8, fc]], [320, [256 + q, 64 + (q >> 2), 64, 0, 0, 0, 25624]],
      [352, [80 + q, 10240 + q * 64, 0, 0, 0, 0, 0, 0, 14200 + (q % 11) * 180]], [390, [96 + Math.floor(q / 3), 0, 3900, 0, 96]],
      [416, [CL13_MAGIC, 1, 16, 15, 64, 12, 32, 8192, 4096 + q, 4095 + q, fc, fc > 0 ? 5 : -1, 1, 128, 32768, 4194304]],
      [448, [CL14_MAGIC, 1, 18, 4, 3, 20, 4, 256 + q, 25624, 192, 5, 64 + q, fc, 24]],
      [480, [CL15_MAGIC, 1, 5, 16, 16, 8192, 2410 + (q % 200), 18, 632, 2844, 1, 4, 4096, 512]],
      [512, [CL16_MAGIC, 1, 24 + (q >> 3), 8 + (q >> 4), 3, 1840 + q * 5, 1, 8, 12, 14 + fc, 1240 + q, 610 + q]],
    ];
    for (const [o, ws] of lines) ws.forEach((v, i) => this.st(o + i, v));
    const ex: [number, number, number[]][] = [
      [544, CL17_MAGIC, [128, 512, 64, 1152, 2844, 100, 95, 16, 671, 32, 4, 64, 1152, 190, 340, 179, 1, 4, 4, 12]],
      [576, CL18_MAGIC, [16384, 14, 64, 14, 32, 16384, 14, 64, 16, 2, 12 + q, 1, 184 + (q % 9), 92 + (q % 7), 61 + (q % 5), 0x41b2c3d4, 0x19283746, 0x55aa1122, 0x778899aa, ep]],
      [608, CL19_MAGIC, [4, 5, 12582912, 15204352, 57042534, 312, 0, 6, 18, 4, 1, 9, 412 + q, 0, 0, 2, 8, 1152, 1, ep]],
      [640, CL20_MAGIC, [12, 4096, 1, 8, 120 + q, 64, 96, 32, 8192 + q, fc, 64, 4096, 1, 0, 1152, 0x11223344, 0x55667788, 0x99aabbcc, 0xddeeff00, ep]],
      [672, CL21_MAGIC, [184 + q, 42 + (q >> 2), 48 + Math.floor(q / 5), fc, 620 + q, 310, 144, 144, 18, 48, 16777216, 16777216, 0, 1152, 8380417, 1753, 7856, 16, 11, ep]],
      [704, CL22_MAGIC, [20, 3, 248 + (q % 12), 14, 4, 1, ep, 312 + q, 4, fc, fc, 2, fc, 1152, 22, 1, 1, 1, fc > 0 ? 1 : 0, ep]],
      [736, CL23_MAGIC, [6, 1, 8333, 16384, 256, 32, 32, 16, 32, 3329, 256, 64, 128, 16, 65536, 256, 1152, 23, 1, ep]],
      [768, CL24_MAGIC, [16, 1024, 1024, (q >> 3) + 1, 0x71ab3421, 0x1094ef55, 1, 16, fc, 1024, 64, 128, 64, 1, 1152, 24, 1, 1, 4820 + q, ep]],
    ];
    for (const [o, m, ws] of ex) writeCl17To24LineWithChecksum(this.i32, o, m, ws, this.atm);
  }

  public injectChaosFault(): void {
    this.flt += 1; this.fp = 1;
    if (this.cvCard) {
      this.cvCard.removeAttribute("data-fault"); void this.cvCard.offsetWidth; sa(this.cvCard, "data-fault", "true");
      if (this.fTmr) window.clearTimeout(this.fTmr);
      this.fTmr = window.setTimeout(() => this.cvCard?.removeAttribute("data-fault"), 680);
    }
    this.wc = (this.wc + 1) % FLIGHT_RECORDER_CAPACITY;
    this.ws(this.wc, 1000 + this.flt, Math.floor(performance.now() * 1000), (this.flt % 6) + 1, 3, 200 + this.flt, 0x0bad + this.flt, 0x504d, 342, 1620, 318, Math.max(1024, this.ren.getGovernor().currentAgentCount() - 2048), 0xdead0001 ^ this.flt, 0x504d464d, 0xbad0cafe ^ this.wc, 0x1337c0de);
    this.st(96, this.wc); this.st(98, 1); this.scr.syncHead(this.wc);
    if (this.sim) this.tickSab(this.fc + 1, true);
    this.drawDom();
  }

  private logC(t: string, k: "info" | "ok" | "err" | "cmd" = "info"): void {
    if (!this.conLg) return;
    sa(el("div", "pm-con-line", t, this.conLg), "data-t", k);
    while (this.conLg.childElementCount > 48) this.conLg.removeChild(this.conLg.firstChild as Node);
    this.conLg.scrollTop = this.conLg.scrollHeight;
  }

  private setMode(m: RenderViewportMode): void { this.rMode = m; this.drawLbl(); this.drawDom(); }
  private setTheme(th: CockpitTheme): void { this.theme = th; this.root?.setAttribute("data-theme", th); document.documentElement.setAttribute("data-theme", th); this.drawLbl(); }
  private togCon(): void { this.conOpen = !this.conOpen; if (this.conDr) this.conDr.hidden = !this.conOpen; this.drawLbl(); if (this.conOpen) this.conIn?.focus(); }

  private async runCmd(raw: string): Promise<void> {
    const cmd = raw.trim(); if (!cmd) return;
    this.logC("$ " + cmd, "cmd");
    const [op = "", arg = ""] = cmd.toLowerCase().split(/\s+/);
    if (op === "help") this.logC("cmds: help | probe | sab | cl17 | fault | lens 1..5 | mode 3d|ascii|split | theme dark|light | export | clear");
    else if (op === "probe") {
      await this.probe();
      const r = this.wRep;
      this.logC("wasm=" + (r.loaded ? "OK" : "OFF") + " pm_abi_version=" + S(r.abiVersion) + " pm_sab_total_bytes=" + S(r.sabTotalBytes) + " exports=" + S(r.exportFunctionCount) + " shared=" + S(r.sharedMemory) + " kv=" + S(r.kvHandoffOk) + " dpf=" + S(r.dpfTargetEval) + " tft=" + S(r.titForTatBps) + " lat=" + S(r.probeUs ?? 0) + "us", r.loaded ? "ok" : "err");
    } else if (op === "sab" || op === "cl17") {
      const x = this.r17.pollZeroAlloc();
      [x.cl17, x.cl18, x.cl19, x.cl20, x.cl21, x.cl22, x.cl23, x.cl24].forEach((it, i) => {
        this.logC("CL" + S(17 + i) + " magic=0x" + (it.magic >>> 0).toString(16).toUpperCase().padStart(8, "0") + " fnv=" + (it.checksumOk ? "OK" : "TORN") + " valid=" + S(it.valid), it.checksumOk ? "ok" : "err");
      });
    } else if (op === "fault") { this.injectChaosFault(); this.logC("Byzantine/Sybil fault injected (#" + S(this.flt) + ")", "err"); }
    else if (op === "lens") { const n = Number.parseInt(arg, 10); if (n >= 1 && n <= 5) { this.lens = (n - 1) as LensId; this.drawLbl(); this.logC("lens -> " + arg, "ok"); } else this.logC("usage: lens 1..5", "err"); }
    else if (op === "mode") { if (arg === "3d" || arg === "ascii" || arg === "split") { this.setMode(arg); this.logC("mode -> " + arg, "ok"); } else this.logC("usage: mode 3d|ascii|split", "err"); }
    else if (op === "theme") { if (arg === "dark" || arg === "light") { this.setTheme(arg); this.logC("theme -> " + arg, "ok"); } else this.logC("usage: theme dark|light", "err"); }
    else if (op === "export") this.logC("exported FNV64=" + this.doExport(), "ok");
    else if (op === "clear") { while (this.conLg?.firstChild) this.conLg.removeChild(this.conLg.firstChild); }
    else this.logC("unknown cmd: " + op, "err");
  }

  public async mount(): Promise<void> {
    if (this.hl || typeof document === "undefined") return;
    if (this.sim) this.seed();
    this.t0 = this.tL = performance.now();

    const root = el("div", "pm-root"); sa(root, "data-pm-cockpit", "v2"); sa(root, "data-theme", this.theme); sa(document.documentElement, "data-theme", this.theme);
    const hd = el("header", "pm-header", undefined, root), br = el("div", "pm-brand", undefined, hd);
    const svg = document.createElementNS(NS, "svg"); sa(svg, "viewBox", "0 0 24 24"); sa(svg, "class", "pm-logo"); sa(svg, "aria-hidden", "true");
    for (const [t, a] of [["circle", { cx: "12", cy: "12", r: "10", fill: "none", stroke: "currentColor", "stroke-width": "1.6" }], ["ellipse", { cx: "12", cy: "12", rx: "4.5", ry: "10", fill: "none", stroke: "currentColor", "stroke-width": "1.2" }], ["circle", { cx: "12", cy: "12", r: "2.8", fill: "var(--pm-orange)" }]] as const) {
      const n = document.createElementNS(NS, t); for (const [k, v] of Object.entries(a)) sa(n, k, v); svg.appendChild(n);
    }
    br.appendChild(svg);
    this.ttl = el("h1", "pm-title", undefined, br);
    const pl = el("div", "pm-pills", undefined, br);
    this.pills = [el("span", "pm-pill pm-pulse", undefined, pl), el("span", "pm-pill pm-mono", undefined, pl), el("span", "pm-pill pm-mono", "SAB 5.1 MiB", pl), el("span", "pm-pill", undefined, pl), el("span", "pm-pill pm-mono pm-pulse", undefined, pl)];
    const ac = el("div", "pm-actions", undefined, hd);
    const B = this.btns;
    B.sim = mkBtn(ac, "pm-btn", "", undefined, true); B.orb = mkBtn(ac, "pm-btn", "", undefined, true);
    B.flt = mkBtn(ac, "pm-btn", "", "F", false, "danger"); B.prb = mkBtn(ac, "pm-btn", "", "W"); B.con = mkBtn(ac, "pm-btn", "", "K", true);
    const lS = el("select", "pm-select", undefined, ac); sa(lS, "aria-label", "Language");
    for (const [cd, lb] of [["en", "EN"], ["id", "ID"], ["zh", "\u4e2d\u6587"], ["ja", "\u65e5\u672c\u8a9e"], ["es", "ES"], ["de", "DE"]] as const) {
      const o = el("option", undefined, lb, lS); o.value = cd; o.selected = cd === this.lang;
    }
    B.thm = mkBtn(ac, "pm-btn", "", "T");

    const ws = el("div", "pm-workspace", undefined, root), stg = el("div", "pm-stage", undefined, ws), tb = el("div", "pm-toolbar", undefined, stg);
    const tabs = el("nav", "pm-tabs", undefined, tb);
    this.lB = COCKPIT_LENSES.map((ln) => {
      const b = mkBtn(tabs, "pm-tab", "", ln.hotkey); sa(b.e, "data-lens", S(ln.id));
      b.e.addEventListener("click", () => { this.lens = ln.id; this.drawLbl(); });
      return b;
    });
    const mr = el("div", "pm-mode-rail", undefined, tb);
    this.mB = MODES.map((m) => {
      const b = mkBtn(mr, "pm-mode-btn", m.toUpperCase(), m === "split" ? "A" : undefined); sa(b.e, "data-render-mode", m);
      b.e.addEventListener("click", () => this.setMode(m));
      return b;
    });
    B.rst = mkBtn(mr, "pm-mode-btn", "Reset", "R"); sa(B.rst.e, "data-pm-reset-cam", "1");

    const cc = el("div", "pm-canvas-card", undefined, stg), cv = el("canvas", "pm-canvas", undefined, cc); sa(cv, "data-pm-canvas", "active");
    this.hud = el("div", "pm-hud pm-num", undefined, cc); this.bindCv(cv);

    const cd = el("div", "pm-console", undefined, stg); sa(cd, "data-pm-console", "drawer"); cd.hidden = true;
    const ch = el("div", "pm-chips", undefined, el("div", "pm-con-bar", undefined, cd));
    for (const k of CHIPS) { const b = el("button", "pm-chip", k, ch); b.type = "button"; b.addEventListener("click", () => void this.runCmd(k)); }
    this.conLg = el("div", "pm-con-log", undefined, cd); sa(this.conLg, "data-pm-console-log", "output");
    const cf = el("form", "pm-con-form", undefined, cd); el("span", "pm-con-prompt", ">_", cf);
    const ci = el("input", "pm-con-in", undefined, cf); ci.type = "text"; sa(ci, "aria-label", "WASM Console Command"); ci.placeholder = "probe | sab | fault | lens 1..5 | mode split";
    B.run = mkBtn(cf, "pm-btn", "Run"); B.run.e.type = "submit";
    cf.addEventListener("submit", (e) => { e.preventDefault(); const v = ci.value; ci.value = ""; void this.runCmd(v); });

    const wst = el("div", "pm-wasm-strip", undefined, stg); sa(wst, "data-pm-wasm-strip", "live");
    this.wV = ["WASM Status", "Shared Memory", "ABI Version", "SAB Bytes", "Exports", "Probes"].map((wk) => {
      const z = el("div", "pm-stat", undefined, wst); el("span", "pm-stat-k", wk, z); return el("span", "pm-stat-v pm-num", "-", z);
    });

    const rl = el("aside", "pm-rail", undefined, ws);
    const sc0 = mkSec(rl, "cl0-cl12", "128B CL", CORE_S), sc1 = mkSec(rl, "cl13-cl16", "4 CL", PROTO_S), sc2 = mkSec(rl, "cl17-cl24", "FNV-1a", EXT_S);
    this.cC = sc0.c; this.pC = sc1.c; this.eC = sc2.c;
    const sd = el("details", "pm-section", undefined, rl); sd.open = true; sa(sd, "data-pm-section", "safety");
    const ss = el("summary", undefined, undefined, sd), sst = el("span", undefined, undefined, ss); el("span", "pm-badge pm-mono", "SPSC", ss);
    const sb = el("div", "pm-section-body", undefined, sd);
    const sDefs: [string, number, number, number, string, (v: number) => void][] = [
      ["GPU Budget Cap", 100, 300, this.bCap, "us", (v) => { this.bCap = v; this.ren.getGovernor().setLimits(v, this.mAgt); }],
      ["Max Active Agents", 1024, 16384, this.mAgt, "agents", (v) => { this.mAgt = v; this.ren.getGovernor().setLimits(this.bCap, v); }],
      ["VRAM Cap", SAFETY_LIMITS.vramMinMiB, SAFETY_LIMITS.vramMaxMiB, this.caps.maxVramMiB, "MiB", (v) => { this.caps.maxVramMiB = v; this.r0.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.caps)); }],
      ["Thermal Duty", SAFETY_LIMITS.thermalMinPct, SAFETY_LIMITS.thermalMaxPct, this.caps.maxThermalDutyPct, "%", (v) => { this.caps.maxThermalDutyPct = v; this.r0.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.caps)); }],
      ["Bandwidth Cap", SAFETY_LIMITS.bwMinMbps, SAFETY_LIMITS.bwMaxMbps, this.caps.maxBandwidthMbps, "Mbps", (v) => { this.caps.maxBandwidthMbps = v; this.r0.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.caps)); }],
    ];
    for (const [lb, mn, mx, iv, un, fn] of sDefs) {
      const rw = el("div", "pm-slider-row", undefined, sb), sh = el("div", "pm-slider-head", undefined, rw);
      el("span", "pm-k", lb, sh); const ot = el("span", "pm-v pm-num", S(iv) + " " + un, sh);
      const ip = el("input", "pm-range", undefined, rw); ip.type = "range"; ip.min = S(mn); ip.max = S(mx); ip.value = S(iv); sa(ip, "aria-label", lb);
      ip.addEventListener("input", () => { const v = Number.parseInt(ip.value, 10); ot.textContent = S(v) + " " + un; fn(v); });
    }
    this.sS = [sc0.s, sc1.s, sc2.s, sst];

    const dk = el("footer", "pm-deck", undefined, root); sa(dk, "data-pm-deck", "flight-recorder");
    const dt = el("div", "pm-deck-top", undefined, dk), er = el("div", "pm-ev", undefined, dt);
    this.evN = [el("span", "pm-k", undefined, er), el("span", "pm-badge", "INFO", er), el("span", "pm-badge", "Core", er), el("span", "pm-mono", undefined, er)];
    this.toast = el("div", "pm-toast pm-mono", undefined, dt); sa(this.toast, "data-pm-toast", "export"); sa(this.toast, "role", "status"); this.toast.hidden = true;
    const sl = el("input", "pm-range", undefined, dk); sl.type = "range"; sl.min = "0"; sl.max = S(FLIGHT_RECORDER_CAPACITY - 1); sl.value = "0"; sa(sl, "aria-label", "Flight Recorder Slot");
    const dc = el("div", "pm-deck-ctrl", undefined, dk);
    B.pau = mkBtn(dc, "pm-btn", "", "Space"); B.bak = mkBtn(dc, "pm-btn", "", "["); B.fwd = mkBtn(dc, "pm-btn", "", "]");
    B.inc = mkBtn(dc, "pm-btn", "", "I"); B.exp = mkBtn(dc, "pm-btn", "", undefined, false, "primary");

    const cl = (k: string, fn: () => void): void => B[k].e.addEventListener("click", fn);
    cl("sim", () => { this.sim = !this.sim; this.drawLbl(); });
    cl("orb", () => { this.cam.autoOrbit = !this.cam.autoOrbit; this.drawLbl(); });
    cl("flt", () => this.injectChaosFault());
    cl("prb", () => void this.probe());
    cl("con", () => this.togCon());
    cl("rst", () => resetCamera(this.cam));
    cl("thm", () => this.setTheme(this.theme === "dark" ? "light" : "dark"));
    cl("pau", () => { if (this.scr.isPaused()) this.scr.resume(); else this.scr.pause(); this.drawLbl(); });
    cl("bak", () => { this.scr.stepBackward(1); this.drawDom(); });
    cl("fwd", () => { this.scr.stepForward(1); this.drawDom(); });
    cl("inc", () => { this.scr.findPreviousIncident(0xfe, 1); this.drawDom(); });
    cl("exp", () => { this.doExport(); });
    lS.addEventListener("change", () => this.setLanguage(lS.value as CockpitLanguage));
    sl.addEventListener("input", () => { const v = Number.parseInt(sl.value, 10); if (Number.isFinite(v)) { this.scr.scrubTo(v); this.drawDom(); } });

    this.bindKeys();
    while (this.ct.firstChild) this.ct.removeChild(this.ct.firstChild);
    this.ct.appendChild(root);
    this.root = root; this.cvCard = cc; this.conDr = cd; this.conIn = ci; this.lSel = lS; this.sIn = sl;
    this.logC("WASM/SAB Console ready. Type 'help' or click a chip.", "ok");
    this.drawLbl(); this.drawWasm();
    await this.ren.init(cv); this.ren.getGovernor().setLimits(this.bCap, this.mAgt);
    this.renderOnce(0); this.drawDom(); this.loop();
  }

  private bindKeys(): void {
    if (this.kFn) window.removeEventListener("keydown", this.kFn);
    this.kFn = (e: KeyboardEvent): void => {
      const tg = e.target as HTMLElement | null, tn = tg?.tagName ?? "";
      if (tn === "INPUT" || tn === "SELECT" || tn === "TEXTAREA") { if (e.key === "Escape") tg?.blur(); return; }
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const k = e.key.toLowerCase();
      if (k >= "1" && k <= "5") { this.lens = (Number(k) - 1) as LensId; this.drawLbl(); }
      else if (k === "a") this.setMode(MODES[(MODES.indexOf(this.rMode) + 1) % 3]);
      else if (e.key === " ") { e.preventDefault(); if (this.scr.isPaused()) this.scr.resume(); else this.scr.pause(); this.drawLbl(); }
      else if (e.key === "[") { this.scr.stepBackward(1); this.drawDom(); }
      else if (e.key === "]") { this.scr.stepForward(1); this.drawDom(); }
      else if (k === "i") { this.scr.findPreviousIncident(0xfe, 1); this.drawDom(); }
      else if (k === "f") this.injectChaosFault();
      else if (k === "w") void this.probe();
      else if (k === "k") { e.preventDefault(); this.togCon(); }
      else if (k === "t") this.setTheme(this.theme === "dark" ? "light" : "dark");
      else if (k === "r") resetCamera(this.cam);
    };
    window.addEventListener("keydown", this.kFn);
  }

  private bindCv(cv: HTMLCanvasElement): void {
    cv.addEventListener("pointerdown", (e) => { this.drg = true; this.lx = e.clientX; this.ly = e.clientY; });
    window.addEventListener("pointerup", () => { this.drg = false; });
    cv.addEventListener("pointermove", (e) => {
      const r = cv.getBoundingClientRect();
      this.px = Math.max(0, Math.min(1, (e.clientX - r.left) / Math.max(1, r.width)));
      this.py = Math.max(0, Math.min(1, (e.clientY - r.top) / Math.max(1, r.height)));
      this.pOn = true;
      if (this.drg) {
        const dx = e.clientX - this.lx, dy = e.clientY - this.ly;
        this.cam.yawRad += dx * 0.0085; this.cam.pitchRad = Math.max(-1.25, Math.min(1.25, this.cam.pitchRad + dy * 0.0085));
        this.cam.yawVel = dx * 0.35; this.cam.pitchVel = dy * 0.35;
        this.lx = e.clientX; this.ly = e.clientY;
      }
    });
    cv.addEventListener("pointerleave", () => { this.pOn = false; });
    cv.addEventListener("dblclick", () => resetCamera(this.cam));
    cv.addEventListener("wheel", (e) => { e.preventDefault(); this.cam.zoomVel += e.deltaY * 0.012; }, { passive: false });
  }

  private async probe(): Promise<void> {
    if (!this.onProbe) return;
    try { this.wRep = await this.onProbe(); } catch { this.wRep = { ...this.wRep, note: "Probe error" }; }
    this.drawWasm(); this.drawLbl();
  }

  private doExport(): string {
    const p = this.exportForensicWindow(256), s = getCockpitStrings(this.lang);
    if (this.toast) { this.toast.hidden = false; this.toast.textContent = s.exportToastLabel + ": FNV64=" + p.fnv64Hex + " (" + S(p.json.length) + " B)"; }
    if (typeof Blob === "function" && typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
      const u = URL.createObjectURL(new Blob([p.json], { type: "application/json" }));
      const a = el("a", undefined, undefined, document.body); a.href = u; a.download = "planetarymesh_forensic_" + p.fnv64Hex + ".json";
      a.click(); document.body.removeChild(a); setTimeout(() => URL.revokeObjectURL(u), 1000);
    }
    return p.fnv64Hex;
  }

  public setLanguage(lang: CockpitLanguage): void { this.lang = lang; if (this.lSel) this.lSel.value = lang; this.drawLbl(); this.drawDom(); }
  public exportForensicWindow(n: number): { readonly json: string; readonly fnv64Hex: string } {
    return buildForensicExportJson(this.fc, this.ren.getGovernor().snapshot(), this.r13.pollZeroAlloc(), this.scr.collectWindowCopy(this.scr.currentCursor() - n + 1, n));
  }

  private drawWasm(): void {
    const r = this.wRep;
    [r.loaded ? "Verified" : "Fallback", r.sharedMemory ? "Shared (SAB)" : r.loaded ? "Linear" : "None", r.loaded ? "v" + S(r.abiVersion) : "-", r.sabTotalBytes > 0 ? r.sabTotalBytes.toLocaleString() : "-", r.loaded ? S(r.exportFunctionCount) + " fn" : "0 fn", r.loaded ? "KV=" + (r.kvHandoffOk ? "OK" : "ERR") + " DPF=" + S(r.dpfTargetEval) + " TfT=" + S(r.titForTatBps) : r.note].forEach((v, i) => { if (this.wV[i]) this.wV[i].textContent = v; });
  }

  private drawLbl(): void {
    const s = getCockpitStrings(this.lang), B = this.btns, iso = typeof globalThis !== "undefined" && (globalThis as Record<string, unknown>)["crossOriginIsolated"] === true;
    if (this.ttl) this.ttl.textContent = s.title;
    const pl: [string, string][] = [[s.piiFreeBadge, "ok"], [iso ? "COOP/COEP Isolated" : "Fallback Mode", iso ? "ok" : "warn"], ["SAB 5.1 MiB", this.atm ? "info" : "warn"], ["", "info"], [this.wRep.loaded ? "WASM " + S(this.wRep.exportFunctionCount) + " fn" : "WASM Standby", this.wRep.loaded ? "ok" : "warn"]];
    pl.forEach(([t, tn], i) => { if (i !== 3 && this.pills[i]) { this.pills[i].textContent = t; sa(this.pills[i], "data-tone", tn); } });
    const sb = (k: string, t: string, on?: boolean, led?: string): void => {
      const b = B[k]; if (!b) return; b.l.textContent = t;
      if (on !== undefined) sa(b.e, "data-active", S(on));
      if (led !== undefined) sa(b.e, "data-led", led);
    };
    sb("sim", this.sim ? s.simulateOnBtn : s.simulateOffBtn, this.sim, this.sim ? "ok" : "off");
    sb("orb", this.cam.autoOrbit ? s.orbitOnBtn : s.orbitOffBtn, this.cam.autoOrbit, this.cam.autoOrbit ? "on" : "off");
    sb("flt", s.injectFaultBtn); sb("prb", s.probeWasmBtn); sb("con", s.consoleBtn, this.conOpen, this.conOpen ? "on" : "off");
    sb("thm", this.theme === "light" ? s.themeLightBtn : s.themeDarkBtn); sb("rst", s.resetCamBtn); sb("run", s.consoleRunBtn);
    sb("pau", this.scr.isPaused() ? s.resumeBtn : s.pauseBtn); sb("bak", s.stepBackBtn); sb("fwd", s.stepFwdBtn); sb("inc", s.prevIncidentBtn); sb("exp", s.exportForensicBtn);
    if (this.evN[0]) this.evN[0].textContent = s.scrubberHeading;
    [s.lens0, s.lens1, s.lens2, s.lens3, s.lens4].forEach((t, i) => { this.lB[i].l.textContent = t; sa(this.lB[i].e, "data-active", S(i === this.lens)); });
    [s.mode3d, s.modeAscii, s.modeSplit].forEach((t, i) => { this.mB[i].l.textContent = t; sa(this.mB[i].e, "data-active", S(MODES[i] === this.rMode)); });
    [s.secCoreRuntime, s.secProtocolCl13Cl16, s.secExtendedCl17Cl24, s.secSafetyControls].forEach((t, i) => { this.sS[i].textContent = t; });
  }

  private drawDom(): void {
    const s: CockpitI18nStrings = getCockpitStrings(this.lang);
    this.r0.readInto(this.f0);
    const f = this.f0, p = this.r13.pollZeroAlloc(), x = this.r17.pollZeroAlloc(), g = this.ren.getGovernor().snapshot(), ev = this.scr.readCurrentZeroAlloc(), be = this.ren.getBackendStatus();
    if (this.pills[3]) { this.pills[3].textContent = be === "webgpu_hw_ts" ? s.hwTimestampOn : be === "webgpu_ts_pending" ? s.hwTimestampPending : s.hwTimestampFallback; sa(this.pills[3], "data-tone", be === "webgpu_hw_ts" ? "ok" : "info"); }
    if (this.hud) this.hud.textContent = ([s.lens0, s.lens1, s.lens2, s.lens3, s.lens4][this.lens] ?? "") + " | " + (be === "webgpu_hw_ts" ? g.totalGpuUs.toFixed(1) + " us" : "~" + g.totalGpuUs.toFixed(1) + " us est") + " | " + S(g.agentCount) + " agents | " + this.rMode.toUpperCase() + (be === "fallback_2d" ? "" : " \u00b7 WGPU");
    const put = (arr: Card[], rows: [boolean, string, string, string[]][]): void => rows.forEach(([ok, ot, bt, vs], i) => {
      const c = arr[i]; if (!c) return; c.b.textContent = ok ? ot : bt; sa(c.b, "data-tone", ot === "FNV OK" ? (ok ? "ok" : bt === "TORN" ? "err" : "warn") : ok ? "ok" : "warn");
      vs.forEach((v, j) => { c.v[j].textContent = v; });
    });
    put(this.cC, [
      [f.validBase, "OK", "IDLE", ["P" + S(f.activePlane) + "/P" + S(f.readyPlane) + "/P" + S(f.writePlane), S(f.epoch), S((f.spscWriteHead - f.spscReadTail) >>> 0) + "/4096"]],
      [f.frAnomalyFlag === 0, "SYNC", "FAULT", [S(f.frWriteHead), f.frAnomalyFlag > 0 ? "ACTIVE" : "NONE", S(f.computeQuantumUs) + " us"]],
      [f.validCl5, "OK", "IDLE", [S(f.zkProofBytes) + " B", S(f.jitCompileUs) + " us", S(f.dagCommittedWave), S(Math.round(f.oliaCwndBytes / 1024)) + " KiB"]],
      [f.validCl9, "OK", "IDLE", [S(f.mpcMacChecksPassed), S(f.ivcTreeFolds), S(f.moeBatchesRouted), S(f.postPassed)]],
    ]);
    put(this.pC, [
      [p.cl13.valid, "OK", "IDLE", [S(p.cl13.numParties), S(p.cl13.macChecksPassed), S(p.cl13.abortsTriggered)]],
      [p.cl14.valid, "OK", "IDLE", [S(p.cl14.coveredLeavesLo), S(p.cl14.proofBytes) + " B", S(p.cl14.foldsVerified)]],
      [p.cl15.valid, "OK", "IDLE", [S(p.cl15.allocatedKvBlocks) + "/" + S(p.cl15.totalKvBlocks), S(p.cl15.activeBarriers), (p.cl15.weightReductionX100 / 100).toFixed(2) + "x"]],
      [p.cl16.valid, "OK", "IDLE", [S(p.cl16.mlkemHandshakesOk), S(p.cl16.sphinxPacketsPeeled), S(p.cl16.fecBurstRecoveries)]],
    ]);
    const fx = (c: { valid: boolean; checksumOk: boolean }, a: string, b: string): [boolean, string, string, string[]] => [c.valid && c.checksumOk, "FNV OK", c.checksumOk ? "IDLE" : "TORN", [a, b]];
    put(this.eC, [
      fx(x.cl17, (x.cl17.compressionRatioNum / Math.max(1, x.cl17.compressionRatioDen)).toFixed(2) + "x", S(x.cl17.compressedBytesPerTokenLayer) + " B"),
      fx(x.cl18, S(x.cl18.lastNttUs) + " us", S(x.cl18.lastSumcheckUs) + " us"),
      fx(x.cl19, (x.cl19.eagle3SpeedupX100 / 100).toFixed(2) + "x", S(x.cl19.totalKvPagesTransferred)),
      fx(x.cl20, S(x.cl20.dcfDomainSize), S(x.cl20.spdzMacChecksPassed)),
      fx(x.cl21, S(x.cl21.mldsa65VerifiedCount), S(x.cl21.loopixLoopsReturned)),
      fx(x.cl22, S(x.cl22.kadActivePeers), S(x.cl22.rlnSybilsSlashed)),
      fx(x.cl23, S(x.cl23.foldArity) + "-ary", S(x.cl23.megakernelShmemBytes) + " B"),
      fx(x.cl24, "r=" + S(x.cl24.loraRank), S(x.cl24.pirShardCount)),
    ]);
    const sev = ev.severity >= 3 ? [s.sevCritical, "err"] : ev.severity === 2 ? [s.sevAbort, "err"] : ev.severity === 1 ? [s.sevWarn, "warn"] : [s.sevInfo, "ok"];
    const sub: Record<number, string> = { [FlightSubsystem.DagBft]: s.subDagBft, [FlightSubsystem.MpcPcg]: s.subMpcPcg, [FlightSubsystem.SparseMoe]: s.subSparseMoe, [FlightSubsystem.OpfsPost]: s.subOpfsPost, [FlightSubsystem.WhirPcd]: s.subWhirPcd, [FlightSubsystem.PagedKv]: s.subPagedKv, [FlightSubsystem.PqOnion]: s.subPqOnion };
    if (this.evN[1]) { this.evN[1].textContent = sev[0]; sa(this.evN[1], "data-tone", sev[1]); }
    if (this.evN[2]) this.evN[2].textContent = sub[ev.subsystem] ?? s.subNone;
    if (this.evN[3]) this.evN[3].textContent = "slot #" + S(ev.slotIndex) + " | seq " + S(ev.frameSeq) + " | ep " + S(ev.epoch) + " | " + S(ev.gpuUs) + " us | " + S(ev.agentCount) + " agents";
    if (this.sIn) this.sIn.value = S(ev.slotIndex);
  }

  private renderOnce(ts: number): void {
    const rec: FlightRecorderEvent[] = [];
    for (let i = 0; i < 32; i += 4) rec.push(this.scr.readSlotZeroAlloc(this.wc - i, createReusableFlightEvent()));
    this.r0.readInto(this.f0);
    this.ren.renderFrame({ lensId: this.lens, theme: this.theme, camera: this.cam, pointerXNorm: this.px, pointerYNorm: this.py, pointerActive: this.pOn, paused: this.scr.isPaused(), cl0To12: this.f0, cl13To16: this.r13.pollZeroAlloc(), cl17To24: this.r17.pollZeroAlloc(), scrubberSlot: this.scr.currentCursor(), recentEvents: rec, safetyCaps: this.caps, timeSec: ts, renderMode: this.rMode, faultPulse: this.fp });
  }

  private loop(): void {
    if (typeof requestAnimationFrame === "undefined") return;
    const tk = (now: number): void => {
      this.fc += 1; const dt = (now - this.tL) / 1000; this.tL = now; const ts = (now - this.t0) / 1000;
      stepCameraInertia(this.cam, dt, this.drg, this.scr.isPaused());
      this.fp = Math.max(0, this.fp - Math.min(0.05, dt) * 0.65);
      if (this.sim && !this.scr.isPaused() && this.fc % 20 === 0) {
        const q = Math.floor(this.fc / 20); this.tickSab(q, false); this.wc = (this.wc + 1) % FLIGHT_RECORDER_CAPACITY;
        this.ws(this.wc, 64 + q, Math.floor(now * 1000), (this.fc % 7) + 1, 0, 128 + q, (this.fc * 13) & 0xffff, 0, 150, 960, Math.round(145 + Math.sin(ts) * 28), this.ren.getGovernor().currentAgentCount(), 0x504d0001 ^ this.fc, 0x11223344, 0x55667788, 0x99aabbcc);
        this.scr.syncHead(this.wc);
      }
      this.renderOnce(ts);
      if (now - this.tDom >= 160) { this.tDom = now; this.drawDom(); }
      this.raf = requestAnimationFrame(tk);
    };
    this.raf = requestAnimationFrame(tk);
  }

  public unmount(): void {
    if (this.raf && typeof cancelAnimationFrame !== "undefined") { cancelAnimationFrame(this.raf); this.raf = 0; }
    if (this.kFn) { window.removeEventListener("keydown", this.kFn); this.kFn = null; }
    if (this.fTmr) { window.clearTimeout(this.fTmr); this.fTmr = 0; }
    this.ren.destroy();
    if (this.root?.parentNode === this.ct) this.ct.removeChild(this.root);
    this.root = null;
  }
}

export async function mountPlanetaryMeshCockpit(options: CockpitMountOptions): Promise<PlanetaryMeshCockpitApp> {
  const app = new PlanetaryMeshCockpitApp(options);
  await app.mount();
  return app;
}