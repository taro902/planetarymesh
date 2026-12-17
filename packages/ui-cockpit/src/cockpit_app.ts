import {
    FLIGHT_RECORDER_CAPACITY,
    FlightRecorderScrubber,
    FlightSeverity,
} from "./flight_recorder_scrubber.js";
import { buildForensicExportJson } from "./forensic_export.js";
import { getCockpitStrings } from "./i18n_6lang.js";
import { SabCl13Cl16Reader } from "./sab_cl13_cl16_reader.js";
import { WebGpuCockpitRenderer } from "./webgpu_cockpit_renderer.js";
import type { CockpitLanguage, CockpitMountOptions } from "./webgpu_types.js";

export class PlanetaryMeshCockpitApp {
    private readonly container: HTMLElement;
    private readonly renderer: WebGpuCockpitRenderer;
    private readonly clReader: SabCl13Cl16Reader;
    private readonly scrubber: FlightRecorderScrubber;
    private readonly headless: boolean;
    private language: CockpitLanguage;
    private rootEl: HTMLDivElement | null;
    private titleEl: HTMLHeadingElement | null;
    private gpuLineEl: HTMLDivElement | null;
    private cl13El: HTMLDivElement | null;
    private cl14El: HTMLDivElement | null;
    private cl15El: HTMLDivElement | null;
    private cl16El: HTMLDivElement | null;
    private eventLineEl: HTMLDivElement | null;
    private scrubInputEl: HTMLInputElement | null;
    private pauseBtnEl: HTMLButtonElement | null;
    private rafId: number;
    private frameCounter: number;

    public constructor(options: CockpitMountOptions) {
        this.container = options.container;
        this.headless = options.headless === true;
        this.language = options.language ?? "en";
        this.renderer = new WebGpuCockpitRenderer(this.headless);
        this.clReader = new SabCl13Cl16Reader(options.sab);
        this.scrubber = new FlightRecorderScrubber(options.sab);
        this.rootEl = null;
        this.titleEl = null;
        this.gpuLineEl = null;
        this.cl13El = null;
        this.cl14El = null;
        this.cl15El = null;
        this.cl16El = null;
        this.eventLineEl = null;
        this.scrubInputEl = null;
        this.pauseBtnEl = null;
        this.rafId = 0;
        this.frameCounter = 0;
    }

    public async mount(): Promise<void> {
        if (this.headless || typeof document === "undefined") {
            return;
        }
        const root = document.createElement("div");
        root.setAttribute("data-pm-cockpit", "v2");

        const title = document.createElement("h2");
        const canvas = document.createElement("canvas");
        canvas.width = 640;
        canvas.height = 360;

        const gpuLine = document.createElement("div");
        const cl13 = document.createElement("div");
        const cl14 = document.createElement("div");
        const cl15 = document.createElement("div");
        const cl16 = document.createElement("div");
        const eventLine = document.createElement("div");

        const controls = document.createElement("div");
        const pauseBtn = document.createElement("button");
        const backBtn = document.createElement("button");
        const fwdBtn = document.createElement("button");
        const prevIncBtn = document.createElement("button");
        const exportBtn = document.createElement("button");

        const slider = document.createElement("input");
        slider.type = "range";
        slider.min = "0";
        slider.max = String(FLIGHT_RECORDER_CAPACITY - 1);
        slider.value = "0";

        pauseBtn.addEventListener("click", () => {
            if (this.scrubber.isPaused()) {
                this.scrubber.resume();
            } else {
                this.scrubber.pause();
            }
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
            const payload = this.exportForensicWindow(256);
            if (this.eventLineEl !== null) {
                this.eventLineEl.textContent =
                    "FNV64=" + payload.fnv64Hex + " len=" + String(payload.json.length);
            }
        });

        controls.appendChild(pauseBtn);
        controls.appendChild(backBtn);
        controls.appendChild(fwdBtn);
        controls.appendChild(prevIncBtn);
        controls.appendChild(exportBtn);
        controls.appendChild(slider);

        root.appendChild(title);
        root.appendChild(canvas);
        root.appendChild(gpuLine);
        root.appendChild(cl13);
        root.appendChild(cl14);
        root.appendChild(cl15);
        root.appendChild(cl16);
        root.appendChild(eventLine);
        root.appendChild(controls);

        while (this.container.firstChild !== null) {
            this.container.removeChild(this.container.firstChild);
        }
        this.container.appendChild(root);

        this.rootEl = root;
        this.titleEl = title;
        this.gpuLineEl = gpuLine;
        this.cl13El = cl13;
        this.cl14El = cl14;
        this.cl15El = cl15;
        this.cl16El = cl16;
        this.eventLineEl = eventLine;
        this.scrubInputEl = slider;
        this.pauseBtnEl = pauseBtn;

        const strings = getCockpitStrings(this.language);
        backBtn.textContent = strings.stepBackBtn;
        fwdBtn.textContent = strings.stepFwdBtn;
        prevIncBtn.textContent = strings.prevIncidentBtn;
        exportBtn.textContent = strings.exportForensicBtn;
        this.refreshLabels();

        await this.renderer.init(canvas);
        this.startLoop();
    }

    public setLanguage(lang: CockpitLanguage): void {
        this.language = lang;
        this.refreshLabels();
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

    private refreshLabels(): void {
        const s = getCockpitStrings(this.language);
        if (this.titleEl !== null) {
            this.titleEl.textContent = s.title + " [" + s.piiFreeBadge + "]";
        }
        if (this.pauseBtnEl !== null) {
            this.pauseBtnEl.textContent = this.scrubber.isPaused() ? s.resumeBtn : s.pauseBtn;
        }
    }

    private refreshDomSnapshot(): void {
        const s = getCockpitStrings(this.language);
        const snap = this.clReader.pollZeroAlloc();
        const gov = this.renderer.getGovernor().snapshot();
        const ev = this.scrubber.readCurrentZeroAlloc();

        if (this.gpuLineEl !== null) {
            const mode = gov.hardwareTimestampsActive ? s.hwTimestampOn : s.hwTimestampFallback;
            this.gpuLineEl.textContent =
                s.gpuBudgetLabel +
                ": " +
                gov.totalGpuUs.toFixed(1) +
                " us | " +
                s.agentCountLabel +
                ": " +
                String(gov.agentCount) +
                " | " +
                mode;
        }
        if (this.cl13El !== null) {
            this.cl13El.textContent =
                s.cl13Title +
                " n=" +
                String(snap.cl13.numParties) +
                " mac_ok=" +
                String(snap.cl13.macChecksPassed) +
                " aborts=" +
                String(snap.cl13.abortsTriggered);
        }
        if (this.cl14El !== null) {
            this.cl14El.textContent =
                s.cl14Title +
                " nu=" +
                String(snap.cl14.nu) +
                " bytes=" +
                String(snap.cl14.proofBytes) +
                " folds=" +
                String(snap.cl14.foldsVerified);
        }
        if (this.cl15El !== null) {
            this.cl15El.textContent =
                s.cl15Title +
                " kv=" +
                String(snap.cl15.allocatedKvBlocks) +
                "/" +
                String(snap.cl15.totalKvBlocks) +
                " bar=" +
                String(snap.cl15.activeBarriers);
        }
        if (this.cl16El !== null) {
            this.cl16El.textContent =
                s.cl16Title +
                " kem=" +
                String(snap.cl16.mlkemHandshakesOk) +
                " peeled=" +
                String(snap.cl16.sphinxPacketsPeeled) +
                " fec=" +
                String(snap.cl16.fecBurstRecoveries);
        }
        if (this.eventLineEl !== null) {
            this.eventLineEl.textContent =
                s.scrubberHeading +
                " slot=" +
                String(ev.slotIndex) +
                " seq=" +
                String(ev.frameSeq) +
                " sub=" +
                String(ev.subsystem) +
                " sev=" +
                String(ev.severity);
        }
        if (this.scrubInputEl !== null) {
            this.scrubInputEl.value = String(ev.slotIndex);
        }
    }

    private startLoop(): void {
        if (typeof requestAnimationFrame === "undefined") {
            return;
        }
        const tick = (): void => {
            this.frameCounter += 1;
            this.scrubber.syncHead(this.frameCounter);
            this.renderer.renderFrame(this.scrubber.isPaused());
            this.refreshDomSnapshot();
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