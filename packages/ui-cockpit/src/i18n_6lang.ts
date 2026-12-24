import type { CockpitLanguage } from "./webgpu_types.js";

export interface CockpitI18nStrings {
    readonly title: string;
    readonly gpuBudgetLabel: string;
    readonly hwTimestampOn: string;
    readonly hwTimestampPending: string;
    readonly hwTimestampFallback: string;
    readonly agentCountLabel: string;
    readonly scrubberHeading: string;
    readonly pauseBtn: string;
    readonly resumeBtn: string;
    readonly stepBackBtn: string;
    readonly stepFwdBtn: string;
    readonly prevIncidentBtn: string;
    readonly exportForensicBtn: string;
    readonly cl13Title: string;
    readonly cl14Title: string;
    readonly cl15Title: string;
    readonly cl16Title: string;
    readonly piiFreeBadge: string;
    readonly lens0: string;
    readonly lens1: string;
    readonly lens2: string;
    readonly lens3: string;
    readonly lens4: string;
    readonly simulateOnBtn: string;
    readonly simulateOffBtn: string;
    readonly injectFaultBtn: string;
    readonly probeWasmBtn: string;
    readonly themeLightBtn: string;
    readonly themeDarkBtn: string;
    readonly secCoreRuntime: string;
    readonly secProtocolCl13Cl16: string;
    readonly secExtendedCl17Cl24: string;
    readonly secSafetyControls: string;
    readonly sevInfo: string;
    readonly sevWarn: string;
    readonly sevAbort: string;
    readonly sevCritical: string;
    readonly subNone: string;
    readonly subDagBft: string;
    readonly subMpcPcg: string;
    readonly subSparseMoe: string;
    readonly subOpfsPost: string;
    readonly subWhirPcd: string;
    readonly subPagedKv: string;
    readonly subPqOnion: string;
    readonly exportToastLabel: string;
    readonly consoleBtn: string;
    readonly orbitOnBtn: string;
    readonly orbitOffBtn: string;
    readonly resetCamBtn: string;
    readonly mode3d: string;
    readonly modeAscii: string;
    readonly modeSplit: string;
    readonly consoleRunBtn: string;
}

const INV = {
    cl13Title: "CL13 PCG-MPC",
    cl14Title: "CL14 HyperNova",
    cl16Title: "CL16 PQ-Onion",
    subDagBft: "DAG-BFT",
    subMpcPcg: "PCG-MPC",
    subPagedKv: "PagedKV",
    subPqOnion: "PQ-Onion",
    mode3d: "3D",
    modeAscii: "ASCII",
    modeSplit: "SPLIT",
};

const mk = (p: Omit<CockpitI18nStrings, keyof typeof INV>): CockpitI18nStrings => ({ ...INV, ...p });

export const COCKPIT_I18N: Readonly<Record<CockpitLanguage, CockpitI18nStrings>> = {
    en: mk({
        title: "PlanetaryMesh Instrument",
        gpuBudgetLabel: "6-Pass GPU Budget",
        hwTimestampOn: "WebGPU Active (HW Timestamp Ready)",
        hwTimestampPending: "WebGPU Active (Timestamp Pending)",
        hwTimestampFallback: "3D / ASCII Instrument",
        agentCountLabel: "Active Agents",
        scrubberHeading: "Time-Travel Flight Recorder",
        pauseBtn: "Pause",
        resumeBtn: "Resume",
        stepBackBtn: "Step -1 Frame",
        stepFwdBtn: "Step +1 Frame",
        prevIncidentBtn: "Prev Incident",
        exportForensicBtn: "Export Forensic JSON",
        cl15Title: "CL15 Ternary KV",
        piiFreeBadge: "PII-Free",
        lens0: "Hyperbolic Mesh",
        lens1: "Global Topology",
        lens2: "LatticeFold+ Prover",
        lens3: "SAB 5.1 MiB Bus",
        lens4: "Chaos Oscilloscope",
        simulateOnBtn: "Live Sim: On",
        simulateOffBtn: "Live Sim: Off",
        injectFaultBtn: "Inject Fault",
        probeWasmBtn: "Probe WASM",
        themeLightBtn: "Dark Theme",
        themeDarkBtn: "Light Theme",
        secCoreRuntime: "CL0-CL12 Core Runtime & Planes",
        secProtocolCl13Cl16: "CL13-CL16 Protocol Telemetry",
        secExtendedCl17Cl24: "CL17-CL24 Extended Telemetry",
        secSafetyControls: "Device Safety Controls",
        sevInfo: "INFO",
        sevWarn: "WARN",
        sevAbort: "FAULT",
        sevCritical: "CRITICAL",
        subNone: "Core",
        subSparseMoe: "Sparse MoE",
        subOpfsPost: "OPFS PoST",
        subWhirPcd: "WHIR PCD",
        exportToastLabel: "Exported",
        consoleBtn: ">_ Console",
        orbitOnBtn: "Orbit: On",
        orbitOffBtn: "Orbit: Off",
        resetCamBtn: "Reset",
        consoleRunBtn: "Run",
    }),
    id: mk({
        title: "Instrumen PlanetaryMesh",
        gpuBudgetLabel: "Anggaran GPU 6-Pass",
        hwTimestampOn: "WebGPU Aktif (Cap Waktu HW Siap)",
        hwTimestampPending: "WebGPU Aktif (Menunggu Cap Waktu)",
        hwTimestampFallback: "Instrumen 3D / ASCII",
        agentCountLabel: "Agen Aktif",
        scrubberHeading: "Rekaman Penerbangan Time-Travel",
        pauseBtn: "Jeda",
        resumeBtn: "Lanjutkan",
        stepBackBtn: "Mundur 1 Frame",
        stepFwdBtn: "Maju 1 Frame",
        prevIncidentBtn: "Insiden Sebelumnya",
        exportForensicBtn: "Ekspor JSON Forensik Bebas PII",
        cl15Title: "CL15 KV Ternary",
        piiFreeBadge: "Bebas PII",
        lens0: "Mesh Hiperbolik",
        lens1: "Topologi Global",
        lens2: "Prover LatticeFold+",
        lens3: "Bus SAB 5,1 MiB",
        lens4: "Osiloskop Chaos",
        simulateOnBtn: "Sim Langsung: Hidup",
        simulateOffBtn: "Sim Langsung: Mati",
        injectFaultBtn: "Suntik Gangguan",
        probeWasmBtn: "Uji WASM",
        themeLightBtn: "Tema Gelap",
        themeDarkBtn: "Tema Terang",
        secCoreRuntime: "CL0-CL12 Runtime Inti & Plane",
        secProtocolCl13Cl16: "CL13-CL16 Telemetri Protokol",
        secExtendedCl17Cl24: "CL17-CL24 Telemetri Lanjutan",
        secSafetyControls: "Kontrol Keamanan Perangkat",
        sevInfo: "INFO",
        sevWarn: "PERINGATAN",
        sevAbort: "GANGGUAN",
        sevCritical: "KRITIS",
        subNone: "Inti",
        subSparseMoe: "MoE Jarang",
        subOpfsPost: "OPFS PoST",
        subWhirPcd: "WHIR PCD",
        exportToastLabel: "Diekspor",
        consoleBtn: ">_ Konsol",
        orbitOnBtn: "Orbit: Hidup",
        orbitOffBtn: "Orbit: Mati",
        resetCamBtn: "Atur Ulang",
        consoleRunBtn: "Jalankan",
    }),
    zh: mk({
        title: "PlanetaryMesh \u4eea\u8868\u76d8",
        gpuBudgetLabel: "6\u901a\u9053 GPU \u9884\u7b97",
        hwTimestampOn: "WebGPU \u5df2\u542f\u7528 (\u786c\u4ef6\u65f6\u95f4\u6233\u5c31\u7eea)",
        hwTimestampPending: "WebGPU \u5df2\u542f\u7528 (\u7b49\u5f85\u65f6\u95f4\u6233)",
        hwTimestampFallback: "3D / ASCII \u4eea\u8868",
        agentCountLabel: "\u6d3b\u8dc3\u4ee3\u7406",
        scrubberHeading: "\u65f6\u5149\u56de\u6eaf\u98de\u884c\u8bb0\u5f55\u4eea",
        pauseBtn: "\u6682\u505c",
        resumeBtn: "\u7ee7\u7eed",
        stepBackBtn: "\u540e\u9000 1 \u5e27",
        stepFwdBtn: "\u524d\u8fdb 1 \u5e27",
        prevIncidentBtn: "\u4e0a\u4e00\u4e8b\u4ef6",
        exportForensicBtn: "\u5bfc\u51fa\u53d6\u8bc1 JSON",
        cl15Title: "CL15 \u4e09\u503c KV",
        piiFreeBadge: "\u65e0 PII",
        lens0: "\u53cc\u66f2\u7f51\u683c",
        lens1: "\u5168\u7403\u62d3\u6251",
        lens2: "LatticeFold+ \u8bc1\u660e",
        lens3: "SAB 5.1 MiB \u603b\u7ebf",
        lens4: "\u6df7\u6c8c\u793a\u6ce2\u5668",
        simulateOnBtn: "\u6a21\u62df: \u5f00",
        simulateOffBtn: "\u6a21\u62df: \u5173",
        injectFaultBtn: "\u6ce8\u5165\u6545\u969c",
        probeWasmBtn: "\u63a2\u6d4b WASM",
        themeLightBtn: "\u6df1\u8272\u4e3b\u9898",
        themeDarkBtn: "\u6d45\u8272\u4e3b\u9898",
        secCoreRuntime: "CL0-CL12 \u6838\u5fc3\u8fd0\u884c\u65f6",
        secProtocolCl13Cl16: "CL13-CL16 \u534f\u8bae\u9065\u6d4b",
        secExtendedCl17Cl24: "CL17-CL24 \u6269\u5c55\u9065\u6d4b",
        secSafetyControls: "\u8bbe\u5907\u5b89\u5168\u63a7\u5236",
        sevInfo: "\u4fe1\u606f",
        sevWarn: "\u8b66\u544a",
        sevAbort: "\u6545\u969c",
        sevCritical: "\u4e25\u91cd",
        subNone: "\u6838\u5fc3",
        subSparseMoe: "MoE",
        subOpfsPost: "OPFS",
        subWhirPcd: "WHIR",
        exportToastLabel: "\u5df2\u5bfc\u51fa",
        consoleBtn: ">_ \u63a7\u5236\u53f0",
        orbitOnBtn: "\u65cb\u8f6c: \u5f00",
        orbitOffBtn: "\u65cb\u8f6c: \u5173",
        resetCamBtn: "\u91cd\u7f6e",
        consoleRunBtn: "\u6267\u884c",
    }),
    ja: mk({
        title: "PlanetaryMesh \u8a08\u5668",
        gpuBudgetLabel: "6\u30d1\u30b9 GPU \u4e88\u7b97",
        hwTimestampOn: "WebGPU \u6709\u52b9 (HW \u30bf\u30a4\u30e0\u30b9\u30bf\u30f3\u30d7)",
        hwTimestampPending: "WebGPU \u6709\u52b9 (\u5f85\u6a5f\u4e2d)",
        hwTimestampFallback: "3D / ASCII \u8a08\u5668",
        agentCountLabel: "\u7a3c\u50cd\u30a8\u30fc\u30b8\u30a7\u30f3\u30c8",
        scrubberHeading: "\u30d5\u30e9\u30a4\u30c8\u30ec\u30b3\u30fc\u30c0\u30fc",
        pauseBtn: "\u4e00\u6642\u505c\u6b62",
        resumeBtn: "\u518d\u958b",
        stepBackBtn: "1\u30d5\u30ec\u30fc\u30e0\u623b\u308b",
        stepFwdBtn: "1\u30d5\u30ec\u30fc\u30e0\u9032\u3080",
        prevIncidentBtn: "\u524d\u306e\u30a4\u30f3\u30b7\u30c7\u30f3\u30c8",
        exportForensicBtn: "\u76e3\u67fb JSON \u51fa\u529b",
        cl15Title: "CL15 \u4e09\u5024 KV",
        piiFreeBadge: "PII \u30d5\u30ea\u30fc",
        lens0: "\u53cc\u66f2\u30e1\u30c3\u30b7\u30e5",
        lens1: "\u5730\u7403\u30c8\u30dd\u30ed\u30b8",
        lens2: "LatticeFold+",
        lens3: "SAB 5.1 MiB",
        lens4: "\u30aa\u30b7\u30ed\u30b9\u30b3\u30fc\u30d7",
        simulateOnBtn: "\u6a21\u64ec: ON",
        simulateOffBtn: "\u6a21\u64ec: OFF",
        injectFaultBtn: "\u969c\u5bb3\u6ce8\u5165",
        probeWasmBtn: "WASM \u691c\u67fb",
        themeLightBtn: "\u30c0\u30fc\u30af",
        themeDarkBtn: "\u30e9\u30a4\u30c8",
        secCoreRuntime: "CL0-CL12 \u30b3\u30a2\u5b9f\u884c\u74b0\u5883",
        secProtocolCl13Cl16: "CL13-CL16 \u30d7\u30ed\u30c8\u30b3\u30eb",
        secExtendedCl17Cl24: "CL17-CL24 \u62e1\u5f35\u30c6\u30ec\u30e1\u30c8\u30ea",
        secSafetyControls: "\u5b89\u5168\u5236\u5fa1",
        sevInfo: "\u60c5\u5831",
        sevWarn: "\u8b66\u544a",
        sevAbort: "\u969c\u5bb3",
        sevCritical: "\u81f4\u547d",
        subNone: "\u30b3\u30a2",
        subSparseMoe: "MoE",
        subOpfsPost: "OPFS",
        subWhirPcd: "WHIR",
        exportToastLabel: "\u51fa\u529b\u6e08",
        consoleBtn: ">_ \u30b3\u30f3\u30bd\u30fc\u30eb",
        orbitOnBtn: "\u56de\u8ee2: ON",
        orbitOffBtn: "\u56de\u8ee2: OFF",
        resetCamBtn: "\u521d\u671f\u5316",
        consoleRunBtn: "\u5b9f\u884c",
    }),
    es: mk({
        title: "Instrumento PlanetaryMesh",
        gpuBudgetLabel: "Presupuesto GPU 6-Pasadas",
        hwTimestampOn: "WebGPU Activo (Timestamp HW)",
        hwTimestampPending: "WebGPU Activo (Pendiente)",
        hwTimestampFallback: "Instrumento 3D / ASCII",
        agentCountLabel: "Agentes Activos",
        scrubberHeading: "Registrador de Vuelo",
        pauseBtn: "Pausar",
        resumeBtn: "Reanudar",
        stepBackBtn: "Paso -1 Frame",
        stepFwdBtn: "Paso +1 Frame",
        prevIncidentBtn: "Incidente Anterior",
        exportForensicBtn: "Exportar JSON Forense",
        cl15Title: "CL15 KV Ternario",
        piiFreeBadge: "Sin PII",
        lens0: "Malla Hiperb\u00f3lica",
        lens1: "Topolog\u00eda Global",
        lens2: "Prover LatticeFold+",
        lens3: "Bus SAB 5.1 MiB",
        lens4: "Osciloscopio Caos",
        simulateOnBtn: "Sim: Activa",
        simulateOffBtn: "Sim: Pausa",
        injectFaultBtn: "Inyectar Fallo",
        probeWasmBtn: "Probar WASM",
        themeLightBtn: "Tema Oscuro",
        themeDarkBtn: "Tema Claro",
        secCoreRuntime: "CL0-CL12 N\u00facleo y Planos",
        secProtocolCl13Cl16: "CL13-CL16 Protocolo",
        secExtendedCl17Cl24: "CL17-CL24 Extendida",
        secSafetyControls: "Controles de Seguridad",
        sevInfo: "INFO",
        sevWarn: "AVISO",
        sevAbort: "FALLO",
        sevCritical: "CR\u00cdTICO",
        subNone: "N\u00facleo",
        subSparseMoe: "MoE",
        subOpfsPost: "OPFS",
        subWhirPcd: "WHIR",
        exportToastLabel: "Exportado",
        consoleBtn: ">_ Consola",
        orbitOnBtn: "\u00d3rbita: S\u00ed",
        orbitOffBtn: "\u00d3rbita: No",
        resetCamBtn: "Reset",
        consoleRunBtn: "Ejecutar",
    }),
    de: mk({
        title: "PlanetaryMesh Instrument",
        gpuBudgetLabel: "6-Pass GPU-Budget",
        hwTimestampOn: "WebGPU Aktiv (HW-Zeitstempel)",
        hwTimestampPending: "WebGPU Aktiv (Ausstehend)",
        hwTimestampFallback: "3D / ASCII Instrument",
        agentCountLabel: "Aktive Agenten",
        scrubberHeading: "Flugschreiber",
        pauseBtn: "Pause",
        resumeBtn: "Fortsetzen",
        stepBackBtn: "Schritt -1 Bild",
        stepFwdBtn: "Schritt +1 Bild",
        prevIncidentBtn: "Vorheriger Vorfall",
        exportForensicBtn: "Forensik-JSON Exportieren",
        cl15Title: "CL15 Tern\u00e4r KV",
        piiFreeBadge: "PII-Frei",
        lens0: "Hyperbolisches Netz",
        lens1: "Globale Topologie",
        lens2: "LatticeFold+ Prover",
        lens3: "SAB 5,1 MiB Bus",
        lens4: "Chaos-Oszilloskop",
        simulateOnBtn: "Live-Sim: Ein",
        simulateOffBtn: "Live-Sim: Aus",
        injectFaultBtn: "Fehler Ausl\u00f6sen",
        probeWasmBtn: "WASM Pr\u00fcfen",
        themeLightBtn: "Dunkles Design",
        themeDarkBtn: "Helles Design",
        secCoreRuntime: "CL0-CL12 Kern & Ebenen",
        secProtocolCl13Cl16: "CL13-CL16 Protokoll",
        secExtendedCl17Cl24: "CL17-CL24 Erweitert",
        secSafetyControls: "Sicherheitsregler",
        sevInfo: "INFO",
        sevWarn: "WARNUNG",
        sevAbort: "FEHLER",
        sevCritical: "KRITISCH",
        subNone: "Kern",
        subSparseMoe: "MoE",
        subOpfsPost: "OPFS",
        subWhirPcd: "WHIR",
        exportToastLabel: "Exportiert",
        consoleBtn: ">_ Konsole",
        orbitOnBtn: "Orbit: Ein",
        orbitOffBtn: "Orbit: Aus",
        resetCamBtn: "Reset",
        consoleRunBtn: "Start",
    }),
};

export function getCockpitStrings(lang: CockpitLanguage): CockpitI18nStrings {
    return COCKPIT_I18N[lang];
}