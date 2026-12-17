export const MSDF_ATLAS_WIDTH = 256;
export const MSDF_ATLAS_HEIGHT = 192;
export const MSDF_CELL_W = 16;
export const MSDF_CELL_H = 32;
export const MSDF_COLS = 16;
export const MSDF_FIRST_CHAR = 32;
export const MSDF_CHAR_COUNT = 96;
export const MAX_GLYPH_INSTANCES = 512;

type Seg = readonly [number, number, number, number];

const GLYPH_STROKES: Record<string, ReadonlyArray<Seg>> = {
  "0": [[1, 1, 5, 1], [5, 1, 5, 7], [5, 7, 1, 7], [1, 7, 1, 1], [1, 6, 5, 2]],
  "1": [[2, 2, 3, 1], [3, 1, 3, 7], [1.5, 7, 4.5, 7]],
  "2": [[1, 2, 2, 1], [2, 1, 4, 1], [4, 1, 5, 2], [5, 2, 1, 7], [1, 7, 5, 7]],
  "3": [[1, 1, 5, 1], [5, 1, 3, 4], [3, 4, 5, 5], [5, 5, 5, 6], [5, 6, 4, 7], [4, 7, 1, 7]],
  "4": [[4, 7, 4, 1], [4, 1, 1, 5], [1, 5, 5, 5]],
  "5": [[5, 1, 1, 1], [1, 1, 1, 4], [1, 4, 4, 4], [4, 4, 5, 5], [5, 5, 5, 6], [5, 6, 4, 7], [4, 7, 1, 7]],
  "6": [[4, 1, 1, 4], [1, 4, 1, 7], [1, 7, 5, 7], [5, 7, 5, 4], [5, 4, 1, 4]],
  "7": [[1, 1, 5, 1], [5, 1, 2, 7]],
  "8": [[1, 1, 5, 1], [5, 1, 5, 7], [5, 7, 1, 7], [1, 7, 1, 1], [1, 4, 5, 4]],
  "9": [[5, 4, 1, 4], [1, 4, 1, 1], [1, 1, 5, 1], [5, 1, 5, 6], [5, 6, 2, 7]],
  ".": [[2.8, 6.6, 3.2, 7.0]],
  ":": [[2.8, 2.5, 3.2, 2.9], [2.8, 5.5, 3.2, 5.9]],
  "-": [[1, 4, 5, 4]],
  "+": [[3, 2, 3, 6], [1, 4, 5, 4]],
  "/": [[1, 7, 5, 1]],
  "%": [[1, 7, 5, 1], [1.5, 1.5, 2, 2], [4, 6, 4.5, 6.5]],
  "A": [[1, 7, 3, 1], [3, 1, 5, 7], [1.8, 5, 4.2, 5]],
  "B": [[1, 1, 1, 7], [1, 1, 4, 1], [4, 1, 5, 2.5], [5, 2.5, 4, 4], [1, 4, 4, 4], [4, 4, 5, 5.5], [5, 5.5, 4, 7], [1, 7, 4, 7]],
  "C": [[5, 2, 4, 1], [4, 1, 2, 1], [2, 1, 1, 2], [1, 2, 1, 6], [1, 6, 2, 7], [2, 7, 4, 7], [4, 7, 5, 6]],
  "D": [[1, 1, 1, 7], [1, 1, 3.5, 1], [3.5, 1, 5, 2.5], [5, 2.5, 5, 5.5], [5, 5.5, 3.5, 7], [3.5, 7, 1, 7]],
  "E": [[5, 1, 1, 1], [1, 1, 1, 7], [1, 7, 5, 7], [1, 4, 4, 4]],
  "F": [[5, 1, 1, 1], [1, 1, 1, 7], [1, 4, 4, 4]],
  "G": [[5, 2, 4, 1], [4, 1, 1, 1], [1, 1, 1, 7], [1, 7, 5, 7], [5, 7, 5, 4], [5, 4, 3, 4]],
  "H": [[1, 1, 1, 7], [5, 1, 5, 7], [1, 4, 5, 4]],
  "I": [[2, 1, 4, 1], [3, 1, 3, 7], [2, 7, 4, 7]],
  "J": [[5, 1, 5, 6], [5, 6, 3.5, 7], [3.5, 7, 1.5, 7], [1.5, 7, 1, 5.5]],
  "K": [[1, 1, 1, 7], [5, 1, 1, 4], [2, 3.3, 5, 7]],
  "L": [[1, 1, 1, 7], [1, 7, 5, 7]],
  "M": [[1, 7, 1, 1], [1, 1, 3, 4], [3, 4, 5, 1], [5, 1, 5, 7]],
  "N": [[1, 7, 1, 1], [1, 1, 5, 7], [5, 7, 5, 1]],
  "O": [[1, 2, 2, 1], [2, 1, 4, 1], [4, 1, 5, 2], [5, 2, 5, 6], [5, 6, 4, 7], [4, 7, 2, 7], [2, 7, 1, 6], [1, 6, 1, 2]],
  "P": [[1, 7, 1, 1], [1, 1, 4, 1], [4, 1, 5, 2.5], [5, 2.5, 4, 4], [4, 4, 1, 4]],
  "Q": [[1, 2, 2, 1], [2, 1, 4, 1], [4, 1, 5, 2], [5, 2, 5, 6], [5, 6, 4, 7], [4, 7, 2, 7], [2, 7, 1, 6], [1, 6, 1, 2], [3.5, 5.5, 5.2, 7.2]],
  "R": [[1, 7, 1, 1], [1, 1, 4, 1], [4, 1, 5, 2.5], [5, 2.5, 4, 4], [4, 4, 1, 4], [3, 4, 5, 7]],
  "S": [[5, 1.5, 4, 1], [4, 1, 2, 1], [2, 1, 1, 2.5], [1, 2.5, 5, 5.5], [5, 5.5, 4, 7], [4, 7, 2, 7], [2, 7, 1, 6]],
  "T": [[1, 1, 5, 1], [3, 1, 3, 7]],
  "U": [[1, 1, 1, 6], [1, 6, 2, 7], [2, 7, 4, 7], [4, 7, 5, 6], [5, 6, 5, 1]],
  "V": [[1, 1, 3, 7], [3, 7, 5, 1]],
  "W": [[1, 1, 1.8, 7], [1.8, 7, 3, 4], [3, 4, 4.2, 7], [4.2, 7, 5, 1]],
  "X": [[1, 1, 5, 7], [5, 1, 1, 7]],
  "Y": [[1, 1, 3, 4], [5, 1, 3, 4], [3, 4, 3, 7]],
  "Z": [[1, 1, 5, 1], [5, 1, 1, 7], [1, 7, 5, 7]],
};

function distPointToSeg(px: number, py: number, x1: number, y1: number, x2: number, y2: number): number {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const l2 = dx * dx + dy * dy;
  if (l2 < 1e-6) {
    return Math.hypot(px - x1, py - y1);
  }
  const t = Math.max(0, Math.min(1, ((px - x1) * dx + (py - y1) * dy) / l2));
  return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy));
}

export function generateProceduralMsdfAtlas(): Uint8Array {
  const tex = new Uint8Array(MSDF_ATLAS_WIDTH * MSDF_ATLAS_HEIGHT * 4);
  for (let idx = 0; idx < MSDF_CHAR_COUNT; idx += 1) {
    const ch = String.fromCharCode(MSDF_FIRST_CHAR + idx).toUpperCase();
    const strokes = GLYPH_STROKES[ch];
    const col = idx % MSDF_COLS;
    const row = Math.floor(idx / MSDF_COLS);
    const ox = col * MSDF_CELL_W;
    const oy = row * MSDF_CELL_H;

    for (let py = 0; py < MSDF_CELL_H; py += 1) {
      const gy = (py / (MSDF_CELL_H - 1)) * 8.0;
      for (let px = 0; px < MSDF_CELL_W; px += 1) {
        const gx = (px / (MSDF_CELL_W - 1)) * 6.0;
        let dMin = 4.0;
        if (strokes !== undefined) {
          for (let s = 0; s < strokes.length; s += 1) {
            const seg = strokes[s];
            const d = distPointToSeg(gx, gy, seg[0], seg[1], seg[2], seg[3]);
            if (d < dMin) {
              dMin = d;
            }
          }
        }
        const sd = 0.55 - dMin;
        const norm = Math.max(0, Math.min(1, 0.5 + sd * 0.45));
        const v = Math.round(norm * 255);
        const dst = ((oy + py) * MSDF_ATLAS_WIDTH + (ox + px)) * 4;
        tex[dst] = v;
        tex[dst + 1] = v;
        tex[dst + 2] = v;
        tex[dst + 3] = 255;
      }
    }
  }
  return tex;
}

export class MsdfTextBatch {
  readonly data = new Float32Array(MAX_GLYPH_INSTANCES * 12);
  count = 0;

  reset(): void {
    this.count = 0;
  }

  pushText(
    text: string,
    xNdc: number,
    yNdc: number,
    charW: number,
    charH: number,
    r: number,
    g: number,
    b: number,
    a: number,
  ): void {
    let cx = xNdc;
    for (let i = 0; i < text.length; i += 1) {
      if (this.count >= MAX_GLYPH_INSTANCES) {
        return;
      }
      const code = text.charCodeAt(i);
      if (code > 32 && code < 128) {
        const idx = code - MSDF_FIRST_CHAR;
        const col = idx % MSDF_COLS;
        const row = Math.floor(idx / MSDF_COLS);
        const u0 = (col * MSDF_CELL_W) / MSDF_ATLAS_WIDTH;
        const v0 = (row * MSDF_CELL_H) / MSDF_ATLAS_HEIGHT;
        const u1 = ((col + 1) * MSDF_CELL_W) / MSDF_ATLAS_WIDTH;
        const v1 = ((row + 1) * MSDF_CELL_H) / MSDF_ATLAS_HEIGHT;
        const off = this.count * 12;
        this.data[off] = cx;
        this.data[off + 1] = yNdc;
        this.data[off + 2] = cx + charW;
        this.data[off + 3] = yNdc + charH;
        this.data[off + 4] = u0;
        this.data[off + 5] = v0;
        this.data[off + 6] = u1;
        this.data[off + 7] = v1;
        this.data[off + 8] = r;
        this.data[off + 9] = g;
        this.data[off + 10] = b;
        this.data[off + 11] = a;
        this.count += 1;
      }
      cx += charW * 1.08;
    }
  }
}
