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
  readonly lens0: string;
  readonly lens1: string;
  readonly lens2: string;
  readonly lens3: string;
  readonly lens4: string;
  readonly simulateOnBtn: string;
  readonly simulateOffBtn: string;
  readonly injectFaultBtn: string;
  readonly probeWasmBtn: string;
  readonly verifyBtn: string;
  readonly themeStudioDarkBtn: string;
  readonly themeStudioLightBtn: string;
  readonly themeGruvboxBtn: string;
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

const K = "gpuBudgetLabel|hwTimestampOn|hwTimestampPending|hwTimestampFallback|agentCountLabel|scrubberHeading|pauseBtn|resumeBtn|stepBackBtn|stepFwdBtn|prevIncidentBtn|exportForensicBtn|cl15Title|lens0|lens1|lens2|lens3|lens4|simulateOnBtn|simulateOffBtn|injectFaultBtn|probeWasmBtn|verifyBtn|themeStudioDarkBtn|themeStudioLightBtn|secCoreRuntime|secProtocolCl13Cl16|secExtendedCl17Cl24|secSafetyControls|sevInfo|sevWarn|sevAbort|sevCritical|subNone|subSparseMoe|subOpfsPost|subWhirPcd|exportToastLabel|consoleBtn|orbitOnBtn|orbitOffBtn|resetCamBtn|consoleRunBtn".split("|");
const INV = { title: "planetarymesh", cl13Title: "CL13 PCG-MPC", cl14Title: "CL14 HyperNova", cl16Title: "CL16 PQ-Onion", subDagBft: "DAG-BFT", subMpcPcg: "PCG-MPC", subPagedKv: "PagedKV", subPqOnion: "PQ-Onion", mode3d: "OPT", modeAscii: "ASCII", modeSplit: "SPLIT", themeGruvboxBtn: "Charcoal" };
const RAW: Record<CockpitLanguage, string> = {
  en: "GPU Budget|HW TS|TS Pending|Canvas 2D|Agents|Flight|Pause|Resume|Step -1|Step +1|Prev Inc|Export JSON|CL15 KV|Poincaré|Earth|LatticeFold+|SAB Bus|Chaos|Sim: On|Sim: Off|Fault|Probe|Run Live Invariants|Dark|Light|CL0-CL12 Core|CL13-CL16 Protocol|CL17-CL24 Extended|Safety Caps|INFO|WARN|FAULT|CRIT|Core|MoE|PoST|WHIR|Exported|Console|Orbit: On|Orbit: Off|Reset|Run",
  id: "GPU|TS HW|TS Tunggu|Canvas 2D|Agen|Rekaman|Jeda|Lanjutkan|Mundur 1|Maju 1|Insiden|Ekspor JSON|CL15 KV|Poincaré|Bumi|LatticeFold+|Bus SAB|Chaos|Sim: On|Sim: Off|Gangguan|Uji|Uji Invarian|Gelap|Terang|CL0-CL12 Inti|CL13-CL16 Protokol|CL17-CL24 Lanjutan|Batas Aman|INFO|WARN|GANGGUAN|KRITIS|Inti|MoE|PoST|WHIR|Diekspor|Konsol|Orbit: On|Orbit: Off|Reset|Jalan",
  zh: "GPU|硬件TS|等待TS|Canvas 2D|代理|记录|暂停|继续|后退1|前进1|上事件|导出 JSON|CL15 KV|庞加莱|地球|LatticeFold+|SAB总线|混沌|模拟:开|模拟:关|故障|探测|运行不变量|暗色|亮色|CL0-CL12 核心|CL13-CL16 协议|CL17-CL24 扩展|安全上限|信息|警告|故障|严重|核心|MoE|PoST|WHIR|已导出|控制台|旋转:开|旋转:关|重置|执行",
  ja: "GPU|HW TS|TS待機|Canvas 2D|稼働数|記録|停止|再開|戻す1|進む1|前事象|JSON出力|CL15 KV|ポアンカレ|地球|LatticeFold+|SABバス|カオス|模擬:ON|模擬:OFF|障害|検査|不変条件実行|暗色|明色|CL0-CL12 コア|CL13-CL16 プロトコル|CL17-CL24 拡張|安全上限|情報|警告|障害|致命|コア|MoE|PoST|WHIR|出力済|コンソール|回転:ON|回転:OFF|初期化|実行",
  es: "GPU|TS HW|TS Pend|Canvas 2D|Agentes|Vuelo|Pausa|Reanudar|Paso -1|Paso +1|Inc Prev|Exportar JSON|CL15 KV|Poincaré|Tierra|LatticeFold+|Bus SAB|Caos|Sim: On|Sim: Off|Fallo|Probar|Ejecutar Inv|Oscuro|Claro|CL0-CL12 Núcleo|CL13-CL16 Protocolo|CL17-CL24 Extendida|Límites|INFO|AVISO|FALLO|CRÍT|Núcleo|MoE|PoST|WHIR|Exportado|Consola|Órbita: On|Órbita: Off|Reset|Ejec",
  de: "GPU|HW TS|TS Offen|Canvas 2D|Agenten|Flug|Pause|Weiter|Schritt -1|Schritt +1|Vorfall|JSON Export|CL15 KV|Poincaré|Erde|LatticeFold+|SAB Bus|Chaos|Sim: Ein|Sim: Aus|Fehler|Prüfen|Invarianten|Dunkel|Hell|CL0-CL12 Kern|CL13-CL16 Protokoll|CL17-CL24 Erweitert|Grenzen|INFO|WARN|FEHLER|KRIT|Kern|MoE|PoST|WHIR|Exportiert|Konsole|Orbit: Ein|Orbit: Aus|Reset|Start",
};

const env = RAW.en.split("|");
const dec = (s: string): CockpitI18nStrings => {
  const o: Record<string, string> = { ...INV }, v = s.split("|");
  for (let i = 0; i < K.length; i += 1) o[K[i]] = v[i] || env[i];
  return o as unknown as CockpitI18nStrings;
};

export const COCKPIT_I18N: Readonly<Record<CockpitLanguage, CockpitI18nStrings>> = {
  en: dec(RAW.en), id: dec(RAW.id), zh: dec(RAW.zh), ja: dec(RAW.ja), es: dec(RAW.es), de: dec(RAW.de),
};

export function getCockpitStrings(lang: CockpitLanguage): CockpitI18nStrings {
  return COCKPIT_I18N[lang];
}