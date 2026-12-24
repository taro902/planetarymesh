import { createDefaultCamera, type OrbitCameraState } from "./camera_math.js";
import {
    FLIGHT_RECORDER_CAPACITY,
    FlightRecorderScrubber,
    FlightSeverity,
    FlightSubsystem,
    type FlightRecorderEvent,
} from "./flight_recorder_scrubber.js";
import { buildForensicExportJson } from "./forensic_export.js";
import { getCockpitStrings, type CockpitI18nStrings } from "./i18n_6lang.js";
import { COCKPIT_LENSES, type LensId } from "./lenses.js";
import {
    CL0_ABI_VERSION,
    CL0_MAGIC,
    CL0_PLANE_STATE_WORD,
    CL10_IVC_LEAF_PROOFS,
    CL11_MOE_BATCHES_ROUTED,
    CL12_POST_PASSED,
    CL1_SPSC_WRITE_HEAD,
    CL2_SPSC_READ_TAIL,
    CL3_FR_ANOMALY_FLAG,
    CL3_FR_WRAP_COUNT,
    CL3_FR_WRITE_HEAD,
    CL4_COMPUTE_QUANTUM_US,
    CL5_EXT_MAGIC,
    CL5_FEATURE_MASK,
    CL6_JIT_ACTIVE_TILE_K,
    CL7_DAG_COMMITTED_WAVE,
    CL8_OLIA_CWND_BYTES,
    CL9_EXT_MAGIC,
    CL9_EXT_VERSION,
    SAB_ABI_VERSION,
    SAB_MAGIC_BASE,
    SAB_MAGIC_CL5,
    SAB_MAGIC_CL9,
    SabTelemetryReader,
    createEmptyTelemetryFrame,
    type TelemetryFrame,
} from "./sab_cl0_cl12_reader.js";
import {
    CL13_MAGIC,
    CL13_WORD_OFFSET,
    CL14_MAGIC,
    CL14_WORD_OFFSET,
    CL15_MAGIC,
    CL15_WORD_OFFSET,
    CL16_MAGIC,
    CL16_WORD_OFFSET,
    CL_VERSION_1,
    SabCl13Cl16Reader,
} from "./sab_cl13_cl16_reader.js";
import {
    CL17_MAGIC,
    CL17_WORD_OFFSET,
    CL18_MAGIC,
    CL18_WORD_OFFSET,
    CL19_MAGIC,
    CL19_WORD_OFFSET,
    CL20_MAGIC,
    CL20_WORD_OFFSET,
    CL21_MAGIC,
    CL21_WORD_OFFSET,
    CL22_MAGIC,
    CL22_WORD_OFFSET,
    CL23_MAGIC,
    CL23_WORD_OFFSET,
    CL24_MAGIC,
    CL24_WORD_OFFSET,
    SabCl17Cl24Reader,
    writeCl17To24LineWithChecksum,
} from "./sab_cl17_cl24_reader.js";
import {
    createDefaultSafetyCaps,
    encodeSafetyCapsSpscCommand,
    SAFETY_LIMITS,
    type DeviceSafetyCaps,
} from "./safety_controls.js";
import { WebGpuCockpitRenderer } from "./webgpu_cockpit_renderer.js";
import type {
    CockpitLanguage,
    CockpitMountOptions,
    CockpitTheme,
    WasmProbeReport,
} from "./webgpu_types.js";

const SVG_NS = "http:" + "/" + "/www.w3.org/2000/svg";

function el<K extends keyof HTMLElementTagNameMap>(
    tag: K,
    cls?: string,
    text?: string,
): HTMLElementTagNameMap[K] {
    const node = document.createElement(tag);
    if (cls !== undefined && cls.length > 0) node.className = cls;
    if (text !== undefined) node.textContent = text;
    return node;
}

function makeLogoSvg(): Element {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("class", "pm-logo");
    svg.setAttribute("aria-hidden", "true");
    const c1 = document.createElementNS(SVG_NS, "circle");
    c1.setAttribute("cx", "12");
    c1.setAttribute("cy", "12");
    c1.setAttribute("r", "10");
    c1.setAttribute("fill", "none");
    c1.setAttribute("stroke", "currentColor");
    c1.setAttribute("stroke-width", "1.6");
    const e1 = document.createElementNS(SVG_NS, "ellipse");
    e1.setAttribute("cx", "12");
    e1.setAttribute("cy", "12");
    e1.setAttribute("rx", "4.5");
    e1.setAttribute("ry", "10");
    e1.setAttribute("fill", "none");
    e1.setAttribute("stroke", "currentColor");
    e1.setAttribute("stroke-width", "1.2");
    const d1 = document.createElementNS(SVG_NS, "circle");
    d1.setAttribute("cx", "12");
    d1.setAttribute("cy", "12");
    d1.setAttribute("r", "2.6");
    d1.setAttribute("fill", "var(--pm-accent)");
    svg.appendChild(c1);
    svg.appendChild(e1);
    svg.appendChild(d1);
    return svg;
}

function kvRow(parent: HTMLElement, label: string, mono = true): HTMLSpanElement {
    const row = el("div", "pm-kv");
    row.appendChild(el("span", "pm-k", label));
    const val = el("span", mono ? "pm-v pm-num" : "pm-v", "0");
    row.appendChild(val);
    parent.appendChild(row);
    return val;
}

function makeClCard(
    grid: HTMLElement,
    title: string,
    keys: readonly string[],
): { badge: HTMLSpanElement; vals: HTMLSpanElement[] } {
    const card = el("div", "pm-cl-card");
    const head = el("div", "pm-cl-head");
    head.appendChild(el("span", "pm-cl-title", title));
    const badge = el("span", "pm-badge", "IDLE");
    head.appendChild(badge);
    card.appendChild(head);
    const vals: HTMLSpanElement[] = [];
    for (const k of keys) {
        vals.push(kvRow(card, k));
    }
    grid.appendChild(card);
    return { badge, vals };
}

function decodeSev(sev: number, s: CockpitI18nStrings): { label: string; tone: string } {
    if (sev >= FlightSeverity.Critical) return { label: s.sevCritical, tone: "err" };
    if (sev === FlightSeverity.Abort) return { label: s.sevAbort, tone: "err" };
    if (sev === FlightSeverity.Warn) return { label: s.sevWarn, tone: "warn" };
    return { label: s.sevInfo, tone: "ok" };
}

function decodeSub(sub: number, s: CockpitI18nStrings): string {
    if (sub === FlightSubsystem.DagBft) return s.subDagBft;
    if (sub === FlightSubsystem.MpcPcg) return s.subMpcPcg;
    if (sub === FlightSubsystem.SparseMoe) return s.subSparseMoe;
    if (sub === FlightSubsystem.OpfsPost) return s.subOpfsPost;
    if (sub === FlightSubsystem.WhirPcd) return s.subWhirPcd;
    if (sub === FlightSubsystem.PagedKv) return s.subPagedKv;
    if (sub === FlightSubsystem.PqOnion) return s.subPqOnion;
    return s.subNone;
}

interface CardRef {
    badge: HTMLSpanElement;
    vals: HTMLSpanElement[];
}

export class PlanetaryMeshCockpitApp {
    private readonly container: HTMLElement;
    private readonly sabI32: Int32Array;
    private readonly sabAtomic: boolean;
    private readonly renderer: WebGpuCockpitRenderer;
    private readonly cl0Reader: SabTelemetryReader;
    private readonly cl0Frame: TelemetryFrame;
    private readonly clReader: SabCl13Cl16Reader;
    private readonly cl17Reader: SabCl17Cl24Reader;
    private readonly scrubber: FlightRecorderScrubber;
    private readonly headless: boolean;
    private readonly camera: OrbitCameraState;
    private readonly safetyCaps: DeviceSafetyCaps;
    private readonly onProbeWasm: (() => Promise<WasmProbeReport>) | null;
    private language: CockpitLanguage;
    private theme: CockpitTheme;
    private activeLens: LensId = 0;
    private demoSimEnabled: boolean;
    private wasmReport: WasmProbeReport;
    private budgetCapUs = 300;
    private maxAgentCap = 16384;
    private rootEl: HTMLDivElement | null = null;
    private titleEl: HTMLHeadingElement | null = null;
    private piiPillEl: HTMLSpanElement | null = null;
    private isoPillEl: HTMLSpanElement | null = null;
    private sabPillEl: HTMLSpanElement | null = null;
    private rendererPillEl: HTMLSpanElement | null = null;
    private wasmPillEl: HTMLSpanElement | null = null;
    private hudEl: HTMLDivElement | null = null;
    private simBtnEl: HTMLButtonElement | null = null;
    private faultBtnEl: HTMLButtonElement | null = null;
    private probeBtnEl: HTMLButtonElement | null = null;
    private themeBtnEl: HTMLButtonElement | null = null;
    private langSelectEl: HTMLSelectElement | null = null;
    private pauseBtnEl: HTMLButtonElement | null = null;
    private backBtnEl: HTMLButtonElement | null = null;
    private fwdBtnEl: HTMLButtonElement | null = null;
    private prevIncBtnEl: HTMLButtonElement | null = null;
    private exportBtnEl: HTMLButtonElement | null = null;
    private scrubInputEl: HTMLInputElement | null = null;
    private scrubberTitleEl: HTMLSpanElement | null = null;
    private evSevBadgeEl: HTMLSpanElement | null = null;
    private evSubEl: HTMLSpanElement | null = null;
    private evMetaEl: HTMLSpanElement | null = null;
    private toastEl: HTMLDivElement | null = null;
    private lensBtns: HTMLButtonElement[] = [];
    private secSums: HTMLSpanElement[] = [];
    private wasmVals: HTMLSpanElement[] = [];
    private coreCards: CardRef[] = [];
    private protoCards: CardRef[] = [];
    private extCards: CardRef[] = [];
    private rafId = 0;
    private frameCounter = 0;
    private writeCursor = 64;
    private faultCount = 0;
    private startTimeMs = 0;
    private lastDomMs = 0;
    private dragging = false;
    private lastPx = 0;
    private lastPy = 0;
    private pointerXNorm = 0.5;
    private pointerYNorm = 0.5;
    private pointerActive = false;

    public constructor(options: CockpitMountOptions) {
        this.container = options.container;
        this.sabI32 = new Int32Array(options.sab);
        this.sabAtomic = typeof SharedArrayBuffer === "function" && options.sab instanceof SharedArrayBuffer;
        this.headless = options.headless === true;
        this.language = options.language ?? "en";
        this.theme = options.theme ?? "light";
        this.demoSimEnabled = options.seedDemoTelemetry !== false;
        this.onProbeWasm = options.onProbeWasm ?? null;
        this.wasmReport = options.wasmReport ?? {
            loaded: false,
            sharedMemory: false,
            abiVersion: 0,
            sabTotalBytes: 0,
            exportFunctionCount: 0,
            kvHandoffOk: false,
            titForTatBps: 0,
            dpfTargetEval: 0,
            note: "Not loaded",
        };
        this.renderer = new WebGpuCockpitRenderer(this.headless, options.shaderBaseUrl ?? "/shaders");
        this.cl0Reader = new SabTelemetryReader(options.sab);
        this.cl0Frame = createEmptyTelemetryFrame();
        this.clReader = new SabCl13Cl16Reader(options.sab);
        this.cl17Reader = new SabCl17Cl24Reader(options.sab);
        this.scrubber = new FlightRecorderScrubber(options.sab);
        this.camera = createDefaultCamera();
        this.safetyCaps = createDefaultSafetyCaps();
    }

    private sabStore(idx: number, val: number): void {
        if (this.sabAtomic) {
            Atomics.store(this.sabI32, idx, val | 0);
        } else {
            this.sabI32[idx] = val | 0;
        }
    }

    private seedInitialTelemetry(): void {
        this.writeSimulatedTick(1, false);
        for (let i = 0; i < 64; i += 1) {
            const sub = (i % 7) + 1;
            const sev = i === 18 || i === 44 ? FlightSeverity.Critical : i === 29 || i === 55 ? FlightSeverity.Abort : i % 11 === 0 ? FlightSeverity.Warn : FlightSeverity.Info;
            this.scrubber.writeSlot(i, {
                frameSeq: i + 1,
                timestampUsLo: (100000 + i * 16667) >>> 0,
                timestampUsHi: 0,
                subsystem: sub,
                severity: sev,
                epoch: 100 + Math.floor(i / 4),
                nodeId: (i * 19 + 7) & 0xffff,
                errorCode: sev >= FlightSeverity.Abort ? 0x100 + sub : 0,
                metricA: 120 + (i % 9) * 18,
                metricB: 960 + (i % 7) * 52,
                gpuUs: 138 + (sev >= FlightSeverity.Warn ? 92 : (i % 6) * 12),
                agentCount: Math.max(4096, 16384 - (sev >= FlightSeverity.Abort ? 3072 : 0)),
                digest0: (0x504d0000 + i * 31) >>> 0,
                digest1: (0x9e3779b9 ^ (i * 17)) >>> 0,
                digest2: (0x85ebca6b + sub * 13) >>> 0,
                digest3: (0xc2b2ae35 ^ sev) >>> 0,
            });
        }
        this.writeCursor = 64;
        this.sabStore(CL3_FR_WRITE_HEAD, this.writeCursor);
        this.scrubber.syncHead(63);
    }

    private writeSimulatedTick(seq: number, faultSpike: boolean): void {
        const readP = seq % 3;
        const readyP = (seq + 1) % 3;
        const writeP = (seq + 2) % 3;
        const epoch = 128 + seq;
        const psw = readP | (readyP << 2) | (writeP << 4) | (1 << 6) | ((epoch & 0x01ffffff) << 7);
        this.sabStore(CL0_MAGIC, SAB_MAGIC_BASE);
        this.sabStore(CL0_ABI_VERSION, SAB_ABI_VERSION);
        this.sabStore(CL0_PLANE_STATE_WORD, psw);
        this.sabStore(CL1_SPSC_WRITE_HEAD, 64 + seq * 3);
        this.sabStore(CL2_SPSC_READ_TAIL, 42 + seq * 3);
        this.sabStore(CL3_FR_WRITE_HEAD, this.writeCursor);
        this.sabStore(CL3_FR_WRAP_COUNT, 0);
        this.sabStore(CL3_FR_ANOMALY_FLAG, faultSpike || this.faultCount > 0 ? 1 : 0);
        this.sabStore(CL4_COMPUTE_QUANTUM_US, faultSpike ? 3800 : 7600);

        this.sabStore(CL5_EXT_MAGIC, SAB_MAGIC_CL5);
        this.sabStore(CL5_FEATURE_MASK, 0x3f);
        this.sabStore(CL5_EXT_MAGIC + 2, epoch);
        this.sabStore(CL5_EXT_MAGIC + 3, 1);
        this.sabStore(CL5_EXT_MAGIC + 4, 24832);
        this.sabStore(CL5_EXT_MAGIC + 5, 32);
        this.sabStore(CL6_JIT_ACTIVE_TILE_K - 5, 0x41a2b3c4);
        this.sabStore(CL6_JIT_ACTIVE_TILE_K - 3, 420 + (seq % 14) * 5);
        this.sabStore(CL6_JIT_ACTIVE_TILE_K - 2, 128 + seq);
        this.sabStore(CL6_JIT_ACTIVE_TILE_K - 1, 4);
        this.sabStore(CL6_JIT_ACTIVE_TILE_K, 16);
        this.sabStore(CL7_DAG_COMMITTED_WAVE - 1, epoch);
        this.sabStore(CL7_DAG_COMMITTED_WAVE, 44 + Math.floor(seq / 2));
        this.sabStore(CL7_DAG_COMMITTED_WAVE + 1, 960 + seq * 4);
        this.sabStore(CL7_DAG_COMMITTED_WAVE + 2, 11);
        this.sabStore(CL7_DAG_COMMITTED_WAVE + 3, this.faultCount);
        this.sabStore(CL8_OLIA_CWND_BYTES - 3, 12582912);
        this.sabStore(CL8_OLIA_CWND_BYTES - 2, 2048 + seq * 12);
        this.sabStore(CL8_OLIA_CWND_BYTES - 1, 1);
        this.sabStore(CL8_OLIA_CWND_BYTES, 131072);
        this.sabStore(CL8_OLIA_CWND_BYTES + 1, 12);
        this.sabStore(CL8_OLIA_CWND_BYTES + 2, 2 + this.faultCount);

        this.sabStore(CL9_EXT_MAGIC, SAB_MAGIC_CL9);
        this.sabStore(CL9_EXT_VERSION, SAB_ABI_VERSION);
        this.sabStore(CL9_EXT_MAGIC + 2, 4);
        this.sabStore(CL9_EXT_MAGIC + 5, 4096 + seq * 8);
        this.sabStore(CL9_EXT_MAGIC + 6, this.faultCount);
        this.sabStore(CL10_IVC_LEAF_PROOFS, 256 + seq);
        this.sabStore(CL10_IVC_LEAF_PROOFS + 1, 64 + Math.floor(seq / 4));
        this.sabStore(CL10_IVC_LEAF_PROOFS + 2, 64);
        this.sabStore(CL10_IVC_LEAF_PROOFS + 6, 25624);
        this.sabStore(CL11_MOE_BATCHES_ROUTED, 80 + seq);
        this.sabStore(CL11_MOE_BATCHES_ROUTED + 1, 10240 + seq * 64);
        this.sabStore(CL11_MOE_BATCHES_ROUTED + 8, 14200 + (seq % 11) * 180);
        this.sabStore(CL12_POST_PASSED, 96 + Math.floor(seq / 3));
        this.sabStore(CL12_POST_PASSED + 2, 3900);
        this.sabStore(CL12_POST_PASSED + 4, 96);

        const setLine = (off: number, magic: number, words: readonly number[]): void => {
            this.sabStore(off, magic);
            this.sabStore(off + 1, CL_VERSION_1);
            for (let i = 0; i < words.length; i += 1) {
                this.sabStore(off + 2 + i, words[i]);
            }
        };
        setLine(CL13_WORD_OFFSET, CL13_MAGIC, [16, 15, 64, 12, 32, 8192, 4096 + seq, 4095 + seq, this.faultCount, this.faultCount > 0 ? 5 : -1, 1, 128, 32768, 4194304]);
        setLine(CL14_WORD_OFFSET, CL14_MAGIC, [18, 4, 3, 20, 4, 256 + seq, 25624, 192, 5, 64 + seq, this.faultCount, 24]);
        setLine(CL15_WORD_OFFSET, CL15_MAGIC, [5, 16, 16, 8192, 2410 + (seq % 200), 18, 632, 2844, 1, 4, 4096, 512]);
        setLine(CL16_WORD_OFFSET, CL16_MAGIC, [24 + Math.floor(seq / 8), 8 + Math.floor(seq / 16), 3, 1840 + seq * 5, 1, 8, 12, 14 + this.faultCount, 1240 + seq, 610 + seq]);

        writeCl17To24LineWithChecksum(this.sabI32, CL17_WORD_OFFSET, CL17_MAGIC, [128, 512, 64, 1152, 2844, 100, 95, 16, 671, 32, 4, 64, 1152, 190, 340, 179, 1, 4, 4, 12], this.sabAtomic);
        writeCl17To24LineWithChecksum(this.sabI32, CL18_WORD_OFFSET, CL18_MAGIC, [16384, 14, 64, 14, 32, 16384, 14, 64, 16, 2, 12 + seq, 1, 184 + (seq % 9), 92 + (seq % 7), 61 + (seq % 5), 0x41b2c3d4, 0x19283746, 0x55aa1122, 0x778899aa, epoch], this.sabAtomic);
        writeCl17To24LineWithChecksum(this.sabI32, CL19_WORD_OFFSET, CL19_MAGIC, [4, 5, 12582912, 15204352, 57042534, 312, 0, 6, 18, 4, 1, 9, 412 + seq, 0, 0, 2, 8, 1152, 1, epoch], this.sabAtomic);
        writeCl17To24LineWithChecksum(this.sabI32, CL20_WORD_OFFSET, CL20_MAGIC, [12, 4096, 1, 8, 120 + seq, 64, 96, 32, 8192 + seq, this.faultCount, 64, 4096, 1, 0, 1152, 0x11223344, 0x55667788, 0x99aabbcc, 0xddeeff00, epoch], this.sabAtomic);
        writeCl17To24LineWithChecksum(this.sabI32, CL21_WORD_OFFSET, CL21_MAGIC, [184 + seq, 42 + Math.floor(seq / 4), 48 + Math.floor(seq / 5), this.faultCount, 620 + seq, 310, 144, 144, 18, 48, 16777216, 16777216, 0, 1152, 8380417, 1753, 7856, 16, 11, epoch], this.sabAtomic);
        writeCl17To24LineWithChecksum(this.sabI32, CL22_WORD_OFFSET, CL22_MAGIC, [20, 3, 248 + (seq % 12), 14, 4, 1, epoch, 312 + seq, 4, this.faultCount, this.faultCount, 2, this.faultCount, 1152, 22, 1, 1, 1, this.faultCount > 0 ? 1 : 0, epoch], this.sabAtomic);
        writeCl17To24LineWithChecksum(this.sabI32, CL23_WORD_OFFSET, CL23_MAGIC, [6, 1, 8333, 16384, 256, 32, 32, 16, 32, 3329, 256, 64, 128, 16, 65536, 256, 1152, 23, 1, epoch], this.sabAtomic);
        writeCl17To24LineWithChecksum(this.sabI32, CL24_WORD_OFFSET, CL24_MAGIC, [16, 1024, 1024, Math.floor(seq / 8) + 1, 0x71ab3421, 0x1094ef55, 1, 16, this.faultCount, 1024, 64, 128, 64, 1, 1152, 24, 1, 1, 4820 + seq, epoch], this.sabAtomic);
    }

    public injectChaosFault(): void {
        this.faultCount += 1;
        this.writeCursor = (this.writeCursor + 1) % FLIGHT_RECORDER_CAPACITY;
        this.scrubber.writeSlot(this.writeCursor, {
            frameSeq: 1000 + this.faultCount,
            timestampUsLo: Math.floor(performance.now() * 1000) >>> 0,
            timestampUsHi: 0,
            subsystem: (this.faultCount % 6) + 1,
            severity: FlightSeverity.Critical,
            epoch: 200 + this.faultCount,
            nodeId: 0x0bad + this.faultCount,
            errorCode: 0x504d,
            metricA: 342,
            metricB: 1620,
            gpuUs: 318,
            agentCount: Math.max(1024, this.renderer.getGovernor().currentAgentCount() - 2048),
            digest0: 0xdead0001 ^ this.faultCount,
            digest1: 0x504d464d,
            digest2: 0xbad0cafe ^ this.writeCursor,
            digest3: 0x1337c0de,
        });
        this.sabStore(CL3_FR_WRITE_HEAD, this.writeCursor);
        this.sabStore(CL3_FR_ANOMALY_FLAG, 1);
        this.scrubber.syncHead(this.writeCursor);
        if (this.demoSimEnabled) {
            this.writeSimulatedTick(this.frameCounter + 1, true);
        }
        this.refreshDomSnapshot();
    }

    public async mount(): Promise<void> {
        if (this.headless || typeof document === "undefined") {
            return;
        }
        if (this.demoSimEnabled) {
            this.seedInitialTelemetry();
        }
        this.startTimeMs = performance.now();

        const root = el("div", "pm-root");
        root.setAttribute("data-pm-cockpit", "v2");
        root.setAttribute("data-theme", this.theme);
        document.documentElement.setAttribute("data-theme", this.theme);

        const header = el("header", "pm-header");
        const brandGroup = el("div", "pm-brand-group");
        brandGroup.appendChild(makeLogoSvg());
        const title = el("h1", "pm-title");
        brandGroup.appendChild(title);
        const pills = el("div", "pm-pills");
        const piiPill = el("span", "pm-pill");
        const isoPill = el("span", "pm-pill pm-mono");
        const sabPill = el("span", "pm-pill pm-mono", "SAB 5.1 MiB");
        const renPill = el("span", "pm-pill");
        const wasmPill = el("span", "pm-pill pm-mono");
        pills.append(piiPill, isoPill, sabPill, renPill, wasmPill);
        brandGroup.appendChild(pills);

        const actions = el("div", "pm-actions");
        const simBtn = el("button", "pm-btn");
        simBtn.type = "button";
        const faultBtn = el("button", "pm-btn");
        faultBtn.type = "button";
        faultBtn.setAttribute("data-variant", "danger");
        const probeBtn = el("button", "pm-btn");
        probeBtn.type = "button";
        const langSel = el("select", "pm-select");
        langSel.setAttribute("aria-label", "Language");
        const langs: readonly (readonly [CockpitLanguage, string])[] = [
            ["en", "EN"], ["id", "ID"], ["zh", "\u4e2d\u6587"], ["ja", "\u65e5\u672c\u8a9e"], ["es", "ES"], ["de", "DE"],
        ];
        for (const [code, label] of langs) {
            const opt = el("option", undefined, label);
            opt.value = code;
            if (code === this.language) opt.selected = true;
            langSel.appendChild(opt);
        }
        const themeBtn = el("button", "pm-btn");
        themeBtn.type = "button";
        actions.append(simBtn, faultBtn, probeBtn, langSel, themeBtn);
        header.append(brandGroup, actions);

        const workspace = el("div", "pm-workspace");
        const stage = el("div", "pm-stage");
        const tabs = el("nav", "pm-tabs");
        this.lensBtns = [];
        for (const lens of COCKPIT_LENSES) {
            const b = el("button", "pm-tab");
            b.type = "button";
            b.setAttribute("data-lens", String(lens.id));
            b.addEventListener("click", () => {
                this.activeLens = lens.id;
                this.refreshLabels();
            });
            tabs.appendChild(b);
            this.lensBtns.push(b);
        }

        const canvasCard = el("div", "pm-canvas-card");
        const canvas = el("canvas", "pm-canvas");
        canvas.setAttribute("data-pm-canvas", "active");
        const hud = el("div", "pm-hud pm-num");
        canvasCard.append(canvas, hud);
        this.bindCanvasEvents(canvas);

        const wasmStrip = el("div", "pm-wasm-strip");
        wasmStrip.setAttribute("data-pm-wasm-strip", "live");
        const wKeys = ["WASM Status", "Shared Memory", "ABI Version", "SAB Bytes", "Exports", "Probes"];
        this.wasmVals = [];
        for (const wk of wKeys) {
            const st = el("div", "pm-stat");
            st.appendChild(el("span", "pm-stat-k", wk));
            const v = el("span", "pm-stat-v pm-num", "-");
            st.appendChild(v);
            wasmStrip.appendChild(st);
            this.wasmVals.push(v);
        }
        stage.append(tabs, canvasCard, wasmStrip);

        const rail = el("aside", "pm-rail");
        this.secSums = [];

        const coreDet = el("details", "pm-section");
        coreDet.open = true;
        coreDet.setAttribute("data-pm-section", "cl0-cl12");
        const coreSum = el("summary");
        const coreSumTitle = el("span");
        coreSum.append(coreSumTitle, el("span", "pm-badge pm-mono", "128B CL"));
        const coreBody = el("div", "pm-section-body");
        const coreGrid = el("div", "pm-card-grid");
        this.coreCards = [
            makeClCard(coreGrid, "CL0-CL2 Planes", ["R/M/W", "Epoch", "SPSC Occ"]),
            makeClCard(coreGrid, "CL3-CL4 Sched", ["FR Head", "Anomaly", "Quantum"]),
            makeClCard(coreGrid, "CL5-CL8 Ext", ["ZK Bytes", "JIT us", "DAG Wave", "OLIA cwnd"]),
            makeClCard(coreGrid, "CL9-CL12 Core", ["MAC OK", "IVC Folds", "MoE Batch", "PoST OK"]),
        ];
        coreBody.appendChild(coreGrid);
        coreDet.append(coreSum, coreBody);
        this.secSums.push(coreSumTitle);

        const protoDet = el("details", "pm-section");
        protoDet.open = true;
        protoDet.setAttribute("data-pm-section", "cl13-cl16");
        const protoSum = el("summary");
        const protoSumTitle = el("span");
        protoSum.append(protoSumTitle, el("span", "pm-badge pm-mono", "4 CL"));
        const protoBody = el("div", "pm-section-body");
        const protoGrid = el("div", "pm-card-grid");
        this.protoCards = [
            makeClCard(protoGrid, "CL13 PCG-MPC", ["Parties", "MAC OK", "Aborts"]),
            makeClCard(protoGrid, "CL14 HyperNova", ["Leaves", "Proof B", "Folds"]),
            makeClCard(protoGrid, "CL15 Ternary KV", ["KV Used", "Barriers", "Wt Red."]),
            makeClCard(protoGrid, "CL16 PQ-Onion", ["ML-KEM", "Peeled", "FEC Rec"]),
        ];
        protoBody.appendChild(protoGrid);
        protoDet.append(protoSum, protoBody);
        this.secSums.push(protoSumTitle);

        const extDet = el("details", "pm-section");
        extDet.open = true;
        extDet.setAttribute("data-pm-section", "cl17-cl24");
        const extSum = el("summary");
        const extSumTitle = el("span");
        extSum.append(extSumTitle, el("span", "pm-badge pm-mono", "FNV-1a"));
        const extBody = el("div", "pm-section-body");
        const extGrid = el("div", "pm-card-grid");
        this.extCards = [
            makeClCard(extGrid, "CL17 MLA Latent", ["Ratio", "Bytes/L"]),
            makeClCard(extGrid, "CL18 Prover", ["NTT us", "SC us"]),
            makeClCard(extGrid, "CL19 EAGLE-3", ["Speedup", "KV Xfer"]),
            makeClCard(extGrid, "CL20 MPC-FSS", ["DCF Dom", "MAC OK"]),
            makeClCard(extGrid, "CL21 PQ-Sig", ["ML-DSA", "Loops"]),
            makeClCard(extGrid, "CL22 RLN-DHT", ["Peers", "Slashed"]),
            makeClCard(extGrid, "CL23 Lattice", ["Arity", "Shmem B"]),
            makeClCard(extGrid, "CL24 LoRA/PIR", ["Rank", "Shards"]),
        ];
        extBody.appendChild(extGrid);
        extDet.append(extSum, extBody);
        this.secSums.push(extSumTitle);

        const safeDet = el("details", "pm-section");
        safeDet.open = true;
        safeDet.setAttribute("data-pm-section", "safety");
        const safeSum = el("summary");
        const safeSumTitle = el("span");
        safeSum.append(safeSumTitle, el("span", "pm-badge pm-mono", "SPSC"));
        const safeBody = el("div", "pm-section-body");
        this.buildSafetySliders(safeBody);
        safeDet.append(safeSum, safeBody);
        this.secSums.push(safeSumTitle);

        rail.append(coreDet, protoDet, extDet, safeDet);
        workspace.append(stage, rail);

        const deck = el("footer", "pm-deck");
        deck.setAttribute("data-pm-deck", "flight-recorder");
        const deckTop = el("div", "pm-deck-top");
        const evReadout = el("div", "pm-event-readout");
        const scrubTitle = el("span", "pm-k");
        const evSev = el("span", "pm-badge", "INFO");
        const evSub = el("span", "pm-badge", "Core");
        const evMeta = el("span", "pm-mono");
        evReadout.append(scrubTitle, evSev, evSub, evMeta);
        const toast = el("div", "pm-toast pm-mono");
        toast.setAttribute("data-pm-toast", "export");
        toast.setAttribute("role", "status");
        toast.hidden = true;
        deckTop.append(evReadout, toast);

        const slider = el("input", "pm-range");
        slider.type = "range";
        slider.min = "0";
        slider.max = String(FLIGHT_RECORDER_CAPACITY - 1);
        slider.value = "0";
        slider.setAttribute("aria-label", "Flight Recorder Slot");

        const deckCtrl = el("div", "pm-deck-controls");
        const pauseBtn = el("button", "pm-btn");
        pauseBtn.type = "button";
        const backBtn = el("button", "pm-btn");
        backBtn.type = "button";
        const fwdBtn = el("button", "pm-btn");
        fwdBtn.type = "button";
        const prevIncBtn = el("button", "pm-btn");
        prevIncBtn.type = "button";
        const exportBtn = el("button", "pm-btn");
        exportBtn.type = "button";
        exportBtn.setAttribute("data-variant", "primary");
        deckCtrl.append(pauseBtn, backBtn, fwdBtn, prevIncBtn, exportBtn);
        deck.append(deckTop, slider, deckCtrl);

        simBtn.addEventListener("click", () => {
            this.demoSimEnabled = !this.demoSimEnabled;
            this.refreshLabels();
        });
        faultBtn.addEventListener("click", () => {
            this.injectChaosFault();
        });
        probeBtn.addEventListener("click", () => {
            void this.runWasmProbe();
        });
        langSel.addEventListener("change", () => {
            this.setLanguage(langSel.value as CockpitLanguage);
        });
        themeBtn.addEventListener("click", () => {
            this.theme = this.theme === "light" ? "dark" : "light";
            root.setAttribute("data-theme", this.theme);
            document.documentElement.setAttribute("data-theme", this.theme);
            this.refreshLabels();
        });
        pauseBtn.addEventListener("click", () => {
            if (this.scrubber.isPaused()) this.scrubber.resume();
            else this.scrubber.pause();
            this.refreshLabels();
        });
        backBtn.addEventListener("click", () => {
            this.scrubber.stepBackward(1);
            this.refreshDomSnapshot();
        });
        fwdBtn.addEventListener("click", () => {
            this.scrubber.stepForward(1);
            this.refreshDomSnapshot();
        });
        prevIncBtn.addEventListener("click", () => {
            this.scrubber.findPreviousIncident(0xfe, FlightSeverity.Warn);
            this.refreshDomSnapshot();
        });
        slider.addEventListener("input", () => {
            const slot = Number.parseInt(slider.value, 10);
            if (Number.isFinite(slot)) {
                this.scrubber.scrubTo(slot);
                this.refreshDomSnapshot();
            }
        });
        exportBtn.addEventListener("click", () => {
            this.handleExportClick();
        });

        root.append(header, workspace, deck);
        while (this.container.firstChild !== null) {
            this.container.removeChild(this.container.firstChild);
        }
        this.container.appendChild(root);

        this.rootEl = root;
        this.titleEl = title;
        this.piiPillEl = piiPill;
        this.isoPillEl = isoPill;
        this.sabPillEl = sabPill;
        this.rendererPillEl = renPill;
        this.wasmPillEl = wasmPill;
        this.hudEl = hud;
        this.simBtnEl = simBtn;
        this.faultBtnEl = faultBtn;
        this.probeBtnEl = probeBtn;
        this.themeBtnEl = themeBtn;
        this.langSelectEl = langSel;
        this.pauseBtnEl = pauseBtn;
        this.backBtnEl = backBtn;
        this.fwdBtnEl = fwdBtn;
        this.prevIncBtnEl = prevIncBtn;
        this.exportBtnEl = exportBtn;
        this.scrubInputEl = slider;
        this.scrubberTitleEl = scrubTitle;
        this.evSevBadgeEl = evSev;
        this.evSubEl = evSub;
        this.evMetaEl = evMeta;
        this.toastEl = toast;

        this.refreshLabels();
        this.refreshWasmStrip();
        await this.renderer.init(canvas);
        this.renderer.getGovernor().setLimits(this.budgetCapUs, this.maxAgentCap);
        this.refreshDomSnapshot();
        this.startLoop();
    }

    private bindCanvasEvents(canvas: HTMLCanvasElement): void {
        canvas.addEventListener("pointerdown", (ev: PointerEvent) => {
            this.dragging = true;
            this.lastPx = ev.clientX;
            this.lastPy = ev.clientY;
        });
        window.addEventListener("pointerup", () => {
            this.dragging = false;
        });
        canvas.addEventListener("pointermove", (ev: PointerEvent) => {
            const rect = canvas.getBoundingClientRect();
            this.pointerXNorm = Math.max(0, Math.min(1, (ev.clientX - rect.left) / Math.max(1, rect.width)));
            this.pointerYNorm = Math.max(0, Math.min(1, (ev.clientY - rect.top) / Math.max(1, rect.height)));
            this.pointerActive = true;
            if (this.dragging) {
                this.camera.yawRad += (ev.clientX - this.lastPx) * 0.008;
                this.camera.pitchRad = Math.max(-1.2, Math.min(1.2, this.camera.pitchRad + (ev.clientY - this.lastPy) * 0.008));
                this.lastPx = ev.clientX;
                this.lastPy = ev.clientY;
            }
        });
        canvas.addEventListener("pointerleave", () => {
            this.pointerActive = false;
        });
        canvas.addEventListener("wheel", (ev: WheelEvent) => {
            ev.preventDefault();
            this.camera.distance = Math.max(1.8, Math.min(6.0, this.camera.distance + ev.deltaY * 0.002));
        }, { passive: false });
    }

    private buildSafetySliders(parent: HTMLElement): void {
        const pushSlider = (
            label: string,
            min: number,
            max: number,
            initial: number,
            unit: string,
            onChange: (v: number) => void,
        ): void => {
            const row = el("div", "pm-slider-row");
            const head = el("div", "pm-slider-head");
            head.appendChild(el("span", "pm-k", label));
            const out = el("span", "pm-v pm-num", String(initial) + " " + unit);
            head.appendChild(out);
            const inp = el("input", "pm-range");
            inp.type = "range";
            inp.min = String(min);
            inp.max = String(max);
            inp.value = String(initial);
            inp.setAttribute("aria-label", label);
            inp.addEventListener("input", () => {
                const val = Number.parseInt(inp.value, 10);
                out.textContent = String(val) + " " + unit;
                onChange(val);
            });
            row.append(head, inp);
            parent.appendChild(row);
        };
        pushSlider("GPU Budget Cap", 100, 300, this.budgetCapUs, "us", (v) => {
            this.budgetCapUs = v;
            this.renderer.getGovernor().setLimits(this.budgetCapUs, this.maxAgentCap);
        });
        pushSlider("Max Active Agents", 1024, 16384, this.maxAgentCap, "agents", (v) => {
            this.maxAgentCap = v;
            this.renderer.getGovernor().setLimits(this.budgetCapUs, this.maxAgentCap);
        });
        pushSlider("VRAM Cap", SAFETY_LIMITS.vramMinMiB, SAFETY_LIMITS.vramMaxMiB, this.safetyCaps.maxVramMiB, "MiB", (v) => {
            this.safetyCaps.maxVramMiB = v;
            this.cl0Reader.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.safetyCaps));
        });
        pushSlider("Thermal Duty", SAFETY_LIMITS.thermalMinPct, SAFETY_LIMITS.thermalMaxPct, this.safetyCaps.maxThermalDutyPct, "%", (v) => {
            this.safetyCaps.maxThermalDutyPct = v;
            this.cl0Reader.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.safetyCaps));
        });
        pushSlider("Bandwidth Cap", SAFETY_LIMITS.bwMinMbps, SAFETY_LIMITS.bwMaxMbps, this.safetyCaps.maxBandwidthMbps, "Mbps", (v) => {
            this.safetyCaps.maxBandwidthMbps = v;
            this.cl0Reader.enqueueSpscCommand(encodeSafetyCapsSpscCommand(this.safetyCaps));
        });
    }

    private async runWasmProbe(): Promise<void> {
        if (this.onProbeWasm === null) {
            return;
        }
        try {
            this.wasmReport = await this.onProbeWasm();
        } catch {
            this.wasmReport = { ...this.wasmReport, note: "Probe error" };
        }
        this.refreshWasmStrip();
        this.refreshLabels();
    }

    private handleExportClick(): void {
        const payload = this.exportForensicWindow(256);
        const s = getCockpitStrings(this.language);
        if (this.toastEl !== null) {
            this.toastEl.hidden = false;
            this.toastEl.textContent = s.exportToastLabel + ": FNV64=" + payload.fnv64Hex + " (" + String(payload.json.length) + " B)";
        }
        if (typeof Blob === "function" && typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
            const blob = new Blob([payload.json], { type: "application/json" });
            const url = URL.createObjectURL(blob);
            const a = el("a");
            a.href = url;
            a.download = "planetarymesh_forensic_" + payload.fnv64Hex + ".json";
            document.body.appendChild(a);
            a.click();
            document.body.removeChild(a);
            setTimeout(() => URL.revokeObjectURL(url), 1000);
        }
    }

    public setLanguage(lang: CockpitLanguage): void {
        this.language = lang;
        if (this.langSelectEl !== null) {
            this.langSelectEl.value = lang;
        }
        this.refreshLabels();
        this.refreshDomSnapshot();
    }

    public exportForensicWindow(
        eventCount: number,
    ): { readonly json: string; readonly fnv64Hex: string } {
        const snap = this.clReader.pollZeroAlloc();
        const gov = this.renderer.getGovernor().snapshot();
        const startSlot = this.scrubber.currentCursor() - eventCount + 1;
        const windowEvents = this.scrubber.collectWindowCopy(startSlot, eventCount);
        return buildForensicExportJson(this.frameCounter, gov, snap, windowEvents);
    }

    private refreshWasmStrip(): void {
        const r = this.wasmReport;
        if (this.wasmVals.length < 6) return;
        this.wasmVals[0].textContent = r.loaded ? "Verified" : "Fallback";
        this.wasmVals[1].textContent = r.sharedMemory ? "Shared (SAB)" : r.loaded ? "Linear" : "None";
        this.wasmVals[2].textContent = r.loaded ? "v" + String(r.abiVersion) : "-";
        this.wasmVals[3].textContent = r.sabTotalBytes > 0 ? r.sabTotalBytes.toLocaleString() : "-";
        this.wasmVals[4].textContent = r.loaded ? String(r.exportFunctionCount) + " fn" : "0 fn";
        this.wasmVals[5].textContent = r.loaded
            ? "KV=" + (r.kvHandoffOk ? "OK" : "ERR") + " DPF=" + String(r.dpfTargetEval) + " TfT=" + String(r.titForTatBps)
            : r.note;
    }

    private refreshLabels(): void {
        const s = getCockpitStrings(this.language);
        if (this.titleEl !== null) this.titleEl.textContent = s.title;
        if (this.piiPillEl !== null) {
            this.piiPillEl.textContent = s.piiFreeBadge;
            this.piiPillEl.setAttribute("data-tone", "ok");
        }
        if (this.isoPillEl !== null) {
            const iso = typeof globalThis !== "undefined" && (globalThis as Record<string, unknown>)["crossOriginIsolated"] === true;
            this.isoPillEl.textContent = iso ? "COOP/COEP Isolated" : "Fallback Mode";
            this.isoPillEl.setAttribute("data-tone", iso ? "ok" : "warn");
        }
        if (this.sabPillEl !== null) {
            this.sabPillEl.setAttribute("data-tone", this.sabAtomic ? "info" : "warn");
        }
        if (this.wasmPillEl !== null) {
            this.wasmPillEl.textContent = this.wasmReport.loaded
                ? "WASM " + String(this.wasmReport.exportFunctionCount) + " fn"
                : "WASM Standby";
            this.wasmPillEl.setAttribute("data-tone", this.wasmReport.loaded ? "ok" : "warn");
        }
        if (this.simBtnEl !== null) {
            this.simBtnEl.textContent = this.demoSimEnabled ? s.simulateOnBtn : s.simulateOffBtn;
            this.simBtnEl.setAttribute("data-active", this.demoSimEnabled ? "true" : "false");
        }
        if (this.faultBtnEl !== null) this.faultBtnEl.textContent = s.injectFaultBtn;
        if (this.probeBtnEl !== null) this.probeBtnEl.textContent = s.probeWasmBtn;
        if (this.themeBtnEl !== null) {
            this.themeBtnEl.textContent = this.theme === "light" ? s.themeLightBtn : s.themeDarkBtn;
        }
        if (this.pauseBtnEl !== null) {
            this.pauseBtnEl.textContent = this.scrubber.isPaused() ? s.resumeBtn : s.pauseBtn;
        }
        if (this.backBtnEl !== null) this.backBtnEl.textContent = s.stepBackBtn;
        if (this.fwdBtnEl !== null) this.fwdBtnEl.textContent = s.stepFwdBtn;
        if (this.prevIncBtnEl !== null) this.prevIncBtnEl.textContent = s.prevIncidentBtn;
        if (this.exportBtnEl !== null) this.exportBtnEl.textContent = s.exportForensicBtn;
        if (this.scrubberTitleEl !== null) this.scrubberTitleEl.textContent = s.scrubberHeading;

        const lensNames = [s.lens0, s.lens1, s.lens2, s.lens3, s.lens4];
        for (let i = 0; i < this.lensBtns.length; i += 1) {
            this.lensBtns[i].textContent = lensNames[i] ?? "";
            this.lensBtns[i].setAttribute("data-active", i === this.activeLens ? "true" : "false");
        }
        const secNames = [s.secCoreRuntime, s.secProtocolCl13Cl16, s.secExtendedCl17Cl24, s.secSafetyControls];
        for (let i = 0; i < this.secSums.length; i += 1) {
            this.secSums[i].textContent = secNames[i] ?? "";
        }
    }

    private setBadge(badge: HTMLSpanElement, valid: boolean, okText = "OK", badText = "IDLE"): void {
        badge.textContent = valid ? okText : badText;
        badge.setAttribute("data-tone", valid ? "ok" : "warn");
    }

    private refreshDomSnapshot(): void {
        const s = getCockpitStrings(this.language);
        this.cl0Reader.readInto(this.cl0Frame);
        const f = this.cl0Frame;
        const p = this.clReader.pollZeroAlloc();
        const x = this.cl17Reader.pollZeroAlloc();
        const gov = this.renderer.getGovernor().snapshot();
        const ev = this.scrubber.readCurrentZeroAlloc();
        const backend = this.renderer.getBackendStatus();

        if (this.rendererPillEl !== null) {
            const label =
                backend === "webgpu_hw_ts" ? s.hwTimestampOn :
                backend === "webgpu_ts_pending" ? s.hwTimestampPending :
                s.hwTimestampFallback;
            this.rendererPillEl.textContent = label;
            this.rendererPillEl.setAttribute("data-tone", backend === "webgpu_hw_ts" ? "ok" : "info");
        }

        if (this.hudEl !== null) {
            const lensLabel = [s.lens0, s.lens1, s.lens2, s.lens3, s.lens4][this.activeLens] ?? "";
            const tStr = backend === "fallback_2d" ? "~" + gov.totalGpuUs.toFixed(1) + " us est" : gov.totalGpuUs.toFixed(1) + " us";
            this.hudEl.textContent =
                lensLabel + " | " + tStr + " | " +
                String(gov.agentCount) + " agents | " +
                (backend === "fallback_2d" ? "2D" : "WGPU");
        }

        if (this.coreCards.length >= 4) {
            this.setBadge(this.coreCards[0].badge, f.validBase);
            this.coreCards[0].vals[0].textContent = "P" + String(f.activePlane) + "/P" + String(f.readyPlane) + "/P" + String(f.writePlane);
            this.coreCards[0].vals[1].textContent = String(f.epoch);
            this.coreCards[0].vals[2].textContent = String((f.spscWriteHead - f.spscReadTail) >>> 0) + "/4096";

            this.setBadge(this.coreCards[1].badge, f.frAnomalyFlag === 0, "SYNC", "FAULT");
            this.coreCards[1].vals[0].textContent = String(f.frWriteHead);
            this.coreCards[1].vals[1].textContent = f.frAnomalyFlag > 0 ? "ACTIVE" : "NONE";
            this.coreCards[1].vals[2].textContent = String(f.computeQuantumUs) + " us";

            this.setBadge(this.coreCards[2].badge, f.validCl5);
            this.coreCards[2].vals[0].textContent = String(f.zkProofBytes) + " B";
            this.coreCards[2].vals[1].textContent = String(f.jitCompileUs) + " us";
            this.coreCards[2].vals[2].textContent = String(f.dagCommittedWave);
            this.coreCards[2].vals[3].textContent = String(Math.round(f.oliaCwndBytes / 1024)) + " KiB";

            this.setBadge(this.coreCards[3].badge, f.validCl9);
            this.coreCards[3].vals[0].textContent = String(f.mpcMacChecksPassed);
            this.coreCards[3].vals[1].textContent = String(f.ivcTreeFolds);
            this.coreCards[3].vals[2].textContent = String(f.moeBatchesRouted);
            this.coreCards[3].vals[3].textContent = String(f.postPassed);
        }

        if (this.protoCards.length >= 4) {
            this.setBadge(this.protoCards[0].badge, p.cl13.valid);
            this.protoCards[0].vals[0].textContent = String(p.cl13.numParties);
            this.protoCards[0].vals[1].textContent = String(p.cl13.macChecksPassed);
            this.protoCards[0].vals[2].textContent = String(p.cl13.abortsTriggered);

            this.setBadge(this.protoCards[1].badge, p.cl14.valid);
            this.protoCards[1].vals[0].textContent = String(p.cl14.coveredLeavesLo);
            this.protoCards[1].vals[1].textContent = String(p.cl14.proofBytes) + " B";
            this.protoCards[1].vals[2].textContent = String(p.cl14.foldsVerified);

            this.setBadge(this.protoCards[2].badge, p.cl15.valid);
            this.protoCards[2].vals[0].textContent = String(p.cl15.allocatedKvBlocks) + "/" + String(p.cl15.totalKvBlocks);
            this.protoCards[2].vals[1].textContent = String(p.cl15.activeBarriers);
            this.protoCards[2].vals[2].textContent = (p.cl15.weightReductionX100 / 100).toFixed(2) + "x";

            this.setBadge(this.protoCards[3].badge, p.cl16.valid);
            this.protoCards[3].vals[0].textContent = String(p.cl16.mlkemHandshakesOk);
            this.protoCards[3].vals[1].textContent = String(p.cl16.sphinxPacketsPeeled);
            this.protoCards[3].vals[2].textContent = String(p.cl16.fecBurstRecoveries);
        }

        if (this.extCards.length >= 8) {
            const setExt = (idx: number, valid: boolean, csumOk: boolean, a: string, b: string): void => {
                const badge = this.extCards[idx].badge;
                if (valid && csumOk) {
                    badge.textContent = "FNV OK";
                    badge.setAttribute("data-tone", "ok");
                } else if (!csumOk) {
                    badge.textContent = "TORN";
                    badge.setAttribute("data-tone", "err");
                } else {
                    badge.textContent = "IDLE";
                    badge.setAttribute("data-tone", "warn");
                }
                this.extCards[idx].vals[0].textContent = a;
                this.extCards[idx].vals[1].textContent = b;
            };
            setExt(0, x.cl17.valid, x.cl17.checksumOk, (x.cl17.compressionRatioNum / Math.max(1, x.cl17.compressionRatioDen)).toFixed(2) + "x", String(x.cl17.compressedBytesPerTokenLayer) + " B");
            setExt(1, x.cl18.valid, x.cl18.checksumOk, String(x.cl18.lastNttUs) + " us", String(x.cl18.lastSumcheckUs) + " us");
            setExt(2, x.cl19.valid, x.cl19.checksumOk, (x.cl19.eagle3SpeedupX100 / 100).toFixed(2) + "x", String(x.cl19.totalKvPagesTransferred));
            setExt(3, x.cl20.valid, x.cl20.checksumOk, String(x.cl20.dcfDomainSize), String(x.cl20.spdzMacChecksPassed));
            setExt(4, x.cl21.valid, x.cl21.checksumOk, String(x.cl21.mldsa65VerifiedCount), String(x.cl21.loopixLoopsReturned));
            setExt(5, x.cl22.valid, x.cl22.checksumOk, String(x.cl22.kadActivePeers), String(x.cl22.rlnSybilsSlashed));
            setExt(6, x.cl23.valid, x.cl23.checksumOk, String(x.cl23.foldArity) + "-ary", String(x.cl23.megakernelShmemBytes) + " B");
            setExt(7, x.cl24.valid, x.cl24.checksumOk, "r=" + String(x.cl24.loraRank), String(x.cl24.pirShardCount));
        }

        const sev = decodeSev(ev.severity, s);
        if (this.evSevBadgeEl !== null) {
            this.evSevBadgeEl.textContent = sev.label;
            this.evSevBadgeEl.setAttribute("data-tone", sev.tone);
        }
        if (this.evSubEl !== null) {
            this.evSubEl.textContent = decodeSub(ev.subsystem, s);
        }
        if (this.evMetaEl !== null) {
            this.evMetaEl.textContent =
                "slot #" + String(ev.slotIndex) +
                " | seq " + String(ev.frameSeq) +
                " | ep " + String(ev.epoch) +
                " | " + String(ev.gpuUs) + " us | " +
                String(ev.agentCount) + " agents";
        }
        if (this.scrubInputEl !== null) {
            this.scrubInputEl.value = String(ev.slotIndex);
        }
    }

    private startLoop(): void {
        if (typeof requestAnimationFrame === "undefined") {
            return;
        }
        const tick = (nowMs: number): void => {
            this.frameCounter += 1;
            const timeSec = (nowMs - this.startTimeMs) / 1000;
            if (this.demoSimEnabled && !this.scrubber.isPaused() && this.frameCounter % 20 === 0) {
                this.writeSimulatedTick(Math.floor(this.frameCounter / 20), false);
                this.writeCursor = (this.writeCursor + 1) % FLIGHT_RECORDER_CAPACITY;
                this.scrubber.writeSlot(this.writeCursor, {
                    frameSeq: 64 + Math.floor(this.frameCounter / 20),
                    timestampUsLo: Math.floor(nowMs * 1000) >>> 0,
                    timestampUsHi: 0,
                    subsystem: (this.frameCounter % 7) + 1,
                    severity: FlightSeverity.Info,
                    epoch: 128 + Math.floor(this.frameCounter / 20),
                    nodeId: (this.frameCounter * 13) & 0xffff,
                    errorCode: 0,
                    metricA: 150,
                    metricB: 960,
                    gpuUs: Math.round(145 + Math.sin(timeSec) * 28),
                    agentCount: this.renderer.getGovernor().currentAgentCount(),
                    digest0: 0x504d0001 ^ this.frameCounter,
                    digest1: 0x11223344,
                    digest2: 0x55667788,
                    digest3: 0x99aabbcc,
                });
                this.scrubber.syncHead(this.writeCursor);
            }

            const recentEvents: FlightRecorderEvent[] = [];
            for (let i = 0; i < 64; i += 2) {
                recentEvents.push(this.scrubber.readSlotZeroAlloc(this.writeCursor - i, {
                    slotIndex: 0, frameSeq: 0, timestampUsLo: 0, timestampUsHi: 0,
                    subsystem: 0, severity: 0, epoch: 0, nodeId: 0, errorCode: 0,
                    metricA: 0, metricB: 0, gpuUs: 0, agentCount: 0,
                    digest0: 0, digest1: 0, digest2: 0, digest3: 0,
                }));
            }

            this.cl0Reader.readInto(this.cl0Frame);
            const pSnap = this.clReader.pollZeroAlloc();
            const xSnap = this.cl17Reader.pollZeroAlloc();

            const res = this.renderer.renderFrame({
                lensId: this.activeLens,
                theme: this.theme,
                camera: this.camera,
                pointerXNorm: this.pointerXNorm,
                pointerYNorm: this.pointerYNorm,
                pointerActive: this.pointerActive,
                paused: this.scrubber.isPaused(),
                cl0To12: this.cl0Frame,
                cl13To16: pSnap,
                cl17To24: xSnap,
                scrubberSlot: this.scrubber.currentCursor(),
                recentEvents,
                safetyCaps: this.safetyCaps,
                timeSec,
            });
            if (res.canvasReplaced !== undefined) {
                this.bindCanvasEvents(res.canvasReplaced);
            }

            if (nowMs - this.lastDomMs >= 160) {
                this.lastDomMs = nowMs;
                this.refreshDomSnapshot();
            }
            this.rafId = requestAnimationFrame(tick);
        };
        this.rafId = requestAnimationFrame(tick);
    }

    public unmount(): void {
        if (this.rafId !== 0 && typeof cancelAnimationFrame !== "undefined") {
            cancelAnimationFrame(this.rafId);
            this.rafId = 0;
        }
        this.renderer.destroy();
        if (this.rootEl !== null && this.rootEl.parentNode === this.container) {
            this.container.removeChild(this.rootEl);
        }
        this.rootEl = null;
    }
}

export async function mountPlanetaryMeshCockpit(
    options: CockpitMountOptions,
): Promise<PlanetaryMeshCockpitApp> {
    const app = new PlanetaryMeshCockpitApp(options);
    await app.mount();
    return app;
}