const S = String, M = Math, clp = (v: number, a: number, b: number): number => M.max(a, M.min(b, v));
import { createDefaultCamera, resetCamera, stepCameraInertia, type OrbitCameraState } from "./camera_math.js";
import { createReusableFlightEvent, FLIGHT_RECORDER_CAPACITY, FlightRecorderScrubber, type FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import { buildForensicExportJson } from "./forensic_export.js";
import { getCockpitStrings, type CockpitI18nStrings } from "./i18n_6lang.js";
import { COCKPIT_LENSES, type LensId } from "./lenses.js";
import { CL3_FR_WRITE_HEAD, SAB_MAGIC_BASE, SAB_MAGIC_CL5, SAB_MAGIC_CL9, SabTelemetryReader, createEmptyTelemetryFrame, type TelemetryFrame } from "./sab_cl0_cl12_reader.js";
import { CL13_MAGIC, CL14_MAGIC, CL15_MAGIC, CL16_MAGIC, SabCl13Cl16Reader } from "./sab_cl13_cl16_reader.js";
import { CL17_MAGIC, CL18_MAGIC, CL19_MAGIC, CL20_MAGIC, CL21_MAGIC, CL22_MAGIC, CL23_MAGIC, CL24_MAGIC, SabCl17Cl24Reader, writeCl17To24LineWithChecksum } from "./sab_cl17_cl24_reader.js";
import { createDefaultSafetyCaps, encodeSafetyCapsSpscCommand, SAFETY_LIMITS, type DeviceSafetyCaps } from "./safety_controls.js";
import { WebGpuCockpitRenderer, type FaultKind } from "./webgpu_cockpit_renderer.js";
import type { CockpitLanguage, CockpitMountOptions, CockpitTheme, RenderViewportMode, WasmProbeReport } from "./webgpu_types.js";

const NS = "http:" + "/" + "/www.w3.org/2000/svg";
const MODES: readonly RenderViewportMode[] = ["3d", "ascii", "split"];
const THEMES: readonly CockpitTheme[] = ["dark", "everforest", "light"];
const FKS: readonly FaultKind[] = ["lora", "sybil", "mtu", "thermal"];
const CHIPS = "help|probe|sab|fault lora|fault sybil|fault mtu|fault thermal|split 0.5|theme everforest|export|clear".split("|");
const decS = (s: string): [string, string[]][] => s.split("|").map((x) => { const [t, ks] = x.split(":"); return [t, ks.split(",")]; });
const CORE_S = decS("CL0-CL2 Planes:R/M/W,Epoch,SPSC Occ|CL3-CL4 Sched:FR Head,Anomaly,Quantum|CL5-CL8 Ext:ZK Bytes,JIT us,DAG Wave,OLIA cwnd|CL9-CL12 Core:MAC OK,IVC Folds,MoE Batch,PoST OK");
const PROTO_S = decS("CL13 PCG-MPC:Parties,MAC OK,Aborts|CL14 HyperNova:Leaves,Proof B,Folds|CL15 Ternary KV:KV Used,Barriers,Wt Red.|CL16 PQ-Onion:ML-KEM,Peeled,FEC Rec");
const EXT_S = decS("CL17 MLA Latent:Ratio,Bytes/L|CL18 Prover:NTT us,SC us|CL19 EAGLE-3:Speedup,KV Xfer|CL20 MPC-FSS:DCF Dom,MAC OK|CL21 PQ-Sig:ML-DSA,Loops|CL22 RLN-DHT:Peers,Slashed|CL23 Lattice:Arity,Shmem B|CL24 LoRA/PIR:Rank,Shards");
interface Card { b: HTMLSpanElement; v: HTMLSpanElement[]; br: HTMLDivElement; }
interface Btn { e: HTMLButtonElement; l: HTMLSpanElement; }

const el = <K extends keyof HTMLElementTagNameMap>(t: K, c?: string, p?: Node, tx?: string): HTMLElementTagNameMap[K] => {
  const n = document.createElement(t);
  if (c) n.className = c;
  if (tx !== undefined) n.textContent = tx;
  p?.appendChild(n);
  return n;
};
const sa = (n: Element, k: string, v: string): void => n.setAttribute(k, v);
const mkB = (p: HTMLElement, c: string, l: string, k?: string, led = false, vr?: string): Btn => {
  const e = el("button", c, p); e.type = "button";
  if (vr) sa(e, "data-variant", vr);
  if (led) sa(el("span", "pm-led", e), "aria-hidden", "true");
  const sp = el("span", undefined, e, l);
  if (k) sa(el("kbd", "pm-kbd", e, k), "aria-hidden", "true");
  return { e, l: sp };
};
const mkS = (p: HTMLElement, id: string, bt: string, sp: [string, string[]][]): { s: HTMLSpanElement; c: Card[] } => {
  const d = el("details", "pm-section", p); d.open = true; sa(d, "data-pm-section", id);
  const sm = el("summary", undefined, d), st = el("span", undefined, sm);
  el("span", "pm-badge pm-mono", sm, bt);
  const gr = el("div", "pm-card-grid", el("div", "pm-section-body", d));
  return {
    s: st,
    c: sp.map(([ct, ks]) => {
      const cd = el("div", "pm-cl-card", gr), hd = el("div", "pm-cl-head", cd);
      el("span", "pm-cl-title", hd, ct);
      const b = el("span", "pm-badge", hd, "IDLE");
      const v = ks.map((k) => { const rw = el("div", "pm-kv", cd); el("span", "pm-k", rw, k); return el("span", "pm-v pm-num", rw, "0"); });
      return { b, v, br: el("div", "pm-bar-f", el("div", "pm-bar", cd)) };
    }),
  };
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
  private readonly onP: (() => Promise<WasmProbeReport>) | null;
  private lang: CockpitLanguage;
  private theme: CockpitTheme;
  private lens: LensId = 0;
  private rMode: RenderViewportMode = "3d";
  private sim: boolean;
  private conO = false;
  private wRep: WasmProbeReport;
  private bCap = 300;
  private mAgt = 16384;
  private spR = 0.5;
  private fps = 60;
  private fK: FaultKind = "";
  private root: HTMLDivElement | null = null;
  private cvC: HTMLDivElement | null = null;
  private cvE: HTMLCanvasElement | null = null;
  private hud: HTMLDivElement | null = null;
  private tst: HTMLDivElement | null = null;
  private cDr: HTMLDivElement | null = null;
  private cLg: HTMLDivElement | null = null;
  private cIn: HTMLInputElement | null = null;
  private lSl: HTMLSelectElement | null = null;
  private sIn: HTMLInputElement | null = null;
  private ttl: HTMLHeadingElement | null = null;
  private pl: HTMLSpanElement[] = [];
  private bt: Record<string, Btn> = {};
  private lB: Btn[] = [];
  private mB: Btn[] = [];
  private sS: HTMLSpanElement[] = [];
  private wV: HTMLSpanElement[] = [];
  private evN: HTMLSpanElement[] = [];
  private cC: Card[] = [];
  private pC: Card[] = [];
  private eC: Card[] = [];
  private raf = 0; private fc = 0; private wc = 64; private flt = 0; private fp = 0; private fTm = 0;
  private t0 = 0; private tL = 0; private tD = 0;
  private drg = false; private dSp = false; private lx = 0; private ly = 0; private px = 0.5; private py = 0.5; private pOn = false;
  private kFn: ((ev: KeyboardEvent) => void) | null = null;

  public constructor(opts: CockpitMountOptions) {
    this.ct = opts.container; this.i32 = new Int32Array(opts.sab);
    this.atm = typeof SharedArrayBuffer === "function" && opts.sab instanceof SharedArrayBuffer;
    this.hl = opts.headless === true; this.lang = opts.language ?? "en"; this.theme = opts.theme ?? "dark";
    this.sim = opts.seedDemoTelemetry !== false; this.onP = opts.onProbeWasm ?? null;
    this.wRep = opts.wasmReport ?? { loaded: false, sharedMemory: false, abiVersion: 0, sabTotalBytes: 0, exportFunctionCount: 0, kvHandoffOk: false, titForTatBps: 0, dpfTargetEval: 0, note: "Not loaded" };
    this.ren = new WebGpuCockpitRenderer(this.hl, opts.shaderBaseUrl ?? "/shaders");
    this.r0 = new SabTelemetryReader(opts.sab); this.f0 = createEmptyTelemetryFrame();
    this.r13 = new SabCl13Cl16Reader(opts.sab); this.r17 = new SabCl17Cl24Reader(opts.sab);
    this.scr = new FlightRecorderScrubber(opts.sab); this.cam = createDefaultCamera(); this.caps = createDefaultSafetyCaps();
  }

  private st(i: number, v: number): void { if (this.atm) Atomics.store(this.i32, i, v | 0); else this.i32[i] = v | 0; }
  private ws(sl: number, q: number, ts: number, sub: number, sev: number, ep: number, nid: number, ec: number, ma: number, mb: number, gu: number, ac: number, d0: number, d1: number, d2: number, d3: number): void {
    this.scr.writeSlot(sl, { frameSeq: q, timestampUsLo: ts >>> 0, timestampUsHi: 0, subsystem: sub, severity: sev, epoch: ep, nodeId: nid, errorCode: ec, metricA: ma, metricB: mb, gpuUs: gu, agentCount: ac, digest0: d0 >>> 0, digest1: d1 >>> 0, digest2: d2 >>> 0, digest3: d3 >>> 0 });
  }

  private seed(): void {
    this.tick(1, false);
    for (let i = 0; i < 64; i += 1) {
      const sub = (i % 7) + 1, sev = i === 18 || i === 44 ? 3 : i === 29 || i === 55 ? 2 : i % 11 === 0 ? 1 : 0;
      this.ws(i, i + 1, 1e5 + i * 16667, sub, sev, 100 + (i >> 2), (i * 19 + 7) & 65535, sev >= 2 ? 256 + sub : 0, 120 + (i % 9) * 18, 960 + (i % 7) * 52, 138 + (sev ? 92 : (i % 6) * 12), M.max(4096, 16384 - (sev >= 2 ? 3072 : 0)), 0x504d0000 + i * 31, 0x9e3779b9 ^ (i * 17), 0x85ebca6b + sub * 13, 0xc2b2ae35 ^ sev);
    }
    this.wc = 64; this.st(CL3_FR_WRITE_HEAD, 64); this.scr.syncHead(63);
  }

  private tick(q: number, spk: boolean): void {
    const ep = 128 + q, fc = this.flt, fk = this.fK, K = 1152;
    const psw = (q % 3) | (((q + 1) % 3) << 2) | (((q + 2) % 3) << 4) | 64 | ((ep & 0x1ffffff) << 7);
    const put = (o: number, a: number[]): void => a.forEach((v, i) => this.st(o + i, v));
    const sp = (ps: [number, number][]): number[] => { const a = new Array<number>(20).fill(0); for (const [k, v] of ps) a[k] = v; return a; };
    put(0, [SAB_MAGIC_BASE, 1, psw]); put(32, [64 + q * 3]); put(64, [42 + q * 3]); put(96, [this.wc, 0, spk || fc ? 1 : 0]); put(130, [spk && fk === "thermal" ? 2400 : spk ? 3800 : 7600]);
    put(160, [SAB_MAGIC_CL5, 63, ep, 1, 24832, 32]); put(192, [0x51a2b3 + q, 0, 420 + (q % 14) * 5]);
    put(224, [ep, 44 + (q >> 1), 960 + q * 4, 11, fc]); put(256, [12582912, 2048 + q * 12, 1, 131072, 12, 2 + fc]);
    put(288, [SAB_MAGIC_CL9, 1, 4, 0, 0, 4096 + q * 8, fc]); put(320, [256 + q, 64 + (q >> 2), 64, 0, 0, 0, 25624]);
    put(352, [80 + q, 10240 + q * 64, 0, 0, 0, 0, 0, 0, 14200 + (q % 11) * 180]); put(390, [96 + (q / 3 | 0)]);
    put(416, [CL13_MAGIC, 1, ...sp([[0, 16], [7, 4095 + q], [8, fc]])]);
    put(448, [CL14_MAGIC, 1, ...sp([[5, 256 + q], [6, 25624], [9, 64 + q]])]);
    put(480, [CL15_MAGIC, 1, ...sp([[3, 8192], [4, 2410 + (q % 200)], [6, 632], [9, 4]])]);
    put(512, [CL16_MAGIC, 1, ...sp([[0, 24 + (q >> 3)], [3, 1840 + q * 5], [5, 64], [6, 128], [7, 14 + fc + (fk === "mtu" ? 8 : 0)]])]);
    const ex: [number, [number, number][]][] = [
      [CL17_MAGIC, [[3, K], [4, 2844], [5, 100]]],
      [CL18_MAGIC, [[12, 184 + (q % 9)], [13, 92 + (q % 7)]]],
      [CL19_MAGIC, [[5, 312], [12, 412 + q]]],
      [CL20_MAGIC, [[1, 4096], [8, 8192 + q]]],
      [CL21_MAGIC, [[0, 184 + q], [7, 144]]],
      [CL22_MAGIC, [[2, 248 + (q % 12)], [9, fc + (fk === "sybil" ? 4 : 0)], [18, fc ? 1 : 0]]],
      [CL23_MAGIC, [[3, 16384], [13, 16]]],
      [CL24_MAGIC, [[0, 16], [8, fc + (fk === "lora" ? 3 : 0)], [10, 64]]],
    ];
    ex.forEach(([m, ps], i) => { const a = sp(ps); if (i > 0) a[19] = ep; writeCl17To24LineWithChecksum(this.i32, 544 + i * 32, m, a, this.atm); });
  }

  public injectChaosFault(kind?: FaultKind): void {
    this.flt += 1; this.fp = 1; this.fK = kind && FKS.includes(kind) ? kind : FKS[(this.flt - 1) % 4];
    if (this.cvC) {
      this.cvC.removeAttribute("data-fault"); void this.cvC.offsetWidth; sa(this.cvC, "data-fault", "true");
      if (this.fTm) window.clearTimeout(this.fTm);
      this.fTm = window.setTimeout(() => this.cvC?.removeAttribute("data-fault"), 680);
    }
    this.wc = (this.wc + 1) % FLIGHT_RECORDER_CAPACITY;
    const sub = this.fK === "mtu" ? 7 : this.fK === "lora" ? 2 : this.fK === "sybil" ? 1 : 3;
    this.ws(this.wc, 1000 + this.flt, (performance.now() * 1000) | 0, sub, 3, 200 + this.flt, 0x0bad + this.flt, 0x504d, 342, 1620, this.fK === "thermal" ? 336 : 318, M.max(1024, this.ren.getGovernor().currentAgentCount() - 2048), 0xdead0001 ^ this.flt, 0x504d464d, 0xbad0cafe ^ this.wc, 0x1337c0de);
    this.st(96, this.wc); this.st(98, 1); this.scr.syncHead(this.wc);
    if (this.sim) this.tick(this.fc + 1, true);
    this.drawDom();
  }

  private lg(t: string, k: "info" | "ok" | "err" | "cmd" = "info"): void {
    if (!this.cLg) return;
    sa(el("div", "pm-con-line", this.cLg, t), "data-t", k);
    while (this.cLg.childElementCount > 48) this.cLg.removeChild(this.cLg.firstChild as Node);
    this.cLg.scrollTop = this.cLg.scrollHeight;
  }
  private setM(m: RenderViewportMode): void { this.rMode = m; this.drawLbl(); this.drawDom(); }
  private setT(th: CockpitTheme): void { this.theme = th; this.root?.setAttribute("data-theme", th); sa(document.documentElement, "data-theme", th); this.drawLbl(); }
  private cycT(): void { this.setT(THEMES[(THEMES.indexOf(this.theme) + 1) % 3]); }
  private togC(): void { this.conO = !this.conO; if (this.cDr) this.cDr.hidden = !this.conO; this.drawLbl(); if (this.conO) this.cIn?.focus(); }

  private async runCmd(raw: string): Promise<void> {
    const cmd = raw.trim(); if (!cmd) return;
    this.lg("$ " + cmd, "cmd");
    const [op = "", arg = ""] = cmd.toLowerCase().split(/\s+/);
    if (op === "help") this.lg("cmds: " + CHIPS.join(" | ") + " | lens 1..5 | mode 3d|ascii|split | theme gruvbox|everforest|light");
    else if (op === "probe") {
      await this.probe(); const r = this.wRep;
      this.lg("wasm=" + (r.loaded ? "OK" : "OFF") + " pm_abi_version=" + r.abiVersion + " pm_sab_total_bytes=" + r.sabTotalBytes + " exports=" + r.exportFunctionCount + " shared=" + r.sharedMemory + " kv=" + r.kvHandoffOk + " dpf=" + r.dpfTargetEval + " tft=" + r.titForTatBps + " lat=" + (r.probeUs ?? 0) + "us", r.loaded ? "ok" : "err");
    } else if (op === "sab" || op === "cl17") {
      const x = this.r17.pollZeroAlloc();
      [x.cl17, x.cl18, x.cl19, x.cl20, x.cl21, x.cl22, x.cl23, x.cl24].forEach((it, i) => this.lg("CL" + (17 + i) + " magic=0x" + (it.magic >>> 0).toString(16).toUpperCase().padStart(8, "0") + " fnv=" + (it.checksumOk ? "OK" : "TORN") + " valid=" + it.valid, it.checksumOk ? "ok" : "err"));
    } else if (op === "fault") {
      this.injectChaosFault(FKS.includes(arg as FaultKind) ? arg as FaultKind : "");
      this.lg("FAULT [" + this.fK.toUpperCase() + "] #" + this.flt + " Q8.24 contained", "err");
    } else if (op === "split") {
      const v = Number.parseFloat(arg); if (Number.isFinite(v)) this.spR = clp(v, 0.15, 0.85);
      this.setM("split"); this.lg("split -> " + this.spR.toFixed(2), "ok");
    } else if (op === "lens") {
      const n = Number.parseInt(arg, 10); if (n >= 1 && n <= 5) { this.lens = (n - 1) as LensId; this.drawLbl(); this.lg("lens -> " + arg, "ok"); } else this.lg("usage: lens 1..5", "err");
    } else if (op === "mode" && MODES.includes(arg as RenderViewportMode)) { this.setM(arg as RenderViewportMode); this.lg("mode -> " + arg, "ok"); }
    else if (op === "theme") {
      const nt: CockpitTheme | null = arg === "gruvbox" || arg === "dark" ? "dark" : arg === "everforest" ? "everforest" : arg === "light" ? "light" : null;
      if (nt) { this.setT(nt); this.lg("theme -> " + nt, "ok"); } else this.lg("usage: theme gruvbox|everforest|light", "err");
    } else if (op === "export") this.lg("exported FNV64=" + this.doExp(), "ok");
    else if (op === "clear") { while (this.cLg?.firstChild) this.cLg.removeChild(this.cLg.firstChild); }
    else this.lg("unknown: " + op, "err");
  }

  public async mount(): Promise<void> {
    if (this.hl || typeof document === "undefined") return;
    if (this.sim) this.seed();
    this.t0 = this.tL = performance.now();
    const root = el("div", "pm-root"); sa(root, "data-pm-cockpit", "v2"); sa(root, "data-theme", this.theme); sa(document.documentElement, "data-theme", this.theme);
    const hd = el("header", "pm-header", root), br = el("div", "pm-brand", hd);
    const svg = document.createElementNS(NS, "svg"); sa(svg, "viewBox", "0 0 24 24"); sa(svg, "class", "pm-logo"); sa(svg, "aria-hidden", "true");
    for (const [t, spec] of [["circle", "cx=12,cy=12,r=10,fill=none,stroke=currentColor,stroke-width=1.6"], ["ellipse", "cx=12,cy=12,rx=4.5,ry=10,fill=none,stroke=currentColor,stroke-width=1.2"], ["circle", "cx=12,cy=12,r=2.8,fill=var(--pm-orange)"]]) {
      const n = document.createElementNS(NS, t); for (const kv of spec.split(",")) { const [k, v] = kv.split("="); sa(n, k, v); } svg.appendChild(n);
    }
    br.appendChild(svg); this.ttl = el("h1", "pm-title", br);
    const pl = el("div", "pm-pills", br);
    this.pl = ["pm-pulse", "pm-mono", "pm-mono", "", "pm-mono pm-pulse"].map((c) => el("span", "pm-pill " + c, pl));
    const ac = el("div", "pm-actions", hd), B = this.bt;
    B.sim = mkB(ac, "pm-btn", "", undefined, true); B.orb = mkB(ac, "pm-btn", "", undefined, true);
    B.flt = mkB(ac, "pm-btn", "", "F", false, "danger"); B.prb = mkB(ac, "pm-btn", "", "W"); B.con = mkB(ac, "pm-btn", "", "K", true);
    const lS = el("select", "pm-select", ac); sa(lS, "aria-label", "Language");
    for (const [cd, lb] of [["en", "EN"], ["id", "ID"], ["zh", "中文"], ["ja", "日本語"], ["es", "ES"], ["de", "DE"]]) {
      const o = el("option", undefined, lS, lb); o.value = cd; o.selected = cd === this.lang;
    }
    B.thm = mkB(ac, "pm-btn", "", "T"); sa(B.thm.e, "data-pm-theme-btn", "1");
    const ws = el("div", "pm-workspace", root), stg = el("div", "pm-stage", ws), tb = el("div", "pm-toolbar", stg);
    const tabs = el("nav", "pm-tabs", tb);
    this.lB = COCKPIT_LENSES.map((ln) => { const b = mkB(tabs, "pm-tab", "", ln.hotkey); sa(b.e, "data-lens", S(ln.id)); b.e.addEventListener("click", () => { this.lens = ln.id; this.drawLbl(); }); return b; });
    const mr = el("div", "pm-mode-rail", tb);
    this.mB = MODES.map((m) => { const b = mkB(mr, "pm-mode-btn", m.toUpperCase(), m === "split" ? "A" : undefined); sa(b.e, "data-render-mode", m); b.e.addEventListener("click", () => this.setM(m)); return b; });
    B.rst = mkB(mr, "pm-mode-btn", "Reset", "R"); sa(B.rst.e, "data-pm-reset-cam", "1");
    const cc = el("div", "pm-canvas-card", stg), cv = el("canvas", "pm-canvas", cc); sa(cv, "data-pm-canvas", "active");
    this.hud = el("div", "pm-hud pm-num", cc); this.cvE = cv; this.bindCv(cv);
    const cd = el("div", "pm-console", stg); sa(cd, "data-pm-console", "drawer"); cd.hidden = true;
    const ch = el("div", "pm-chips", el("div", "pm-con-bar", cd));
    for (const k of CHIPS) { const b = el("button", "pm-chip", ch, k); b.type = "button"; b.addEventListener("click", () => void this.runCmd(k)); }
    this.cLg = el("div", "pm-con-log", cd); sa(this.cLg, "data-pm-console-log", "output");
    const cf = el("form", "pm-con-form", cd); el("span", "pm-con-prompt", cf, ">_");
    const ci = el("input", "pm-con-in", cf); ci.type = "text"; sa(ci, "aria-label", "WASM Console Command"); ci.placeholder = "probe | sab | fault lora|sybil|mtu|thermal | split 0.5";
    B.run = mkB(cf, "pm-btn", "Run"); B.run.e.type = "submit";
    cf.addEventListener("submit", (e) => { e.preventDefault(); const v = ci.value; ci.value = ""; void this.runCmd(v); });
    const wst = el("div", "pm-wasm-strip", stg); sa(wst, "data-pm-wasm-strip", "live");
    this.wV = "WASM Status|Shared Memory|ABI Version|SAB Bytes|Exports|Probes".split("|").map((wk) => { const z = el("div", "pm-stat", wst); el("span", "pm-stat-k", z, wk); return el("span", "pm-stat-v pm-num", z, "-"); });
    const rl = el("aside", "pm-rail", ws);
    const sc0 = mkS(rl, "cl0-cl12", "128B CL", CORE_S), sc1 = mkS(rl, "cl13-cl16", "4 CL", PROTO_S), sc2 = mkS(rl, "cl17-cl24", "FNV-1a", EXT_S);
    this.cC = sc0.c; this.pC = sc1.c; this.eC = sc2.c;
    const sd = el("details", "pm-section", rl); sd.open = true; sa(sd, "data-pm-section", "safety");
    const ss = el("summary", undefined, sd), sst = el("span", undefined, ss); el("span", "pm-badge pm-mono", ss, "SPSC");
    const sb = el("div", "pm-section-body", sd);
    const enq = (): void => { this.r0.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.caps)); };
    const sDefs: [string, number, number, number, string, (v: number) => void][] = [
      ["GPU Budget Cap", 100, 300, this.bCap, "us", (v) => { this.bCap = v; this.ren.getGovernor().setLimits(v, this.mAgt); }],
      ["Max Active Agents", 1024, 16384, this.mAgt, "agents", (v) => { this.mAgt = v; this.ren.getGovernor().setLimits(this.bCap, v); }],
      ["VRAM Cap", SAFETY_LIMITS.vramMinMiB, SAFETY_LIMITS.vramMaxMiB, this.caps.maxVramMiB, "MiB", (v) => { this.caps.maxVramMiB = v; enq(); }],
      ["Thermal Duty", SAFETY_LIMITS.thermalMinPct, SAFETY_LIMITS.thermalMaxPct, this.caps.maxThermalDutyPct, "%", (v) => { this.caps.maxThermalDutyPct = v; enq(); }],
      ["Bandwidth Cap", SAFETY_LIMITS.bwMinMbps, SAFETY_LIMITS.bwMaxMbps, this.caps.maxBandwidthMbps, "Mbps", (v) => { this.caps.maxBandwidthMbps = v; enq(); }],
    ];
    for (const [lb, mn, mx, iv, un, fn] of sDefs) {
      const rw = el("div", "pm-slider-row", sb), sh = el("div", "pm-slider-head", rw);
      el("span", "pm-k", sh, lb); const ot = el("span", "pm-v pm-num", sh, S(iv) + " " + un);
      const ip = el("input", "pm-range", rw); ip.type = "range"; ip.min = S(mn); ip.max = S(mx); ip.value = S(iv); sa(ip, "aria-label", lb);
      ip.addEventListener("input", () => { const v = Number.parseInt(ip.value, 10); ot.textContent = S(v) + " " + un; fn(v); });
    }
    this.sS = [sc0.s, sc1.s, sc2.s, sst];
    const dk = el("footer", "pm-deck", root); sa(dk, "data-pm-deck", "flight-recorder");
    const dt = el("div", "pm-deck-top", dk), er = el("div", "pm-ev", dt);
    this.evN = [el("span", "pm-k", er), el("span", "pm-badge", er, "INFO"), el("span", "pm-badge", er, "Core"), el("span", "pm-mono", er)];
    this.tst = el("div", "pm-toast pm-mono", dt); sa(this.tst, "data-pm-toast", "export"); sa(this.tst, "role", "status"); this.tst.hidden = true;
    const sl = el("input", "pm-range", dk); sl.type = "range"; sl.min = "0"; sl.max = S(FLIGHT_RECORDER_CAPACITY - 1); sl.value = "0"; sa(sl, "aria-label", "Flight Recorder Slot");
    const dc = el("div", "pm-deck-ctrl", dk);
    B.pau = mkB(dc, "pm-btn", "", "Space"); B.bak = mkB(dc, "pm-btn", "", "["); B.fwd = mkB(dc, "pm-btn", "", "]");
    B.inc = mkB(dc, "pm-btn", "", "I"); B.exp = mkB(dc, "pm-btn", "", undefined, false, "primary");
    const hs: Record<string, () => void> = {
      sim: () => { this.sim = !this.sim; this.drawLbl(); }, orb: () => { this.cam.autoOrbit = !this.cam.autoOrbit; this.drawLbl(); },
      flt: () => this.injectChaosFault(), prb: () => void this.probe(), con: () => this.togC(), rst: () => resetCamera(this.cam), thm: () => this.cycT(),
      pau: () => { if (this.scr.isPaused()) this.scr.resume(); else this.scr.pause(); this.drawLbl(); },
      bak: () => { this.scr.stepBackward(1); this.drawDom(); }, fwd: () => { this.scr.stepForward(1); this.drawDom(); },
      inc: () => { this.scr.findPreviousIncident(0xfe, 1); this.drawDom(); }, exp: () => { this.doExp(); },
    };
    for (const [k, fn] of Object.entries(hs)) B[k].e.addEventListener("click", fn);
    lS.addEventListener("change", () => this.setLanguage(lS.value as CockpitLanguage));
    sl.addEventListener("input", () => { const v = Number.parseInt(sl.value, 10); if (Number.isFinite(v)) { this.scr.scrubTo(v); this.drawDom(); } });
    this.bindKeys();
    while (this.ct.firstChild) this.ct.removeChild(this.ct.firstChild);
    this.ct.appendChild(root);
    this.root = root; this.cvC = cc; this.cDr = cd; this.cIn = ci; this.lSl = lS; this.sIn = sl;
    this.lg("WASM/SAB Console ready. Type 'help' or click a chip.", "ok");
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
      if (k >= "1" && k <= "5") { this.lens = (Number(k) - 1) as LensId; this.drawLbl(); return; }
      const km: Record<string, () => void> = {
        a: () => this.setM(MODES[(MODES.indexOf(this.rMode) + 1) % 3]),
        " ": () => { e.preventDefault(); if (this.scr.isPaused()) this.scr.resume(); else this.scr.pause(); this.drawLbl(); },
        "[": () => { this.scr.stepBackward(1); this.drawDom(); }, "]": () => { this.scr.stepForward(1); this.drawDom(); },
        i: () => { this.scr.findPreviousIncident(0xfe, 1); this.drawDom(); }, f: () => this.injectChaosFault(),
        w: () => void this.probe(), k: () => { e.preventDefault(); this.togC(); }, t: () => this.cycT(), r: () => resetCamera(this.cam),
      };
      km[k]?.();
    };
    window.addEventListener("keydown", this.kFn);
  }

  private bindCv(cv: HTMLCanvasElement): void {
    cv.addEventListener("pointerdown", (e) => {
      const r = cv.getBoundingClientRect(), x = e.clientX - r.left;
      if (this.rMode === "split" && M.abs(x - r.width * this.spR) <= 16) this.dSp = true; else this.drg = true;
      this.lx = e.clientX; this.ly = e.clientY;
    });
    window.addEventListener("pointerup", () => { this.drg = this.dSp = false; });
    cv.addEventListener("pointermove", (e) => {
      const r = cv.getBoundingClientRect(), rw = M.max(1, r.width), x = e.clientX - r.left;
      this.px = clp(x / rw, 0, 1); this.py = clp((e.clientY - r.top) / M.max(1, r.height), 0, 1); this.pOn = true;
      if (this.dSp) { this.spR = clp(x / rw, 0.15, 0.85); return; }
      if (this.cvE) this.cvE.style.cursor = this.rMode === "split" && M.abs(x - rw * this.spR) <= 14 ? "ew-resize" : "";
      if (this.drg) {
        const dx = e.clientX - this.lx, dy = e.clientY - this.ly;
        this.cam.yawRad += dx * 0.0085; this.cam.pitchRad = clp(this.cam.pitchRad + dy * 0.0085, -1.25, 1.25);
        this.cam.yawVel = dx * 0.35; this.cam.pitchVel = dy * 0.35; this.lx = e.clientX; this.ly = e.clientY;
      }
    });
    cv.addEventListener("pointerleave", () => { this.pOn = false; });
    cv.addEventListener("dblclick", () => resetCamera(this.cam));
    cv.addEventListener("wheel", (e) => { e.preventDefault(); this.cam.zoomVel += e.deltaY * 0.012; }, { passive: false });
  }

  private async probe(): Promise<void> {
    if (!this.onP) return;
    try { this.wRep = await this.onP(); } catch { this.wRep = { ...this.wRep, note: "Probe error" }; }
    this.drawWasm(); this.drawLbl();
  }
  private doExp(): string {
    const p = this.exportForensicWindow(256), s = getCockpitStrings(this.lang);
    if (this.tst) { this.tst.hidden = false; this.tst.textContent = s.exportToastLabel + ": FNV64=" + p.fnv64Hex + " (" + p.json.length + " B)"; }
    if (typeof Blob === "function" && typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
      const u = URL.createObjectURL(new Blob([p.json], { type: "application/json" }));
      const a = el("a", undefined, document.body); a.href = u; a.download = "planetarymesh_forensic_" + p.fnv64Hex + ".json";
      a.click(); document.body.removeChild(a); setTimeout(() => URL.revokeObjectURL(u), 1000);
    }
    return p.fnv64Hex;
  }

  public setLanguage(lang: CockpitLanguage): void { this.lang = lang; if (this.lSl) this.lSl.value = lang; this.drawLbl(); this.drawDom(); }
  public exportForensicWindow(n: number): { readonly json: string; readonly fnv64Hex: string } {
    return buildForensicExportJson(this.fc, this.ren.getGovernor().snapshot(), this.r13.pollZeroAlloc(), this.scr.collectWindowCopy(this.scr.currentCursor() - n + 1, n));
  }
  private drawWasm(): void {
    const r = this.wRep;
    [r.loaded ? "Verified" : "Fallback", r.sharedMemory ? "Shared (SAB)" : r.loaded ? "Linear" : "None", r.loaded ? "v" + r.abiVersion : "-", r.sabTotalBytes > 0 ? r.sabTotalBytes.toLocaleString() : "-", (r.loaded ? r.exportFunctionCount : 0) + " fn", r.loaded ? "KV=" + (r.kvHandoffOk ? "OK" : "ERR") + " DPF=" + r.dpfTargetEval + " TfT=" + r.titForTatBps : r.note].forEach((v, i) => { if (this.wV[i]) this.wV[i].textContent = v; });
  }
  private drawLbl(): void {
    const s = getCockpitStrings(this.lang), B = this.bt, iso = (globalThis as Record<string, unknown>)["crossOriginIsolated"] === true;
    if (this.ttl) this.ttl.textContent = s.title;
    [[s.piiFreeBadge, "ok"], [iso ? "COOP/COEP Isolated" : "Fallback Mode", iso ? "ok" : "warn"], ["SAB 5.1 MiB", this.atm ? "info" : "warn"], ["", "info"], [this.wRep.loaded ? "WASM " + this.wRep.exportFunctionCount + " fn" : "WASM Standby", this.wRep.loaded ? "ok" : "warn"]].forEach(([t, tn], i) => { if (i !== 3 && this.pl[i]) { this.pl[i].textContent = t; sa(this.pl[i], "data-tone", tn); } });
    const sb = (k: string, t: string, on?: boolean, led?: string): void => {
      const b = B[k]; if (!b) return; b.l.textContent = t; if (on !== undefined) sa(b.e, "data-active", S(on)); if (led !== undefined) sa(b.e, "data-led", led);
    };
    sb("sim", this.sim ? s.simulateOnBtn : s.simulateOffBtn, this.sim, this.sim ? "ok" : "off");
    sb("orb", this.cam.autoOrbit ? s.orbitOnBtn : s.orbitOffBtn, this.cam.autoOrbit, this.cam.autoOrbit ? "on" : "off");
    sb("flt", s.injectFaultBtn); sb("prb", s.probeWasmBtn); sb("con", s.consoleBtn, this.conO, this.conO ? "on" : "off");
    sb("thm", this.theme === "dark" ? s.themeDarkBtn : this.theme === "everforest" ? s.themeEverforestBtn : s.themeLightBtn);
    sb("rst", s.resetCamBtn); sb("run", s.consoleRunBtn);
    sb("pau", this.scr.isPaused() ? s.resumeBtn : s.pauseBtn); sb("bak", s.stepBackBtn); sb("fwd", s.stepFwdBtn); sb("inc", s.prevIncidentBtn); sb("exp", s.exportForensicBtn);
    if (this.evN[0]) this.evN[0].textContent = s.scrubberHeading;
    [s.lens0, s.lens1, s.lens2, s.lens3, s.lens4].forEach((t, i) => { this.lB[i].l.textContent = t; sa(this.lB[i].e, "data-active", S(i === this.lens)); });
    [s.mode3d, s.modeAscii, s.modeSplit].forEach((t, i) => { this.mB[i].l.textContent = t; sa(this.mB[i].e, "data-active", S(MODES[i] === this.rMode)); });
    [s.secCoreRuntime, s.secProtocolCl13Cl16, s.secExtendedCl17Cl24, s.secSafetyControls].forEach((t, i) => { this.sS[i].textContent = t; });
  }
  private drawDom(): void {
    const s: CockpitI18nStrings = getCockpitStrings(this.lang); this.r0.readInto(this.f0);
    const f = this.f0, { cl13: a, cl14: b, cl15: d, cl16: e } = this.r13.pollZeroAlloc();
    const { cl17: c7, cl18: c8, cl19: c9, cl20: c0, cl21: c1, cl22: c2, cl23: c3, cl24: c4 } = this.r17.pollZeroAlloc();
    const g = this.ren.getGovernor().snapshot(), ev = this.scr.readCurrentZeroAlloc(), be = this.ren.getBackendStatus(), hw = be === "webgpu_hw_ts";
    if (this.pl[3]) { this.pl[3].textContent = hw ? s.hwTimestampOn : be === "webgpu_ts_pending" ? s.hwTimestampPending : s.hwTimestampFallback; sa(this.pl[3], "data-tone", hw ? "ok" : "info"); }
    if (this.hud) this.hud.textContent = ([s.lens0, s.lens1, s.lens2, s.lens3, s.lens4][this.lens] ?? "") + " | " + (hw ? "" : "~") + g.totalGpuUs.toFixed(1) + (hw ? " us | " : " us est | ") + g.agentCount + " agents | " + this.rMode.toUpperCase();
    const put = (arr: Card[], rows: [boolean, string, string, (string | number)[], number, string][]): void => rows.forEach(([ok, ot, bt, vs, pc, tn], i) => {
      const c = arr[i]; if (!c) return; c.b.textContent = ok ? ot : bt;
      sa(c.b, "data-tone", ot === "FNV OK" ? (ok ? "ok" : bt === "TORN" ? "err" : "warn") : ok ? "ok" : "warn");
      vs.forEach((v, j) => { c.v[j].textContent = S(v); }); c.br.style.width = clp(M.round(pc), 4, 100) + "%"; sa(c.br, "data-tone", tn);
    });
    const occ = (f.spscWriteHead - f.spscReadTail) >>> 0, fx = (c: { valid: boolean; checksumOk: boolean }, u: string | number, v: string | number, pc: number, tn: string): [boolean, string, string, (string | number)[], number, string] => [c.valid && c.checksumOk, "FNV OK", c.checksumOk ? "IDLE" : "TORN", [u, v], pc, tn];
    put(this.cC, [
      [f.validBase, "OK", "IDLE", ["P" + f.activePlane + "/P" + f.readyPlane + "/P" + f.writePlane, f.epoch, occ + "/4096"], occ / 1.28, "aqa"],
      [!f.frAnomalyFlag, "SYNC", "FAULT", [f.frWriteHead, f.frAnomalyFlag ? "ACTIVE" : "NONE", f.computeQuantumUs + " us"], g.totalGpuUs / 3, f.frAnomalyFlag ? "red" : "ok"],
      [f.validCl5, "OK", "IDLE", [f.zkProofBytes + " B", f.jitCompileUs + " us", f.dagCommittedWave, M.round(f.oliaCwndBytes / 1024) + " KiB"], f.zkProofBytes / 327.68, "blu"],
      [f.validCl9, "OK", "IDLE", [f.mpcMacChecksPassed, f.ivcTreeFolds, f.moeBatchesRouted, f.postPassed], 72 + (f.epoch % 22), "ok"],
    ]);
    put(this.pC, [
      [a.valid, "OK", "IDLE", [a.numParties, a.macChecksPassed, a.abortsTriggered], 82, a.abortsTriggered ? "ylw" : "ok"],
      [b.valid, "OK", "IDLE", [b.coveredLeavesLo, b.proofBytes + " B", b.foldsVerified], b.proofBytes / 327.68, "prp"],
      [d.valid, "OK", "IDLE", [d.allocatedKvBlocks + "/" + d.totalKvBlocks, d.activeBarriers, (d.weightReductionX100 / 100).toFixed(2) + "x"], (d.allocatedKvBlocks * 100) / M.max(1, d.totalKvBlocks), "org"],
      [e.valid, "OK", "IDLE", [e.mlkemHandshakesOk, e.sphinxPacketsPeeled, e.fecBurstRecoveries], 38 + e.fecBurstRecoveries * 2, "aqa"],
    ]);
    put(this.eC, [
      fx(c7, (c7.compressionRatioNum / M.max(1, c7.compressionRatioDen)).toFixed(2) + "x", c7.compressedBytesPerTokenLayer + " B", 88, "aqa"),
      fx(c8, c8.lastNttUs + " us", c8.lastSumcheckUs + " us", c8.lastNttUs / 3, "ylw"),
      fx(c9, (c9.eagle3SpeedupX100 / 100).toFixed(2) + "x", c9.totalKvPagesTransferred, 78, "ok"),
      fx(c0, c0.dcfDomainSize, c0.spdzMacChecksPassed, 68, "blu"),
      fx(c1, c1.mldsa65VerifiedCount, c1.loopixLoopsReturned, 74, "prp"),
      fx(c2, c2.kadActivePeers, c2.rlnSybilsSlashed, c2.rlnSybilsSlashed ? 85 : 32, c2.rlnSybilsSlashed ? "red" : "ok"),
      fx(c3, c3.foldArity + "-ary", c3.megakernelShmemBytes + " B", 65, "org"),
      fx(c4, "r=" + c4.loraRank, c4.pirShardCount, c4.mpcByzantineClipped ? 90 : 48, c4.mpcByzantineClipped ? "red" : "aqa"),
    ]);
    const sv = ev.severity >= 3 ? [s.sevCritical, "err"] : ev.severity === 2 ? [s.sevAbort, "err"] : ev.severity === 1 ? [s.sevWarn, "warn"] : [s.sevInfo, "ok"];
    const sub = [s.subNone, s.subDagBft, s.subMpcPcg, s.subSparseMoe, s.subOpfsPost, s.subWhirPcd, s.subPagedKv, s.subPqOnion];
    if (this.evN[1]) { this.evN[1].textContent = sv[0]; sa(this.evN[1], "data-tone", sv[1]); }
    if (this.evN[2]) this.evN[2].textContent = sub[ev.subsystem] ?? s.subNone;
    if (this.evN[3]) this.evN[3].textContent = "slot #" + ev.slotIndex + " | seq " + ev.frameSeq + " | ep " + ev.epoch + " | " + ev.gpuUs + " us | " + ev.agentCount + " agents";
    if (this.sIn) this.sIn.value = S(ev.slotIndex);
  }

  private renderOnce(ts: number): void {
    const rec: FlightRecorderEvent[] = [];
    for (let i = 0; i < 32; i += 4) rec.push(this.scr.readSlotZeroAlloc(this.wc - i, createReusableFlightEvent()));
    this.r0.readInto(this.f0);
    this.ren.renderFrame({ lensId: this.lens, theme: this.theme, camera: this.cam, pointerXNorm: this.px, pointerYNorm: this.py, pointerActive: this.pOn, paused: this.scr.isPaused(), cl0To12: this.f0, cl13To16: this.r13.pollZeroAlloc(), cl17To24: this.r17.pollZeroAlloc(), scrubberSlot: this.scr.currentCursor(), recentEvents: rec, safetyCaps: this.caps, timeSec: ts, renderMode: this.rMode, faultPulse: this.fp, splitRatio: this.spR, fps: this.fps, faultKind: this.fK });
  }
  private loop(): void {
    if (typeof requestAnimationFrame === "undefined") return;
    const tk = (now: number): void => {
      this.fc += 1; const dt = M.max(0.001, (now - this.tL) / 1000); this.tL = now; const ts = (now - this.t0) / 1000;
      this.fps = this.fps * 0.9 + M.min(120, 1 / dt) * 0.1;
      stepCameraInertia(this.cam, dt, this.drg || this.dSp, this.scr.isPaused());
      this.fp = M.max(0, this.fp - M.min(0.05, dt) * 0.6);
      if (this.sim && !this.scr.isPaused() && this.fc % 20 === 0) {
        const q = (this.fc / 20) | 0; this.tick(q, false); this.wc = (this.wc + 1) % FLIGHT_RECORDER_CAPACITY;
        this.ws(this.wc, 64 + q, (now * 1000) | 0, (this.fc % 7) + 1, 0, 128 + q, (this.fc * 13) & 65535, 0, 150, 960, M.round(145 + M.sin(ts) * 28), this.ren.getGovernor().currentAgentCount(), 0x504d0001 ^ this.fc, 0x11223344, 0x55667788, 0x99aabbcc);
        this.scr.syncHead(this.wc);
      }
      this.renderOnce(ts); if (now - this.tD >= 160) { this.tD = now; this.drawDom(); }
      this.raf = requestAnimationFrame(tk);
    };
    this.raf = requestAnimationFrame(tk);
  }
  public unmount(): void {
    if (this.raf && typeof cancelAnimationFrame !== "undefined") { cancelAnimationFrame(this.raf); this.raf = 0; }
    if (this.kFn) { window.removeEventListener("keydown", this.kFn); this.kFn = null; }
    if (this.fTm) { window.clearTimeout(this.fTm); this.fTm = 0; }
    this.ren.destroy(); if (this.root?.parentNode === this.ct) this.ct.removeChild(this.root); this.root = null;
  }
}
export async function mountPlanetaryMeshCockpit(options: CockpitMountOptions): Promise<PlanetaryMeshCockpitApp> {
  const app = new PlanetaryMeshCockpitApp(options); await app.mount(); return app;
}