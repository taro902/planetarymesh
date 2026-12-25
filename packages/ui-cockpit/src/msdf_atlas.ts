export const MSDF_ATLAS_WIDTH = 256, MSDF_ATLAS_HEIGHT = 192, MSDF_CELL_W = 16, MSDF_CELL_H = 32, MSDF_COLS = 16, MSDF_FIRST_CHAR = 32, MSDF_CHAR_COUNT = 96, MAX_GLYPH_INSTANCES = 512;
type Seg = readonly [number, number, number, number];
const GK = "0123456789.:-+/%ABCDEFGHIJKLMNOPQRSTUVWXYZ", M = Math;
const RG = "22A2AE2E22/2CA4;44626E/3E9E;244282A42EAE;22A268AAAC8E2E;8E822AAA;A2222888AAAC8E2E;82282EAEA828;22A24E;22A2AE2E22/28A8;A82822A2AC4E;6D6E;6566/6B6C;28A8;646C/28A8;2EA2;2EA2/3344/8C9D;2E62AE/4A8A;222E/2282A588/2888AB8E/2E8E;A48242242C4E8EAC;222E/2272A5AB7E2E;A2222EAE/2888;A2222E/2888;A482222EAEA868;222E/A2AE/28A8;4282/626E/4E8E;A2AC7E3E2B;222E/A228/47AE;222EAE;2E2268A2AE;2E22AEA2;244282A4AC8E4E2C24;2E2282A58828;244282A4AC8E4E2C24/7BAE;2E2282A58828/68AE;A3824225AB8E4E2C;22A2/626E;222C4E8EACA2;226EA2;224E688EA2;22AE/A22E;2268/A2686E;22A22EAE";
let gc: Record<string, Seg[]> | null = null;
const gg = (): Record<string, Seg[]> => {
  if (gc) return gc;
  const g: Record<string, Seg[]> = {};
  RG.split(";").forEach((e, gi) => {
    const s: Seg[] = [];
    for (const c of e.split("/")) for (let i = 0; i + 3 < c.length; i += 2) s.push([parseInt(c[i], 16) * 0.5, parseInt(c[i + 1], 16) * 0.5, parseInt(c[i + 2], 16) * 0.5, parseInt(c[i + 3], 16) * 0.5]);
    g[GK[gi]] = s;
  });
  return (gc = g);
};
const ds = (px: number, py: number, x1: number, y1: number, x2: number, y2: number): number => {
  const dx = x2 - x1, dy = y2 - y1, l2 = dx * dx + dy * dy, t = l2 < 1e-6 ? 0 : M.max(0, M.min(1, ((px - x1) * dx + (py - y1) * dy) / l2));
  return M.hypot(px - x1 - t * dx, py - y1 - t * dy);
};
export function generateProceduralMsdfAtlas(): Uint8Array {
  const tx = new Uint8Array(196608), gl = gg();
  for (let i = 0; i < 96; i++) {
    const st = gl[String.fromCharCode(32 + i).toUpperCase()], ox = (i % 16) * 16, oy = (i >> 4) * 32;
    for (let py = 0; py < 32; py++) for (let px = 0; px < 16; px++) {
      let dm = 4; if (st) for (const s of st) dm = M.min(dm, ds((px / 15) * 6, (py / 31) * 8, s[0], s[1], s[2], s[3]));
      const v = M.round(M.max(0, M.min(1, 0.5 + (0.55 - dm) * 0.45)) * 255), d = ((oy + py) * 256 + ox + px) * 4;
      tx[d] = tx[d + 1] = tx[d + 2] = v; tx[d + 3] = 255;
    }
  }
  return tx;
}
export class MsdfTextBatch {
  readonly data = new Float32Array(6144); count = 0;
  reset(): void { this.count = 0; }
  pushText(t: string, x: number, y: number, w: number, h: number, r: number, g: number, b: number, a: number): void {
    for (let i = 0; i < t.length && this.count < 512; i++, x += w * 1.08) {
      const k = t.charCodeAt(i); if (k > 32 && k < 128) { const j = k - 32, c = j & 15, rw = j >> 4; this.data.set([x, y, x + w, y + h, c / 16, rw / 6, (c + 1) / 16, (rw + 1) / 6, r, g, b, a], this.count++ * 12); }
    }
  }
}
