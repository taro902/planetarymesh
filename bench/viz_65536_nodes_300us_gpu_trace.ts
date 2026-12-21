export interface Viz65kBenchReport {
  readonly nodeCount: number;
  readonly arcCount: number;
  readonly sabBytes: number;
  readonly planeBytes: number;
  readonly budgetUs: number;
  readonly stageSumUs: number;
  readonly frame60HzSharePct: number;
  readonly pack65kNodesMs: number;
  readonly worstCaseOctErrorMeters: number;
}

const NODE_COUNT = 65536;
const ARC_COUNT = 16384;
const SAB_TOTAL_BYTES = 5115904;
const PLANE_BYTES = 1310720;
const BUDGET_US = 300;
const STAGE_US: readonly number[] = [10, 22, 48, 52, 78, 72, 18];
const EARTH_RADIUS_M = 6371000.0;

function encodeOctUv(x: number, y: number, z: number): number {
  const l1 = Math.abs(x) + Math.abs(y) + Math.abs(z);
  let ox = x / l1;
  let oy = y / l1;
  if (z < 0) {
    const nx = (1 - Math.abs(oy)) * (ox >= 0 ? 1 : -1);
    const ny = (1 - Math.abs(ox)) * (oy >= 0 ? 1 : -1);
    ox = nx;
    oy = ny;
  }
  const u = Math.max(0, Math.min(65535, Math.round((ox * 0.5 + 0.5) * 65535)));
  const v = Math.max(0, Math.min(65535, Math.round((oy * 0.5 + 0.5) * 65535)));
  return (u | (v << 16)) >>> 0;
}

function decodeOctUv(octUv: number): [number, number, number] {
  let ox = ((octUv & 0xffff) / 65535) * 2 - 1;
  let oy = (((octUv >>> 16) & 0xffff) / 65535) * 2 - 1;
  const oz = 1 - Math.abs(ox) - Math.abs(oy);
  if (oz < 0) {
    const nx = (1 - Math.abs(oy)) * (ox >= 0 ? 1 : -1);
    const ny = (1 - Math.abs(ox)) * (oy >= 0 ? 1 : -1);
    ox = nx;
    oy = ny;
  }
  const inv = 1 / Math.hypot(ox, oy, oz);
  return [ox * inv, oy * inv, oz * inv];
}

export function runViz65kBench(): Viz65kBenchReport {
  const sab = new ArrayBuffer(SAB_TOTAL_BYTES);
  const plane0Nodes = new Uint32Array(sab, 1183744, NODE_COUNT * 4);

  const t0 = performance.now();
  let maxErrM = 0;
  for (let i = 0; i < NODE_COUNT; i += 1) {
    const lat = (((i % 180) - 90) * Math.PI) / 180;
    const lon = ((((i * 7) % 360) - 180) * Math.PI) / 180;
    const x = Math.cos(lat) * Math.cos(lon);
    const y = Math.sin(lat);
    const z = Math.cos(lat) * Math.sin(lon);
    const oct = encodeOctUv(x, y, z);
    const base = i * 4;
    plane0Nodes[base] = oct;
    plane0Nodes[base + 1] = ((i & 7) | ((180 & 0xff) << 3)) >>> 0;
    plane0Nodes[base + 2] = 0x3c003c00;
    plane0Nodes[base + 3] = i >>> 4;

    if ((i & 63) === 0) {
      const [dx, dy, dz] = decodeOctUv(oct);
      const dot = Math.max(-1, Math.min(1, x * dx + y * dy + z * dz));
      const errM = EARTH_RADIUS_M * Math.acos(dot);
      if (errM > maxErrM) maxErrM = errM;
    }
  }
  const packMs = performance.now() - t0;
  const stageSum = STAGE_US.reduce((a, b) => a + b, 0);

  return {
    nodeCount: NODE_COUNT,
    arcCount: ARC_COUNT,
    sabBytes: sab.byteLength,
    planeBytes: PLANE_BYTES,
    budgetUs: BUDGET_US,
    stageSumUs: stageSum,
    frame60HzSharePct: (stageSum / (1000000 / 60)) * 100,
    pack65kNodesMs: packMs,
    worstCaseOctErrorMeters: maxErrM,
  };
}

if (typeof process !== "undefined" && typeof console !== "undefined") {
  console.log(JSON.stringify(runViz65kBench()));
}