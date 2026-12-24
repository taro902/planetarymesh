import type { TelemetryFrame } from "./sab_cl0_cl12_reader.js";

export const MAX_OVERLAY_PRIMITIVES = 192;

export class OverlayBatchBuilder {
  readonly data = new Float32Array(MAX_OVERLAY_PRIMITIVES * 16);
  count = 0;
  reset(): void { this.count = 0; }

  private push(x0: number, y0: number, x1: number, y1: number, fr: number, fg: number, fb: number, fa: number, fillRatio: number, barKind: number, borderPx = 1, capY = 1, ba = 1): void {
    if (this.count >= MAX_OVERLAY_PRIMITIVES) return;
    this.data.set([x0, y0, x1, y1, fr, fg, fb, fa, 0.121569, 0.152941, 0.2, ba, fillRatio, barKind, borderPx, capY], this.count * 16);
    this.count += 1;
  }

  private box(x0: number, y0: number, x1: number, y1: number, fa = 0.92): void {
    this.push(x0, y0, x1, y1, 0.0627, 0.0784, 0.102, fa, 1, 0);
  }

  buildForLens(lensId: number, frame: TelemetryFrame): void {
    this.reset();
    if (lensId === 1) {
      this.box(-0.96, 0.72, -0.34, 0.94);
      for (let i = 0; i < 8; i += 1) {
        const x0 = -0.94 + i * 0.072, eq = frame.dagEquivocationsSlashed > 0 && i === 7;
        this.push(x0, 0.74, x0 + 0.058, 0.91, eq ? 0.8353 : 0, eq ? 0.3686 : 0.4471, eq ? 0 : 0.698, 0.92, Math.max(0.15, ((frame.dagCommittedWave + i * 3) % 10) / 10), 1, 1, 0.67);
      }
      return;
    }
    if (lensId === 2) {
      this.box(-0.96, 0.68, 0.24, 0.94);
      const bw = 1.16 / 64, mc = Math.max(2, frame.moeMaxExpertLoad);
      for (let e = 0; e < 64; e += 1) {
        const x0 = -0.94 + e * bw;
        this.push(x0, 0.7, x0 + bw * 0.78, 0.91, 0.3373, 0.7059, 0.9137, 0.95, Math.max(0.08, Math.min(1, ((e * 17 + frame.moeBatchesRouted) % (mc + 1)) / mc)), 1, 0.5, 0.95, 0.4);
      }
      return;
    }
    if (lensId === 3) {
      this.box(-0.96, 0.74, -0.32, 0.94);
      this.push(-0.94, 0.85, -0.34, 0.91, 0.8, 0.4745, 0.6549, 0.95, Math.min(1, (frame.ivcLastProofBytes || 25624) / 32768), 2);
      const ok = frame.mpcMacForgeries === 0;
      this.push(-0.94, 0.76, -0.34, 0.82, ok ? 0 : 0.8353, ok ? 0.6196 : 0.3686, ok ? 0.451 : 0, 0.95, ok ? 1 : 0.25, 2);
      return;
    }
    if (lensId === 4) {
      this.box(-0.96, 0.66, -0.26, 0.94);
      const cw = 0.66 / 14, ch = 0.22 / 5;
      for (let p = 0; p < 70; p += 1) {
        const x0 = -0.94 + (p % 14) * cw, y0 = 0.7 + Math.floor(p / 14) * ch, c = ((p * 7 + frame.postPassed) % 16) === 0;
        this.push(x0, y0, x0 + cw * 0.82, y0 + ch * 0.78, c ? 0.3373 : 0, c ? 0.7059 : 0.6196, c ? 0.9137 : 0.451, 0.92, 1, 0, 0.5, 1, 0.6);
      }
      this.push(-0.94, 0.67, -0.28, 0.695, 0.902, 0.6235, 0, 0.95, Math.min(1, frame.rematSlabsUsed / 64), 2);
      return;
    }
    this.box(-0.96, 0.82, -0.42, 0.94, 0.9);
    this.push(-0.94, 0.84, -0.44, 0.92, 0, 0.6196, 0.451, 0.92, Math.max(0.05, Math.min(1, Math.max(0, frame.indirectTail - frame.indirectHead) / 256)), 2);
  }
}
