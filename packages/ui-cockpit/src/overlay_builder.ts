import type { TelemetryFrame } from "./sab_cl0_cl12_reader.js";

export const MAX_OVERLAY_PRIMITIVES = 192;

export class OverlayBatchBuilder {
  readonly data = new Float32Array(MAX_OVERLAY_PRIMITIVES * 16);
  count = 0;

  reset(): void {
    this.count = 0;
  }

  private push(
    x0: number,
    y0: number,
    x1: number,
    y1: number,
    fr: number,
    fg: number,
    fb: number,
    fa: number,
    br: number,
    bg: number,
    bb: number,
    ba: number,
    fillRatio: number,
    barKind: number,
    borderPx: number,
    capLineY: number,
  ): void {
    if (this.count >= MAX_OVERLAY_PRIMITIVES) {
      return;
    }
    const o = this.count * 16;
    this.data[o] = x0;
    this.data[o + 1] = y0;
    this.data[o + 2] = x1;
    this.data[o + 3] = y1;
    this.data[o + 4] = fr;
    this.data[o + 5] = fg;
    this.data[o + 6] = fb;
    this.data[o + 7] = fa;
    this.data[o + 8] = br;
    this.data[o + 9] = bg;
    this.data[o + 10] = bb;
    this.data[o + 11] = ba;
    this.data[o + 12] = fillRatio;
    this.data[o + 13] = barKind;
    this.data[o + 14] = borderPx;
    this.data[o + 15] = capLineY;
    this.count += 1;
  }

  buildForLens(lensId: number, frame: TelemetryFrame): void {
    this.reset();
    const bR = 0.121569;
    const bG = 0.152941;
    const bB = 0.2;

    if (lensId === 1) {
      this.push(-0.96, 0.72, -0.34, 0.94, 0.0627, 0.0784, 0.102, 0.92, bR, bG, bB, 1.0, 1.0, 0, 1, 1);
      for (let i = 0; i < 8; i += 1) {
        const x0 = -0.94 + i * 0.072;
        const fill = ((frame.dagCommittedWave + i * 3) % 10) / 10.0;
        const eqFault = frame.dagEquivocationsSlashed > 0 && i === 7;
        this.push(
          x0,
          0.74,
          x0 + 0.058,
          0.91,
          eqFault ? 0.8353 : 0.0,
          eqFault ? 0.3686 : 0.4471,
          eqFault ? 0.0 : 0.698,
          0.92,
          bR,
          bG,
          bB,
          1.0,
          Math.max(0.15, fill),
          1,
          1,
          0.67,
        );
      }
      return;
    }

    if (lensId === 2) {
      this.push(-0.96, 0.68, 0.24, 0.94, 0.0627, 0.0784, 0.102, 0.92, bR, bG, bB, 1.0, 1.0, 0, 1, 1);
      const barW = 1.16 / 64;
      const maxCap = Math.max(2, frame.moeMaxExpertLoad);
      for (let e = 0; e < 64; e += 1) {
        const x0 = -0.94 + e * barW;
        const ratio = Math.min(1.0, ((e * 17 + frame.moeBatchesRouted) % (maxCap + 1)) / maxCap);
        this.push(
          x0,
          0.7,
          x0 + barW * 0.78,
          0.91,
          0.3373,
          0.7059,
          0.9137,
          0.95,
          bR,
          bG,
          bB,
          0.4,
          Math.max(0.08, ratio),
          1,
          0.5,
          0.95,
        );
      }
      return;
    }

    if (lensId === 3) {
      this.push(-0.96, 0.74, -0.32, 0.94, 0.0627, 0.0784, 0.102, 0.92, bR, bG, bB, 1.0, 1.0, 0, 1, 1);
      const proofFill = Math.min(1.0, (frame.ivcLastProofBytes || 25_624) / 32_768);
      this.push(-0.94, 0.85, -0.34, 0.91, 0.8, 0.4745, 0.6549, 0.95, bR, bG, bB, 1.0, proofFill, 2, 1, 1);
      const macOk = frame.mpcMacForgeries === 0 ? 1.0 : 0.25;
      this.push(
        -0.94,
        0.76,
        -0.34,
        0.82,
        frame.mpcMacForgeries === 0 ? 0.0 : 0.8353,
        frame.mpcMacForgeries === 0 ? 0.6196 : 0.3686,
        frame.mpcMacForgeries === 0 ? 0.451 : 0.0,
        0.95,
        bR,
        bG,
        bB,
        1.0,
        macOk,
        2,
        1,
        1,
      );
      return;
    }

    if (lensId === 4) {
      this.push(-0.96, 0.66, -0.26, 0.94, 0.0627, 0.0784, 0.102, 0.92, bR, bG, bB, 1.0, 1.0, 0, 1, 1);
      const cellW = 0.66 / 14;
      const cellH = 0.22 / 5;
      for (let p = 0; p < 70; p += 1) {
        const col = p % 14;
        const row = Math.floor(p / 14);
        const x0 = -0.94 + col * cellW;
        const y0 = 0.7 + row * cellH;
        const challenged = ((p * 7 + frame.postPassed) % 16) === 0;
        this.push(
          x0,
          y0,
          x0 + cellW * 0.82,
          y0 + cellH * 0.78,
          challenged ? 0.3373 : 0.0,
          challenged ? 0.7059 : 0.6196,
          challenged ? 0.9137 : 0.451,
          0.92,
          bR,
          bG,
          bB,
          0.6,
          1.0,
          0,
          0.5,
          1.0,
        );
      }
      const fragRatio = Math.min(1.0, frame.rematSlabsUsed / 64);
      this.push(-0.94, 0.67, -0.28, 0.695, 0.902, 0.6235, 0.0, 0.95, bR, bG, bB, 1.0, fragRatio, 2, 1, 1);
      return;
    }

    this.push(-0.96, 0.82, -0.42, 0.94, 0.0627, 0.0784, 0.102, 0.9, bR, bG, bB, 1.0, 1.0, 0, 1, 1);
    const pendingWg = Math.max(0, frame.indirectTail - frame.indirectHead);
    const qFill = Math.min(1.0, pendingWg / 256);
    this.push(-0.94, 0.84, -0.44, 0.92, 0.0, 0.6196, 0.451, 0.92, bR, bG, bB, 1.0, Math.max(0.05, qFill), 2, 1, 1);
  }
}
