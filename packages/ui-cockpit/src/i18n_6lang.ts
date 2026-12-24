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
  readonly themeEverforestBtn: string;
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

const K = "title|gpuBudgetLabel|hwTimestampOn|hwTimestampPending|hwTimestampFallback|agentCountLabel|scrubberHeading|pauseBtn|resumeBtn|stepBackBtn|stepFwdBtn|prevIncidentBtn|exportForensicBtn|cl15Title|piiFreeBadge|lens0|lens1|lens2|lens3|lens4|simulateOnBtn|simulateOffBtn|injectFaultBtn|probeWasmBtn|themeLightBtn|themeDarkBtn|themeEverforestBtn|secCoreRuntime|secProtocolCl13Cl16|secExtendedCl17Cl24|secSafetyControls|sevInfo|sevWarn|sevAbort|sevCritical|subNone|subSparseMoe|subOpfsPost|subWhirPcd|exportToastLabel|consoleBtn|orbitOnBtn|orbitOffBtn|resetCamBtn|consoleRunBtn".split("|");
const INV = { cl13Title: "CL13 PCG-MPC", cl14Title: "CL14 HyperNova", cl16Title: "CL16 PQ-Onion", subDagBft: "DAG-BFT", subMpcPcg: "PCG-MPC", subPagedKv: "PagedKV", subPqOnion: "PQ-Onion", mode3d: "3D", modeAscii: "ASCII", modeSplit: "SPLIT" };
const EN = "PlanetaryMesh Instrument|6-Pass GPU Budget|WebGPU Active (HW Timestamp Ready)|WebGPU Active (Timestamp Pending)|3D / ASCII Instrument|Active Agents|Time-Travel Flight Recorder|Pause|Resume|Step -1 Frame|Step +1 Frame|Prev Incident|Export Forensic JSON|CL15 Ternary KV|PII-Free|Hyperbolic Mesh|Global Topology|LatticeFold+ Prover|SAB 5.1 MiB Bus|Chaos Oscilloscope|Live Sim: On|Live Sim: Off|Inject Fault|Probe WASM|Gruvbox Light|Gruvbox Dark|Everforest|CL0-CL12 Core Runtime & Planes|CL13-CL16 Protocol Telemetry|CL17-CL24 Extended Telemetry|Device Safety Controls|INFO|WARN|FAULT|CRITICAL|Core|Sparse MoE|OPFS PoST|WHIR PCD|Exported|>_ Console|Orbit: On|Orbit: Off|Reset|Run";
const RAW: Record<CockpitLanguage, string> = {
  en: EN,
  id: "Instrumen PlanetaryMesh|Anggaran GPU 6-Pass|WebGPU Aktif (Cap Waktu HW Siap)|WebGPU Aktif (Menunggu Cap Waktu)|Instrumen 3D / ASCII|Agen Aktif|Rekaman Penerbangan Time-Travel|Jeda|Lanjutkan|Mundur 1 Frame|Maju 1 Frame|Insiden Sebelumnya|Ekspor JSON Forensik Bebas PII|CL15 KV Ternary|Bebas PII|Mesh Hiperbolik|Topologi Global|Prover LatticeFold+|Bus SAB 5,1 MiB|Osiloskop Chaos|Sim Langsung: Hidup|Sim Langsung: Mati|Suntik Gangguan|Uji WASM|Gruvbox Terang|Gruvbox Gelap||CL0-CL12 Runtime Inti & Plane|CL13-CL16 Telemetri Protokol|CL17-CL24 Telemetri Lanjutan|Kontrol Keamanan Perangkat||PERINGATAN|GANGGUAN|KRITIS|Inti|MoE Jarang|||Diekspor|>_ Konsol|Orbit: Hidup|Orbit: Mati|Atur Ulang|Jalankan",
  zh: "PlanetaryMesh 仪表盘|6通道 GPU 预算|WebGPU 已启用 (硬件时间戳就绪)|WebGPU 已启用 (等待时间戳)|3D / ASCII 仪表|活跃代理|时光回溯飞行记录仪|暂停|继续|后退 1 帧|前进 1 帧|上一事件|导出取证 JSON|CL15 三值 KV|无 PII|双曲网格|全球拓扑|LatticeFold+ 证明|SAB 5.1 MiB 总线|混沌示波器|模拟: 开|模拟: 关|注入故障|探测 WASM|Gruvbox 浅色|Gruvbox 深色||CL0-CL12 核心运行时|CL13-CL16 协议遥测|CL17-CL24 扩展遥测|设备安全控制|信息|警告|故障|严重|核心|MoE|OPFS|WHIR|已导出|>_ 控制台|旋转: 开|旋转: 关|重置|执行",
  ja: "PlanetaryMesh 計器|6パス GPU 予算|WebGPU 有効 (HW タイムスタンプ)|WebGPU 有効 (待機中)|3D / ASCII 計器|稼働エージェント|フライトレコーダー|一時停止|再開|1フレーム戻る|1フレーム進む|前のインシデント|監査 JSON 出力|CL15 三値 KV|PII フリー|双曲メッシュ|地球トポロジ|LatticeFold+|SAB 5.1 MiB|オシロスコープ|模擬: ON|模擬: OFF|障害注入|WASM 検査|Gruvbox ライト|Gruvbox ダーク||CL0-CL12 コア実行環境|CL13-CL16 プロトコル|CL17-CL24 拡張テレメトリ|安全制御|情報|警告|障害|致命|コア|MoE|OPFS|WHIR|出力済|>_ コンソール|回転: ON|回転: OFF|初期化|実行",
  es: "Instrumento PlanetaryMesh|Presupuesto GPU 6-Pasadas|WebGPU Activo (Timestamp HW)|WebGPU Activo (Pendiente)||Agentes Activos|Registrador de Vuelo|Pausar|Reanudar|Paso -1 Frame|Paso +1 Frame|Incidente Anterior|Exportar JSON Forense|CL15 KV Ternario|Sin PII|Malla Hiperbólica|Topología Global|Prover LatticeFold+|Bus SAB 5.1 MiB|Osciloscopio Caos|Sim: Activa|Sim: Pausa|Inyectar Fallo|Probar WASM|Gruvbox Claro|Gruvbox Oscuro||CL0-CL12 Núcleo y Planos|CL13-CL16 Protocolo|CL17-CL24 Extendida|Controles de Seguridad||AVISO|FALLO|CRÍTICO|Núcleo|MoE|OPFS|WHIR|Exportado|>_ Consola|Órbita: Sí|Órbita: No||Ejecutar",
  de: "|6-Pass GPU-Budget|WebGPU Aktiv (HW-Zeitstempel)|WebGPU Aktiv (Ausstehend)||Aktive Agenten|Flugschreiber||Fortsetzen|Schritt -1 Bild|Schritt +1 Bild|Vorheriger Vorfall|Forensik-JSON Exportieren|CL15 Ternär KV|PII-Frei|Hyperbolisches Netz|Globale Topologie||SAB 5,1 MiB Bus|Chaos-Oszilloskop|Live-Sim: Ein|Live-Sim: Aus|Fehler Auslösen|WASM Prüfen|Gruvbox Hell|Gruvbox Dunkel||CL0-CL12 Kern & Ebenen|CL13-CL16 Protokoll|CL17-CL24 Erweitert|Sicherheitsregler||WARNUNG|FEHLER|KRITISCH|Kern|MoE|OPFS|WHIR|Exportiert|>_ Konsole|Orbit: Ein|Orbit: Aus||Start",
};

const env = EN.split("|");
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