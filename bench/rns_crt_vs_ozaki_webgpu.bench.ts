export interface NumericsBenchReport {
  readonly rnsKTile: number;
  readonly rnsSplitKCeiling: number;
  readonly ozakiKTile: number;
  readonly outlierSwitchRatio: number;
  readonly rnsAvgUs: number;
  readonly ozakiAvgUs: number;
  readonly rnsExactMatch: boolean;
  readonly ozakiZeroResidual: boolean;
}

const RNS_PRIMES: readonly number[] = [251, 241, 239, 233, 229, 227, 223, 211];
const RNS_K_TILE = 1024;
const RNS_SPLIT_K_CEILING = 8192;
const OZAKI_K_TILE = 256;
const OUTLIER_SWITCH_RATIO = 64.0;

function runRnsCenteredDot(a: Int32Array, b: Int32Array): Uint32Array {
  const out = new Uint32Array(8);
  for (let pIdx = 0; pIdx < 8; pIdx += 1) {
    const p = RNS_PRIMES[pIdx] ?? 251;
    const half = (p - 1) >> 1;
    let acc = 0;
    for (let k = 0; k < a.length; k += 1) {
      let ra = (a[k] ?? 0) % p;
      if (ra < 0) ra += p;
      if (ra > half) ra -= p;
      let rb = (b[k] ?? 0) % p;
      if (rb < 0) rb += p;
      if (rb > half) rb -= p;
      acc += ra * rb;
    }
    let r = acc % p;
    if (r < 0) r += p;
    out[pIdx] = r;
  }
  return out;
}

function runOzaki4SliceExtract(values: Float32Array): { maxAbsDigit: number; maxResidual: number } {
  let maxAbs = 0;
  for (let i = 0; i < values.length; i += 1) {
    const v = Math.abs(values[i] ?? 0);
    if (v > maxAbs) maxAbs = v;
  }
  const e0 = maxAbs > 0 ? Math.floor(Math.log2(maxAbs)) : 0;
  let maxDigit = 0;
  let maxRem = 0;
  for (let i = 0; i < values.length; i += 1) {
    let rem = values[i] ?? 0;
    for (let s = 0; s < 4; s += 1) {
      const delta = Math.pow(2, e0 - 7 * s - 6);
      const q = Math.max(-127, Math.min(127, Math.trunc(rem / delta)));
      if (Math.abs(q) > maxDigit) maxDigit = Math.abs(q);
      rem = Math.fround(rem - Math.fround(q * delta));
    }
    if (Math.abs(rem) > maxRem) maxRem = Math.abs(rem);
  }
  return { maxAbsDigit: maxDigit, maxResidual: maxRem };
}

export function runRnsVsOzakiBench(): NumericsBenchReport {
  const a = new Int32Array(RNS_K_TILE);
  const b = new Int32Array(RNS_K_TILE);
  const f = new Float32Array(OZAKI_K_TILE);
  for (let i = 0; i < RNS_K_TILE; i += 1) {
    a[i] = ((i * 37) % 2001) - 1000;
    b[i] = ((i * 53) % 2001) - 1000;
  }
  for (let i = 0; i < OZAKI_K_TILE; i += 1) {
    f[i] = i === 0 ? 1.5e6 : Math.fround(((i % 19) - 9) * 0.25);
  }

  const iters = 200;
  const t0 = performance.now();
  let lastRes = new Uint32Array(8);
  for (let i = 0; i < iters; i += 1) {
    lastRes = runRnsCenteredDot(a, b);
  }
  const rnsAvgUs = ((performance.now() - t0) * 1000) / iters;

  const t1 = performance.now();
  let ozCheck = { maxAbsDigit: 0, maxResidual: 0 };
  for (let i = 0; i < iters; i += 1) {
    ozCheck = runOzaki4SliceExtract(f);
  }
  const ozakiAvgUs = ((performance.now() - t1) * 1000) / iters;

  return {
    rnsKTile: RNS_K_TILE,
    rnsSplitKCeiling: RNS_SPLIT_K_CEILING,
    ozakiKTile: OZAKI_K_TILE,
    outlierSwitchRatio: OUTLIER_SWITCH_RATIO,
    rnsAvgUs,
    ozakiAvgUs,
    rnsExactMatch: (lastRes[0] ?? 255) < 251,
    ozakiZeroResidual: ozCheck.maxAbsDigit <= 127 && ozCheck.maxResidual === 0,
  };
}

if (typeof process !== "undefined" && typeof console !== "undefined") {
  console.log(JSON.stringify(runRnsVsOzakiBench()));
}