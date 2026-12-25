export interface OrbitCameraState {
  yawRad: number; pitchRad: number; distance: number; projBlend: number; targetProjBlend: number;
  yawVel: number; pitchVel: number; zoomVel: number; autoOrbit: boolean; fov: number;
}
export interface ProjBasis {
  cy: number; sy: number; cp: number; sp: number; dist: number; cx: number; cy2: number; sc: number; fov: number;
}
const M = Math, ab = M.abs, mx = M.max, mn = M.min, hy = M.hypot, fin = (v: number, fb: number) => (Number.isFinite(v) ? v : fb), clp = (v: number, a: number, b: number) => mx(a, mn(b, v));
export const createDefaultCamera = (): OrbitCameraState => ({ yawRad: 0.45, pitchRad: 0.34, distance: 2.75, projBlend: 0, targetProjBlend: 0, yawVel: 0, pitchVel: 0, zoomVel: 0, autoOrbit: true, fov: 1.58 });
export const resetCamera = (c: OrbitCameraState): void => { Object.assign(c, createDefaultCamera(), { autoOrbit: c.autoOrbit }); };
export function stepCameraInertia(c: OrbitCameraState, dt: number, drag: boolean, paused: boolean): void {
  if (drag) return;
  const d = clp(fin(dt, 0.016), 0.001, 0.05), dm = M.pow(0.06, d);
  c.yawVel = fin(c.yawVel, 0); c.pitchVel = fin(c.pitchVel, 0); c.zoomVel = fin(c.zoomVel, 0);
  c.yawRad = fin(c.yawRad, 0.45) + c.yawVel * d;
  c.pitchRad = clp(fin(c.pitchRad, 0.34) + c.pitchVel * d, -1.25, 1.25);
  c.distance = clp(fin(c.distance, 2.75) + c.zoomVel * d, 1.55, 6);
  c.yawVel *= dm; c.pitchVel *= dm; c.zoomVel *= dm;
  if (c.autoOrbit && !paused && ab(c.yawVel) < 0.02) c.yawRad += d * 0.22;
}
export function makeProjector(yaw: number, pitch: number, dist: number, cx: number, cy2: number, sc: number, fov = 1.58): ProjBasis {
  const y = fin(yaw, 0.45), p = fin(pitch, 0.34);
  return { cy: M.cos(y), sy: M.sin(y), cp: M.cos(p), sp: M.sin(p), dist: mx(0.5, fin(dist, 2.75)), cx: fin(cx, 320), cy2: fin(cy2, 210), sc: mx(1, fin(sc, 200)), fov: mx(0.1, fin(fov, 1.58)) };
}
export function projectPoint(b: ProjBasis, x: number, y: number, z: number, out: number[]): void {
  const sx = fin(x, 0), sy = fin(y, 0), sz = fin(z, 0), x1 = sx * b.cy + sz * b.sy, z1 = -sx * b.sy + sz * b.cy, y2 = sy * b.cp - z1 * b.sp, z2 = sy * b.sp + z1 * b.cp, iv = b.fov / mx(0.35, b.dist - z2);
  out[0] = b.cx + x1 * iv * b.sc; out[1] = b.cy2 - y2 * iv * b.sc; out[2] = z2; out[3] = iv;
}
export function mat4PerspectiveWebGpu(out: Float32Array, fovYRad: number, aspect: number, near: number, far: number): void {
  const n = fin(near, 0.1), fa = fin(far, 40), f = 1 / M.tan(clp(fin(fovYRad, 0.82), 0.05, M.PI - 0.05) * 0.5), nf = 1 / (ab(n - fa) < 1e-6 ? -1 : n - fa);
  out.fill(0); out[0] = f / mx(fin(aspect, 1), 0.01); out[5] = f; out[10] = fa * nf; out[11] = -1; out[14] = fa * n * nf;
}
export function mat4LookAt(out: Float32Array, ex: number, ey: number, ez: number, tx: number, ty: number, tz: number): void {
  const x0 = fin(ex, 0), y0 = fin(ey, 0), z0 = fin(ez, 2.75), t0 = fin(tx, 0), t1 = fin(ty, 0), t2 = fin(tz, 0);
  let zx = x0 - t0, zy = y0 - t1, zz = z0 - t2, l = hy(zx, zy, zz) || 1; zx /= l; zy /= l; zz /= l;
  let xx = zz, xz = -zx; l = hy(xx, xz) || 1; xx /= l; xz /= l;
  const yx = zy * xz, yy = zz * xx - zx * xz, yz = -zy * xx;
  out.set([xx, yx, zx, 0, 0, yy, zy, 0, xz, yz, zz, 0, -(xx * x0 + xz * z0), -(yx * x0 + yy * y0 + yz * z0), -(zx * x0 + zy * y0 + zz * z0), 1]);
}
export function mat4Mul(out: Float32Array, a: Float32Array, b: Float32Array): void {
  for (let c = 0; c < 16; c += 4) for (let r = 0; r < 4; r += 1) out[c + r] = a[r] * b[c] + a[r + 4] * b[c + 1] + a[r + 8] * b[c + 2] + a[r + 12] * b[c + 3];
}
export function mat4Invert(out: Float32Array, m: Float32Array): boolean {
  const [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, aa, ab0, ac, ad, ae, af] = m;
  const b0 = a0 * a5 - a1 * a4, b1 = a0 * a6 - a2 * a4, b2 = a0 * a7 - a3 * a4, b3 = a1 * a6 - a2 * a5, b4 = a1 * a7 - a3 * a5, b5 = a2 * a7 - a3 * a6;
  const b6 = a8 * ad - a9 * ac, b7 = a8 * ae - aa * ac, b8 = a8 * af - ab0 * ac, b9 = a9 * ae - aa * ad, ba = a9 * af - ab0 * ad, bb = aa * af - ab0 * ae;
  const dt = b0 * bb - b1 * ba + b2 * b9 + b3 * b8 - b4 * b7 + b5 * b6;
  if (!Number.isFinite(dt) || ab(dt) < 1e-12) return false;
  const d = 1 / dt;
  out.set([(a5 * bb - a6 * ba + a7 * b9) * d, (a2 * ba - a1 * bb - a3 * b9) * d, (ad * b5 - ae * b4 + af * b3) * d, (aa * b4 - a9 * b5 - ab0 * b3) * d, (a6 * b8 - a4 * bb - a7 * b7) * d, (a0 * bb - a2 * b8 + a3 * b7) * d, (ae * b2 - ac * b5 - af * b1) * d, (a8 * b5 - aa * b2 + ab0 * b1) * d, (a4 * ba - a5 * b8 + a7 * b6) * d, (a1 * b8 - a0 * ba - a3 * b6) * d, (ac * b4 - ad * b2 + af * b0) * d, (a9 * b2 - a8 * b4 - ab0 * b0) * d, (a5 * b7 - a4 * b9 - a6 * b6) * d, (a0 * b9 - a1 * b7 + a2 * b6) * d, (ad * b1 - ac * b3 - ae * b0) * d, (a8 * b3 - a9 * b1 + aa * b0) * d]);
  return true;
}
export function decodeOctahedralLatLonDeg(packed: number): { latDeg: number; lonDeg: number } {
  const s = (u: number) => clp((u >= 32768 ? u - 65536 : u) / 32767, -1, 1);
  let x = s(packed & 65535), y = s((packed >>> 16) & 65535);
  const z = 1 - ab(x) - ab(y);
  if (z < 0) { const nx = (1 - ab(y)) * (x >= 0 ? 1 : -1); y = (1 - ab(x)) * (y >= 0 ? 1 : -1); x = nx; }
  const l = hy(x, y, z) || 1, k = 180 / M.PI;
  return { latDeg: M.asin(clp(y / l, -1, 1)) * k, lonDeg: M.atan2(x / l, z / l) * k };
}
