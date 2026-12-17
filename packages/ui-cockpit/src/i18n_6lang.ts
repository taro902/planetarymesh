import type { CockpitLanguage } from "./webgpu_types.js";

export interface CockpitI18nStrings {
    readonly title: string;
    readonly gpuBudgetLabel: string;
    readonly hwTimestampOn: string;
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
}

export const COCKPIT_I18N: Readonly<Record<CockpitLanguage, CockpitI18nStrings>> = {
    id: {
        title: "Kokpit Telemetri WebGPU PlanetaryMesh",
        gpuBudgetLabel: "Anggaran GPU 6-Pass (<= 300 us / 1,8000% @ 60 Hz)",
        hwTimestampOn: "Cap Waktu Perangkat Keras Aktif (Readback N-2)",
        hwTimestampFallback: "Estimator Anggaran Deterministik",
        agentCountLabel: "Agen Aktif (Pengendali PI)",
        scrubberHeading: "Rekaman Penerbangan Time-Travel (16.384 Event / 273,07 dtk)",
        pauseBtn: "Jeda",
        resumeBtn: "Lanjutkan",
        stepBackBtn: "Mundur 1 Frame",
        stepFwdBtn: "Maju 1 Frame",
        prevIncidentBtn: "Insiden Sebelumnya",
        exportForensicBtn: "Ekspor JSON Forensik Bebas PII",
        cl13Title: "CL13 Dual-LPN PCG-MPC & SPDZ",
        cl14Title: "CL14 HyperNova 4-Ary CCS & WHIR PCD",
        cl15Title: "CL15 Ternary 1,58-Bit, PagedKV 128K & Subgroups",
        cl16Title: "CL16 ML-KEM-768, Sphinx 3-Hop & FEC Ganda",
        piiFreeBadge: "Tersertifikasi Bebas PII",
    },
    en: {
        title: "PlanetaryMesh WebGPU Telemetry Cockpit",
        gpuBudgetLabel: "6-Pass GPU Budget (<= 300 us / 1.8000% @ 60 Hz)",
        hwTimestampOn: "Hardware Timestamp Query Active (N-2 Readback)",
        hwTimestampFallback: "Deterministic Budget Estimator",
        agentCountLabel: "Active Agents (PI Governor)",
        scrubberHeading: "Time-Travel Flight Recorder (16,384 Events / 273.07 s)",
        pauseBtn: "Pause",
        resumeBtn: "Resume",
        stepBackBtn: "Step -1 Frame",
        stepFwdBtn: "Step +1 Frame",
        prevIncidentBtn: "Prev Incident",
        exportForensicBtn: "Export PII-Free Forensic JSON",
        cl13Title: "CL13 Dual-LPN PCG-MPC & SPDZ",
        cl14Title: "CL14 HyperNova 4-Ary CCS & WHIR PCD",
        cl15Title: "CL15 1.58-Bit Ternary, 128K PagedKV & Subgroups",
        cl16Title: "CL16 ML-KEM-768, 3-Hop Sphinx & Joint FEC",
        piiFreeBadge: "PII-Free Certified",
    },
    zh: {
        title: "PlanetaryMesh WebGPU \u9065\u6d4b\u9a7e\u9a76\u8231",
        gpuBudgetLabel: "6-\u901a\u9053 GPU \u9884\u7b97 (<= 300 us / 1.8000% @ 60 Hz)",
        hwTimestampOn: "\u786c\u4ef6\u65f6\u95f4\u6233\u67e5\u8be2\u5df2\u542f\u7528 (N-2 \u56de\u8bfb)",
        hwTimestampFallback: "\u786e\u5b9a\u6027\u9884\u7b97\u4f30\u8ba1\u5668",
        agentCountLabel: "\u6d3b\u8dc3\u4ee3\u7406\u6570 (PI \u63a7\u5236\u5668)",
        scrubberHeading: "\u65f6\u5149\u56de\u6eaf\u98de\u884c\u8bb0\u5f55\u4eea (16,384 \u4e8b\u4ef6 / 273.07 \u79d2)",
        pauseBtn: "\u6682\u505c",
        resumeBtn: "\u7ee7\u7eed",
        stepBackBtn: "\u540e\u9000 1 \u5e27",
        stepFwdBtn: "\u524d\u8fdb 1 \u5e27",
        prevIncidentBtn: "\u4e0a\u4e00\u4e8b\u4ef6",
        exportForensicBtn: "\u5bfc\u51fa\u65e0 PII \u53d6\u8bc1 JSON",
        cl13Title: "CL13 \u53cc-LPN PCG-MPC \u4e0e SPDZ",
        cl14Title: "CL14 HyperNova 4-\u5143 CCS \u4e0e WHIR PCD",
        cl15Title: "CL15 1.58-\u4f4d\u4e09\u503c\u3001128K PagedKV \u4e0e\u5b50\u7ec4",
        cl16Title: "CL16 ML-KEM-768\u30013-\u8df3 Sphinx \u4e0e\u8054\u5408 FEC",
        piiFreeBadge: "\u65e0 PII \u8ba4\u8bc1",
    },
    ja: {
        title: "PlanetaryMesh WebGPU \u30c6\u30ec\u30e1\u30c8\u30ea\u30b3\u30c3\u30af\u30d4\u30c3\u30c8",
        gpuBudgetLabel: "6\u30d1\u30b9 GPU \u4e88\u7b97 (<= 300 us / 1.8000% @ 60 Hz)",
        hwTimestampOn: "\u30cf\u30fc\u30c9\u30a6\u30a7\u30a2\u30bf\u30a4\u30e0\u30b9\u30bf\u30f3\u30d7\u6709\u52b9 (N-2 \u8aad\u623b)",
        hwTimestampFallback: "\u6c7a\u5b9a\u8ad6\u7684\u4e88\u7b97\u63a8\u5b9a",
        agentCountLabel: "\u7a3c\u50cd\u30a8\u30fc\u30b8\u30a7\u30f3\u30c8 (PI \u5236\u5fa1)",
        scrubberHeading: "\u30d5\u30e9\u30a4\u30c8\u30ec\u30b3\u30fc\u30c0\u30fc\u5dfb\u623b\u3057 (16,384 \u4ef6 / 273.07 \u79d2)",
        pauseBtn: "\u4e00\u6642\u505c\u6b62",
        resumeBtn: "\u518d\u958b",
        stepBackBtn: "1\u30d5\u30ec\u30fc\u30e0\u623b\u308b",
        stepFwdBtn: "1\u30d5\u30ec\u30fc\u30e0\u9032\u3080",
        prevIncidentBtn: "\u524d\u306e\u30a4\u30f3\u30b7\u30c7\u30f3\u30c8",
        exportForensicBtn: "PII\u30ec\u30b9\u30d5\u30a9\u30ec\u30f3\u30b8\u30c3\u30af JSON \u51fa\u529b",
        cl13Title: "CL13 Dual-LPN PCG-MPC & SPDZ",
        cl14Title: "CL14 HyperNova 4-Ary CCS & WHIR PCD",
        cl15Title: "CL15 1.58-Bit \u4e09\u5024\u3001128K PagedKV & Subgroups",
        cl16Title: "CL16 ML-KEM-768\u30013-Hop Sphinx & Joint FEC",
        piiFreeBadge: "PII \u30d5\u30ea\u30fc\u8a8d\u8a3c\u6e08",
    },
    es: {
        title: "Cabina de Telemetr\u00eda WebGPU PlanetaryMesh",
        gpuBudgetLabel: "Presupuesto GPU 6-Pasadas (<= 300 us / 1.8000% @ 60 Hz)",
        hwTimestampOn: "Marcas de Tiempo Hardware Activas (Lectura N-2)",
        hwTimestampFallback: "Estimador Determinista de Presupuesto",
        agentCountLabel: "Agentes Activos (Gobernador PI)",
        scrubberHeading: "Registrador de Vuelo Temporal (16,384 Eventos / 273.07 s)",
        pauseBtn: "Pausar",
        resumeBtn: "Reanudar",
        stepBackBtn: "Paso -1 Fotograma",
        stepFwdBtn: "Paso +1 Fotograma",
        prevIncidentBtn: "Incidente Anterior",
        exportForensicBtn: "Exportar JSON Forense sin PII",
        cl13Title: "CL13 Dual-LPN PCG-MPC y SPDZ",
        cl14Title: "CL14 HyperNova CCS 4-Ario y WHIR PCD",
        cl15Title: "CL15 Ternario 1.58-Bit, PagedKV 128K y Subgroups",
        cl16Title: "CL16 ML-KEM-768, Sphinx 3-Saltos y FEC Conjunto",
        piiFreeBadge: "Certificado sin PII",
    },
    de: {
        title: "PlanetaryMesh WebGPU Telemetrie-Cockpit",
        gpuBudgetLabel: "6-Pass GPU-Budget (<= 300 us / 1.8000% @ 60 Hz)",
        hwTimestampOn: "Hardware-Zeitstempel Aktiv (N-2 R\u00fccklesung)",
        hwTimestampFallback: "Deterministischer Budget-Sch\u00e4tzer",
        agentCountLabel: "Aktive Agenten (PI-Regler)",
        scrubberHeading: "Zeitmaschinen-Flugschreiber (16.384 Ereignisse / 273,07 s)",
        pauseBtn: "Pause",
        resumeBtn: "Fortsetzen",
        stepBackBtn: "Schritt -1 Bild",
        stepFwdBtn: "Schritt +1 Bild",
        prevIncidentBtn: "Vorheriger Vorfall",
        exportForensicBtn: "PII-Freies Forensik-JSON Exportieren",
        cl13Title: "CL13 Dual-LPN PCG-MPC & SPDZ",
        cl14Title: "CL14 HyperNova 4-\u00e4r CCS & WHIR PCD",
        cl15Title: "CL15 1,58-Bit Tern\u00e4r, 128K PagedKV & Subgroups",
        cl16Title: "CL16 ML-KEM-768, 3-Hop Sphinx & Verbund-FEC",
        piiFreeBadge: "PII-Frei Zertifiziert",
    },
};

export function getCockpitStrings(lang: CockpitLanguage): CockpitI18nStrings {
    return COCKPIT_I18N[lang];
}