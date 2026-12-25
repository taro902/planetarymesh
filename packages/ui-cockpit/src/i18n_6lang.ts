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
const INV = { title: "planetarymesh", cl13Title: "CL13 PCG-MPC", cl14Title: "CL14 HyperNova", cl16Title: "CL16 PQ-Onion", subDagBft: "DAG-BFT", subMpcPcg: "PCG-MPC", subPagedKv: "PagedKV", subPqOnion: "PQ-Onion", mode3d: "OPT", modeAscii: "ASCII", modeSplit: "SPLIT", themeGruvboxBtn: "Gruvbox" };
const RAW: Record<CockpitLanguage, string> = {
  en: "6-Pass GPU Budget|WebGPU HW Timestamps|WebGPU Timestamp Pending|Canvas 2D Fallback|Active Agents|Flight Recorder|Pause|Resume|Step -1 Frame|Step +1 Frame|Prev Incident|Export Forensic JSON|CL15 Ternary KV|Hyperbolic Mesh|Global Topology|LatticeFold+ Prover|SAB 5.1 MiB Bus|Chaos Oscilloscope|Sim: On|Sim: Off|Inject Fault|Probe WASM|Verify|Studio Dark|Studio Light|CL0-CL12 Core Runtime|CL13-CL16 Protocol|CL17-CL24 Extended|Safety Controls|INFO|WARN|FAULT|CRITICAL|Core|Sparse MoE|OPFS PoST|WHIR PCD|Exported|>_ Console|Orbit: On|Orbit: Off|Reset|Run",
  id: "Anggaran GPU 6-Pass|WebGPU Cap Waktu HW|Menunggu Cap Waktu|Fallback Canvas 2D|Agen Aktif|Rekaman Penerbangan|Jeda|Lanjutkan|Mundur 1 Frame|Maju 1 Frame|Insiden Sebelumnya|Ekspor JSON Forensik|CL15 KV Ternary|Mesh Hiperbolik|Topologi Global|Prover LatticeFold+|Bus SAB 5,1 MiB|Osiloskop Chaos|Sim: Hidup|Sim: Mati|Suntik Gangguan|Uji WASM|Verifikasi|Studio Gelap|Studio Terang|CL0-CL12 Runtime Inti|CL13-CL16 Protokol|CL17-CL24 Lanjutan|Kontrol Keamanan|INFO|PERINGATAN|GANGGUAN|KRITIS|Inti|MoE Jarang|OPFS PoST|WHIR PCD|Diekspor|>_ Konsol|Orbit: Hidup|Orbit: Mati|Atur Ulang|Jalankan",
  zh: "6通道 GPU 预算|WebGPU 硬件时间戳|等待时间戳|Canvas 2D 回退|活跃代理|飞行记录仪|暂停|继续|后退 1 帧|前进 1 帧|上一事件|导出取证 JSON|CL15 三值 KV|双曲网格|全球拓扑|LatticeFold+ 证明|SAB 5.1 MiB 总线|混沌示波器|模拟: 开|模拟: 关|注入故障|探测 WASM|验证|工作室暗|工作室亮|CL0-CL12 核心运行时|CL13-CL16 协议遥测|CL17-CL24 扩展遥测|安全控制|信息|警告|故障|严重|核心|稀疏 MoE|OPFS PoST|WHIR PCD|已导出|>_ 控制台|旋转: 开|旋转: 关|重置|执行",
  ja: "6パス GPU 予算|WebGPU HW タイムスタンプ|タイムスタンプ待機|Canvas 2D 代替|稼働エージェント|フライトレコーダー|一時停止|再開|1フレーム戻る|1フレーム進む|前のインシデント|監査 JSON 出力|CL15 三値 KV|双曲メッシュ|地球トポロジ|LatticeFold+ 証明|SAB 5.1 MiB バス|オシロスコープ|模擬: ON|模擬: OFF|障害注入|WASM 検査|検証|スタジオ暗|スタジオ明|CL0-CL12 コア実行|CL13-CL16 プロトコル|CL17-CL24 拡張|安全制御|情報|警告|障害|致命|コア|疎 MoE|OPFS PoST|WHIR PCD|出力済|>_ コンソール|回転: ON|回転: OFF|初期化|実行",
  es: "Presupuesto GPU 6-Pasos|WebGPU Marca HW|Marca Pendiente|Respaldo Canvas 2D|Agentes Activos|Registrador de Vuelo|Pausar|Reanudar|Paso -1 Frame|Paso +1 Frame|Incidente Anterior|Exportar JSON Forense|CL15 KV Ternario|Malla Hiperbólica|Topología Global|Prover LatticeFold+|Bus SAB 5.1 MiB|Osciloscopio Caos|Sim: Activa|Sim: Pausa|Inyectar Fallo|Probar WASM|Verificar|Estudio Oscuro|Estudio Claro|CL0-CL12 Núcleo|CL13-CL16 Protocolo|CL17-CL24 Extendida|Controles Seguros|INFO|AVISO|FALLO|CRÍTICO|Núcleo|MoE Disperso|OPFS PoST|WHIR PCD|Exportado|>_ Consola|Órbita: Sí|Órbita: No|Reiniciar|Ejecutar",
  de: "6-Pass GPU-Budget|WebGPU HW-Zeitstempel|Zeitstempel Ausstehend|Canvas 2D Rückfall|Aktive Agenten|Flugschreiber|Pause|Fortsetzen|Schritt -1 Bild|Schritt +1 Bild|Vorheriger Vorfall|Forensik-JSON Export|CL15 Ternär KV|Hyperbolisches Netz|Globale Topologie|LatticeFold+ Prüfer|SAB 5,1 MiB Bus|Chaos-Oszilloskop|Sim: Ein|Sim: Aus|Fehler Auslösen|WASM Prüfen|Prüfen|Studio Dunkel|Studio Hell|CL0-CL12 Kernlaufzeit|CL13-CL16 Protokoll|CL17-CL24 Erweitert|Sicherheitsregler|INFO|WARNUNG|FEHLER|KRITISCH|Kern|Dünnes MoE|OPFS PoST|WHIR PCD|Exportiert|>_ Konsole|Orbit: Ein|Orbit: Aus|Zurücksetzen|Start",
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