export interface OrbitCameraState {
  yawRad: number; pitchRad: number; distance: number; projBlend: number; targetProjBlend: number;
  yawVel: number; pitchVel: number; zoomVel: number; autoOrbit: boolean; fov: number;
}
export interface ProjBasis {
  cy: number; sy: number; cp: number; sp: number; dist: number; cx: number; cy2: number; sc: number; fov: number;
}

export function createDefaultCamera(): OrbitCameraState {
  return { yawRad: 0.45, pitchRad: 0.34, distance: 2.75, projBlend: 0, targetProjBlend: 0, yawVel: 0, pitchVel: 0, zoomVel: 0, autoOrbit: true, fov: 1.58 };
}
export function resetCamera(c: OrbitCameraState): void {
  Object.assign(c, createDefaultCamera(), { autoOrbit: c.autoOrbit });
}
export function stepCameraInertia(c: OrbitCameraState, dt: number, drag: boolean, paused: boolean): void {
  if (drag) return;
  const d = Math.min(0.05, Math.max(0.001, dt)), damp = Math.pow(0.06, d);
  c.yawRad += c.yawVel * d;
  c.pitchRad = Math.max(-1.25, Math.min(1.25, c.pitchRad + c.pitchVel * d));
  c.distance = Math.max(1.55, Math.min(6.0, c.distance + c.zoomVel * d));
  c.yawVel *= damp; c.pitchVel *= damp; c.zoomVel *= damp;
  if (c.autoOrbit && !paused && Math.abs(c.yawVel) < 0.02) c.yawRad += d * 0.22;
}
export function makeProjector(yaw: number, pitch: number, dist: number, cx: number, cy2: number, sc: number, fov = 1.58): ProjBasis {
  return { cy: Math.cos(yaw), sy: Math.sin(yaw), cp: Math.cos(pitch), sp: Math.sin(pitch), dist, cx, cy2, sc, fov };
}
export function projectPoint(b: ProjBasis, x: number, y: number, z: number, out: number[]): void {
  const x1 = x * b.cy + z * b.sy, z1 = -x * b.sy + z * b.cy;
  const y2 = y * b.cp - z1 * b.sp, z2 = y * b.sp + z1 * b.cp;
  const inv = b.fov / Math.max(0.35, b.dist - z2);
  out[0] = b.cx + x1 * inv * b.sc; out[1] = b.cy2 - y2 * inv * b.sc; out[2] = z2; out[3] = inv;
}
export function mat4PerspectiveWebGpu(out: Float32Array, fovYRad: number, aspect: number, near: number, far: number): void {
  const f = 1 / Math.tan(fovYRad * 0.5), nf = 1 / (near - far);
  out.fill(0); out[0] = f / Math.max(aspect, 0.01); out[5] = f; out[10] = far * nf; out[11] = -1; out[14] = far * near * nf;
}
export function mat4LookAt(out: Float32Array, ex: number, ey: number, ez: number, tx: number, ty: number, tz: number): void {
  let zx = ex - tx, zy = ey - ty, zz = ez - tz;
  const zl = Math.hypot(zx, zy, zz) || 1; zx /= zl; zy /= zl; zz /= zl;
  let xx = zz, xz = -zx; const xl = Math.hypot(xx, xz) || 1; xx /= xl; xz /= xl;
  const yx = zy * xz, yy = zz * xx - zx * xz, yz = -zy * xx;
  out.set([xx, yx, zx, 0, 0, yy, zy, 0, xz, yz, zz, 0, -(xx * ex + xz * ez), -(yx * ex + yy * ey + yz * ez), -(zx * ex + zy * ey + zz * ez), 1]);
}
export function mat4Mul(out: Float32Array, a: Float32Array, b: Float32Array): void {
  for (let c = 0; c < 4; c += 1) {
    const o = c * 4, b0 = b[o], b1 = b[o + 1], b2 = b[o + 2], b3 = b[o + 3];
    for (let r = 0; r < 4; r += 1) out[o + r] = a[r] * b0 + a[r + 4] * b1 + a[r + 8] * b2 + a[r + 12] * b3;
  }
}
export function mat4Invert(out: Float32Array, m: Float32Array): boolean {
  const [a00, a01, a02, a03, a10, a11, a12, a13, a20, a21, a22, a23, a30, a31, a32, a33] = m;
  const b00 = a00 * a11 - a01 * a10, b01 = a00 * a12 - a02 * a10, b02 = a00 * a13 - a03 * a10;
  const b03 = a01 * a12 - a02 * a11, b04 = a01 * a13 - a03 * a11, b05 = a02 * a13 - a03 * a12;
  const b06 = a20 * a31 - a21 * a30, b07 = a20 * a32 - a22 * a30, b08 = a20 * a33 - a23 * a30;
  const b09 = a21 * a32 - a22 * a31, b10 = a21 * a33 - a23 * a31, b11 = a22 * a33 - a23 * a32;
  const det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
  if (Math.abs(det) < 1e-12) return false;
  const d = 1 / det;
  out.set([
    (a11 * b11 - a12 * b10 + a13 * b09) * d, (a02 * b10 - a01 * b11 - a03 * b09) * d, (a31 * b05 - a32 * b04 + a33 * b03) * d, (a22 * b04 - a21 * b05 - a23 * b03) * d,
    (a12 * b08 - a10 * b11 - a13 * b07) * d, (a00 * b11 - a02 * b08 + a03 * b07) * d, (a32 * b02 - a30 * b05 - a33 * b01) * d, (a20 * b05 - a22 * b02 + a23 * b01) * d,
    (a10 * b10 - a11 * b08 + a13 * b06) * d, (a01 * b08 - a00 * b10 - a03 * b06) * d, (a30 * b04 - a31 * b02 + a33 * b00) * d, (a21 * b02 - a20 * b04 - a23 * b00) * d,
    (a11 * b07 - a10 * b09 - a12 * b06) * d, (a00 * b09 - a01 * b07 + a02 * b06) * d, (a31 * b01 - a30 * b03 - a32 * b00) * d, (a20 * b03 - a21 * b01 + a22 * b00) * d,
  ]);
  return true;
}
export function decodeOctahedralLatLonDeg(packed: number): { latDeg: number; lonDeg: number } {
  const s = (u: number): number => Math.max(-1, Math.min(1, (u >= 32768 ? u - 65536 : u) / 32767));
  let px = s(packed & 0xffff), py = s((packed >>> 16) & 0xffff);
  const pz = 1 - Math.abs(px) - Math.abs(py);
  if (pz < 0) { const nx = (1 - Math.abs(py)) * (px >= 0 ? 1 : -1); py = (1 - Math.abs(px)) * (py >= 0 ? 1 : -1); px = nx; }
  const l = Math.hypot(px, py, pz) || 1;
  return { latDeg: Math.asin(Math.max(-1, Math.min(1, py / l))) * (180 / Math.PI), lonDeg: Math.atan2(px / l, pz / l) * (180 / Math.PI) };
}
