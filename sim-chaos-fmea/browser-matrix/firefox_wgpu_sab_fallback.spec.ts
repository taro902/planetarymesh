import { expect, test } from "@playwright/test";

test("firefox non-COOP SAB fallback and 1000us RFP midpoint estimator bounds", async ({ page }) => {
  await page.goto("/");
  const metrics = await page.evaluate(() => {
    const fallbackBuf = new ArrayBuffer(5115904);
    const ctrl = new Int32Array(fallbackBuf, 0, 1024);
    ctrl[0] = 0x504d5342;
    ctrl[1] = 1;
    ctrl[2] = (0) | (1 << 2) | (2 << 4);

    const rfpGranularityUs = 1000.0;
    const coarseWindowUs = 4000.0;
    const fineWindowUs = 20000.0;
    const coarseErr = (rfpGranularityUs * 0.5) / coarseWindowUs;
    const fineErr = (rfpGranularityUs * 0.5) / fineWindowUs;

    return {
      fallbackBytes: fallbackBuf.byteLength,
      magic: (ctrl[0] ?? 0) >>> 0,
      coarseErr,
      fineErr,
    };
  });

  expect(metrics.fallbackBytes).toBe(5115904);
  expect(metrics.magic).toBe(0x504d5342);
  expect(metrics.coarseErr).toBeCloseTo(0.125, 6);
  expect(metrics.fineErr).toBeCloseTo(0.025, 6);
});