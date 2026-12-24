export const MSDF_ATLAS_WIDTH = 256;
export const MSDF_ATLAS_HEIGHT = 192;
export const MSDF_CELL_W = 16;
export const MSDF_CELL_H = 32;
export const MSDF_COLS = 16;
export const MSDF_FIRST_CHAR = 32;
export const MSDF_CHAR_COUNT = 96;
export const MAX_GLYPH_INSTANCES = 512;

type Seg = readonly [number, number, number, number];

const GK = "0123456789.:-+/%ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const RAW_GLYPHS = "22A2AE2E22/2CA4;44626E/3E9E;244282A42EAE;22A268AAAC8E2E;8E822AAA;A2222888AAAC8E2E;82282EAEA828;22A24E;22A2AE2E22/28A8;A82822A2AC4E;6D6E;6566/6B6C;28A8;646C/28A8;2EA2;2EA2/3344/8C9D;2E62AE/4A8A;222E/2282A588/2888AB8E/2E8E;A48242242C4E8EAC;222E/2272A5AB7E2E;A2222EAE/2888;A2222E/2888;A482222EAEA868;222E/A2AE/28A8;4282/626E/4E8E;A2AC7E3E2B;222E/A228/47AE;222EAE;2E2268A2AE;2E22AEA2;244282A4AC8E4E2C24;2E2282A58828;244282A4AC8E4E2C24/7BAE;2E2282A58828/68AE;A3824225AB8E4E2C;22A2/626E;222C4E8EACA2;226EA2;224E688EA2;22AE/A22E;2268/A2686E;22A22EAE";
let glyphCache: Record<string, Seg[]> | null = null;

function getGlyphs(): Record<string, Seg[]> {
  if (glyphCache) return glyphCache;
  const g: Record<string, Seg[]> = {};
  RAW_GLYPHS.split(";").forEach((ent, gi) => {
    const segs: Seg[] = [];
    for (const ch of ent.split("/")) {
      const h = (k: number): number => parseInt(ch[k], 16) * 0.5;
      for (let i = 0; i + 3 < ch.length; i += 2) segs.push([h(i), h(i + 1), h(i + 2), h(i + 3)]);
    }
    g[GK[gi]] = segs;
  });
  return (glyphCache = g);
}

function distSeg(px: number, py: number, x1: number, y1: number, x2: number, y2: number): number {
  const dx = x2 - x1, dy = y2 - y1, l2 = dx * dx + dy * dy;
  const t = l2 < 1e-6 ? 0 : Math.max(0, Math.min(1, ((px - x1) * dx + (py - y1) * dy) / l2));
  return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy));
}

export function generateProceduralMsdfAtlas(): Uint8Array {
  const tex = new Uint8Array(MSDF_ATLAS_WIDTH * MSDF_ATLAS_HEIGHT * 4), gl = getGlyphs();
  for (let idx = 0; idx < MSDF_CHAR_COUNT; idx += 1) {
    const st = gl[String.fromCharCode(MSDF_FIRST_CHAR + idx).toUpperCase()];
    const ox = (idx % MSDF_COLS) * MSDF_CELL_W, oy = Math.floor(idx / MSDF_COLS) * MSDF_CELL_H;
    for (let py = 0; py < MSDF_CELL_H; py += 1) {
      const gy = (py / (MSDF_CELL_H - 1)) * 8.0;
      for (let px = 0; px < MSDF_CELL_W; px += 1) {
        const gx = (px / (MSDF_CELL_W - 1)) * 6.0;
        let dm = 4.0;
        if (st) for (const s of st) dm = Math.min(dm, distSeg(gx, gy, s[0], s[1], s[2], s[3]));
        const v = Math.round(Math.max(0, Math.min(1, 0.5 + (0.55 - dm) * 0.45)) * 255);
        const d = ((oy + py) * MSDF_ATLAS_WIDTH + ox + px) * 4;
        tex[d] = tex[d + 1] = tex[d + 2] = v; tex[d + 3] = 255;
      }
    }
  }
  return tex;
}

export class MsdfTextBatch {
  readonly data = new Float32Array(MAX_GLYPH_INSTANCES * 12);
  count = 0;
  reset(): void { this.count = 0; }
  pushText(text: string, xNdc: number, yNdc: number, charW: number, charH: number, r: number, g: number, b: number, a: number): void {
    let cx = xNdc;
    for (let i = 0; i < text.length && this.count < MAX_GLYPH_INSTANCES; i += 1) {
      const code = text.charCodeAt(i);
      if (code > 32 && code < 128) {
        const idx = code - MSDF_FIRST_CHAR, col = idx % MSDF_COLS, row = Math.floor(idx / MSDF_COLS);
        this.data.set([cx, yNdc, cx + charW, yNdc + charH, (col * MSDF_CELL_W) / MSDF_ATLAS_WIDTH, (row * MSDF_CELL_H) / MSDF_ATLAS_HEIGHT, ((col + 1) * MSDF_CELL_W) / MSDF_ATLAS_WIDTH, ((row + 1) * MSDF_CELL_H) / MSDF_ATLAS_HEIGHT, r, g, b, a], this.count * 12);
        this.count += 1;
      }
      cx += charW * 1.08;
    }
  }
}
