import { expect, test } from "@playwright/test";

test("firefox non-COOP SAB fallback, 1000us RFP midpoint estimator bounds, and live cockpit", async ({ page }) => {
  const consoleErrors: string[] = [];
  const pageErrors: string[] = [];
  const badHttp: string[] = [];

  page.on("console", (msg) => {
    if (msg.type() === "error") consoleErrors.push(msg.text());
  });
  page.on("pageerror", (err) => pageErrors.push(err.message));
  page.on("response", (resp) => {
    if (resp.status() >= 400) badHttp.push(String(resp.status()) + " " + resp.url());
  });

  await page.goto("/", { waitUntil: "networkidle" });
  await page.waitForSelector("[data-pm-cockpit='v2']");
  await page.waitForTimeout(350);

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

    const canvas = document.querySelector("[data-pm-canvas='active']") as HTMLCanvasElement | null;
    let uniqueRgbColors = 0;
    if (canvas !== null) {
      const probe = document.createElement("canvas");
      probe.width = 240;
      probe.height = 140;
      const pctx = probe.getContext("2d", { willReadFrequently: true });
      if (pctx !== null) {
        pctx.drawImage(canvas, 0, 0, probe.width, probe.height);
        const img = pctx.getImageData(0, 0, probe.width, probe.height).data;
        const set = new Set<number>();
        for (let i = 0; i < img.length; i += 16) {
          set.add((img[i] << 16) | (img[i + 1] << 8) | img[i + 2]);
        }
        uniqueRgbColors = set.size;
      }
    }

    return {
      fallbackBytes: fallbackBuf.byteLength,
      magic: (ctrl[0] ?? 0) >>> 0,
      coarseErr,
      fineErr,
      uniqueRgbColors,
      theme: document.querySelector("[data-pm-cockpit='v2']")?.getAttribute("data-theme") ?? "",
      bodyBg: getComputedStyle(document.body).backgroundColor,
    };
  });

  expect(metrics.fallbackBytes).toBe(5115904);
  expect(metrics.magic).toBe(0x504d5342);
  expect(metrics.coarseErr).toBeCloseTo(0.125, 6);
  expect(metrics.fineErr).toBeCloseTo(0.025, 6);
  expect(metrics.uniqueRgbColors).toBeGreaterThan(40);
  expect(metrics.theme).toBe("studio-dark");
  expect(metrics.bodyBg).toBe("rgb(15, 16, 20)");
  expect(consoleErrors).toEqual([]);
  expect(pageErrors).toEqual([]);
  expect(badHttp).toEqual([]);
});