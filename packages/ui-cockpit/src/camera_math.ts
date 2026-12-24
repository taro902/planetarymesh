export interface OrbitCameraState {
  yawRad: number;
  pitchRad: number;
  distance: number;
  projBlend: number;
  targetProjBlend: number;
  yawVel: number;
  pitchVel: number;
  zoomVel: number;
  autoOrbit: boolean;
  fov: number;
}

export interface ProjBasis {
  cy: number;
  sy: number;
  cp: number;
  sp: number;
  dist: number;
  cx: number;
  cy2: number;
  sc: number;
  fov: number;
}

export function createDefaultCamera(): OrbitCameraState {
  return {
    yawRad: 0.45,
    pitchRad: 0.34,
    distance: 3.1,
    projBlend: 0,
    targetProjBlend: 0,
    yawVel: 0,
    pitchVel: 0,
    zoomVel: 0,
    autoOrbit: true,
    fov: 1.55,
  };
}

export function resetCamera(c: OrbitCameraState): void {
  const o = c.autoOrbit;
  Object.assign(c, createDefaultCamera(), { autoOrbit: o });
}

export function stepCameraInertia(
  c: OrbitCameraState,
  dt: number,
  drag: boolean,
  paused: boolean,
): void {
  const d = Math.min(0.05, Math.max(0.001, dt));
  const damp = Math.pow(0.06, d);
  if (!drag) {
    c.yawRad += c.yawVel * d;
    c.pitchRad = Math.max(-1.25, Math.min(1.25, c.pitchRad + c.pitchVel * d));
    c.distance = Math.max(1.75, Math.min(6.0, c.distance + c.zoomVel * d));
    c.yawVel *= damp;
    c.pitchVel *= damp;
    c.zoomVel *= damp;
    if (c.autoOrbit && !paused && Math.abs(c.yawVel) < 0.02) {
      c.yawRad += d * 0.22;
    }
  }
}

export function makeProjector(
  yaw: number,
  pitch: number,
  dist: number,
  cx: number,
  cy2: number,
  sc: number,
  fov = 1.55,
): ProjBasis {
  return {
    cy: Math.cos(yaw),
    sy: Math.sin(yaw),
    cp: Math.cos(pitch),
    sp: Math.sin(pitch),
    dist,
    cx,
    cy2,
    sc,
    fov,
  };
}

export function projectPoint(
  b: ProjBasis,
  x: number,
  y: number,
  z: number,
  out: number[],
): void {
  const x1 = x * b.cy + z * b.sy;
  const z1 = -x * b.sy + z * b.cy;
  const y2 = y * b.cp - z1 * b.sp;
  const z2 = y * b.sp + z1 * b.cp;
  const denom = Math.max(0.35, b.dist - z2);
  const inv = b.fov / denom;
  out[0] = b.cx + x1 * inv * b.sc;
  out[1] = b.cy2 - y2 * inv * b.sc;
  out[2] = z2;
  out[3] = inv;
}

export function mat4PerspectiveWebGpu(
  out: Float32Array,
  fovYRad: number,
  aspect: number,
  near: number,
  far: number,
): void {
  const f = 1.0 / Math.tan(fovYRad * 0.5);
  const nf = 1.0 / (near - far);
  out.fill(0);
  out[0] = f / Math.max(aspect, 0.01);
  out[5] = f;
  out[10] = far * nf;
  out[11] = -1.0;
  out[14] = far * near * nf;
}

export function mat4LookAt(
  out: Float32Array,
  ex: number,
  ey: number,
  ez: number,
  tx: number,
  ty: number,
  tz: number,
): void {
  let zx = ex - tx;
  let zy = ey - ty;
  let zz = ez - tz;
  const zl = Math.hypot(zx, zy, zz) || 1.0;
  zx /= zl;
  zy /= zl;
  zz /= zl;

  let xx = zz;
  let xy = 0.0;
  let xz = -zx;
  const xl = Math.hypot(xx, xy, xz) || 1.0;
  xx /= xl;
  xy /= xl;
  xz /= xl;

  const yx = zy * xz - zz * xy;
  const yy = zz * xx - zx * xz;
  const yz = zx * xy - zy * xx;

  out[0] = xx;
  out[1] = yx;
  out[2] = zx;
  out[3] = 0;
  out[4] = xy;
  out[5] = yy;
  out[6] = zy;
  out[7] = 0;
  out[8] = xz;
  out[9] = yz;
  out[10] = zz;
  out[11] = 0;
  out[12] = -(xx * ex + xy * ey + xz * ez);
  out[13] = -(yx * ex + yy * ey + yz * ez);
  out[14] = -(zx * ex + zy * ey + zz * ez);
  out[15] = 1;
}

export function mat4Mul(out: Float32Array, a: Float32Array, b: Float32Array): void {
  for (let col = 0; col < 4; col += 1) {
    const c4 = col * 4;
    const b0 = b[c4];
    const b1 = b[c4 + 1];
    const b2 = b[c4 + 2];
    const b3 = b[c4 + 3];
    out[c4] = a[0] * b0 + a[4] * b1 + a[8] * b2 + a[12] * b3;
    out[c4 + 1] = a[1] * b0 + a[5] * b1 + a[9] * b2 + a[13] * b3;
    out[c4 + 2] = a[2] * b0 + a[6] * b1 + a[10] * b2 + a[14] * b3;
    out[c4 + 3] = a[3] * b0 + a[7] * b1 + a[11] * b2 + a[15] * b3;
  }
}

export function mat4Invert(out: Float32Array, m: Float32Array): boolean {
  const a00 = m[0];
  const a01 = m[1];
  const a02 = m[2];
  const a03 = m[3];
  const a10 = m[4];
  const a11 = m[5];
  const a12 = m[6];
  const a13 = m[7];
  const a20 = m[8];
  const a21 = m[9];
  const a22 = m[10];
  const a23 = m[11];
  const a30 = m[12];
  const a31 = m[13];
  const a32 = m[14];
  const a33 = m[15];

  const b00 = a00 * a11 - a01 * a10;
  const b01 = a00 * a12 - a02 * a10;
  const b02 = a00 * a13 - a03 * a10;
  const b03 = a01 * a12 - a02 * a11;
  const b04 = a01 * a13 - a03 * a11;
  const b05 = a02 * a13 - a03 * a12;
  const b06 = a20 * a31 - a21 * a30;
  const b07 = a20 * a32 - a22 * a30;
  const b08 = a20 * a33 - a23 * a30;
  const b09 = a21 * a32 - a22 * a31;
  const b10 = a21 * a33 - a23 * a31;
  const b11 = a22 * a33 - a23 * a32;

  const det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
  if (Math.abs(det) < 1e-12) {
    return false;
  }
  const invDet = 1.0 / det;
  out[0] = (a11 * b11 - a12 * b10 + a13 * b09) * invDet;
  out[1] = (a02 * b10 - a01 * b11 - a03 * b09) * invDet;
  out[2] = (a31 * b05 - a32 * b04 + a33 * b03) * invDet;
  out[3] = (a22 * b04 - a21 * b05 - a23 * b03) * invDet;
  out[4] = (a12 * b08 - a10 * b11 - a13 * b07) * invDet;
  out[5] = (a00 * b11 - a02 * b08 + a03 * b07) * invDet;
  out[6] = (a32 * b02 - a30 * b05 - a33 * b01) * invDet;
  out[7] = (a20 * b05 - a22 * b02 + a23 * b01) * invDet;
  out[8] = (a10 * b10 - a11 * b08 + a13 * b06) * invDet;
  out[9] = (a01 * b08 - a00 * b10 - a03 * b06) * invDet;
  out[10] = (a30 * b04 - a31 * b02 + a33 * b00) * invDet;
  out[11] = (a21 * b02 - a20 * b04 - a23 * b00) * invDet;
  out[12] = (a11 * b07 - a10 * b09 - a12 * b06) * invDet;
  out[13] = (a00 * b09 - a01 * b07 + a02 * b06) * invDet;
  out[14] = (a31 * b01 - a30 * b03 - a32 * b00) * invDet;
  out[15] = (a20 * b03 - a21 * b01 + a22 * b00) * invDet;
  return true;
}

export function decodeOctahedralLatLonDeg(packed: number): { latDeg: number; lonDeg: number } {
  const loU = packed & 0xffff;
  const hiU = (packed >>> 16) & 0xffff;
  let px = (loU >= 32768 ? loU - 65536 : loU) / 32767.0;
  let py = (hiU >= 32768 ? hiU - 65536 : hiU) / 32767.0;
  px = Math.max(-1, Math.min(1, px));
  py = Math.max(-1, Math.min(1, py));
  const pz = 1.0 - Math.abs(px) - Math.abs(py);
  if (pz < 0) {
    const sx = px >= 0 ? 1 : -1;
    const sy = py >= 0 ? 1 : -1;
    const nx = (1.0 - Math.abs(py)) * sx;
    const ny = (1.0 - Math.abs(px)) * sy;
    px = nx;
    py = ny;
  }
  const len = Math.hypot(px, py, pz) || 1.0;
  const latDeg = Math.asin(Math.max(-1, Math.min(1, py / len))) * (180 / Math.PI);
  const lonDeg = Math.atan2(px / len, pz / len) * (180 / Math.PI);
  return { latDeg, lonDeg };
}
