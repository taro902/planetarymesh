import type { TelemetryFrame } from "./sab_cl0_cl12_reader.js";
export const MAX_OVERLAY_PRIMITIVES = 192;
const M = Math;
export class OverlayBatchBuilder {
  readonly data = new Float32Array(3072); count = 0;
  reset(): void { this.count = 0; }
  private p(x0: number, y0: number, x1: number, y1: number, r: number, g: number, b: number, a: number, f: number, k: number, bp = 1, cy = 1, ba = 1): void {
    if (this.count < 192) this.data.set([x0, y0, x1, y1, r, g, b, a, 0.121569, 0.152941, 0.2, ba, Number.isFinite(f) ? f : 0, k, bp, cy], this.count++ * 16);
  }
  private bx(x0: number, y0: number, x1: number, y1: number, a = 0.92): void { this.p(x0, y0, x1, y1, 0.0627, 0.0784, 0.102, a, 1, 0); }
  buildForLens(id: number, f: TelemetryFrame): void {
    this.reset();
    if (id === 1) {
      this.bx(-0.96, 0.72, -0.34, 0.94);
      for (let i = 0, x = -0.94; i < 8; i++, x += 0.072) { const eq = f.dagEquivocationsSlashed > 0 && i === 7; this.p(x, 0.74, x + 0.058, 0.91, eq ? 0.8353 : 0, eq ? 0.3686 : 0.4471, eq ? 0 : 0.698, 0.92, M.max(0.15, ((f.dagCommittedWave + i * 3) % 10) / 10), 1, 1, 0.67); }
    } else if (id === 2) {
      this.bx(-0.96, 0.68, 0.24, 0.94);
      for (let e = 0, bw = 1.16 / 64, mc = M.max(2, Number.isFinite(f.moeMaxExpertLoad) ? f.moeMaxExpertLoad : 2); e < 64; e++) { const x = -0.94 + e * bw; this.p(x, 0.7, x + bw * 0.78, 0.91, 0.3373, 0.7059, 0.9137, 0.95, M.max(0.08, M.min(1, ((e * 17 + f.moeBatchesRouted) % (mc + 1)) / mc)), 1, 0.5, 0.95, 0.4); }
    } else if (id === 3) {
      const ok = !f.mpcMacForgeries; this.bx(-0.96, 0.74, -0.32, 0.94);
      this.p(-0.94, 0.85, -0.34, 0.91, 0.8, 0.4745, 0.6549, 0.95, M.min(1, (f.ivcLastProofBytes || 25624) / 32768), 2);
      this.p(-0.94, 0.76, -0.34, 0.82, ok ? 0 : 0.8353, ok ? 0.6196 : 0.3686, ok ? 0.451 : 0, 0.95, ok ? 1 : 0.25, 2);
    } else if (id === 4) {
      this.bx(-0.96, 0.66, -0.26, 0.94);
      for (let p = 0, cw = 0.66 / 14, ch = 0.22 / 5; p < 70; p++) { const x = -0.94 + (p % 14) * cw, y = 0.7 + ((p / 14) | 0) * ch, c = !((p * 7 + f.postPassed) % 16); this.p(x, y, x + cw * 0.82, y + ch * 0.78, c ? 0.3373 : 0, c ? 0.7059 : 0.6196, c ? 0.9137 : 0.451, 0.92, 1, 0, 0.5, 1, 0.6); }
      this.p(-0.94, 0.67, -0.28, 0.695, 0.902, 0.6235, 0, 0.95, M.min(1, f.rematSlabsUsed / 64), 2);
    } else { this.bx(-0.96, 0.82, -0.42, 0.94, 0.9); this.p(-0.94, 0.84, -0.44, 0.92, 0, 0.6196, 0.451, 0.92, M.max(0.05, M.min(1, M.max(0, f.indirectTail - f.indirectHead) / 256)), 2); }
  }
}
