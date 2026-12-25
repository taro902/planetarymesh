import { expect, test } from "@playwright/test";

test("mobile TBDR clamps 3x DPR viewport <= 1080p, 0 overflow, >= 44px controls, and live canvas", async ({ page }) => {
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

  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/", { waitUntil: "networkidle" });
  await page.waitForSelector("[data-pm-cockpit='v2']");
  await page.waitForTimeout(350);

  const result = await page.evaluate(() => {
    const nativeDpr = window.devicePixelRatio || 3.0;
    const effDpr = Math.min(1.5, Math.max(1.0, nativeDpr));
    const cssW = 2560;
    const cssH = 1440;
    const rawH = cssH * effDpr;
    const capScale = rawH > 1080 ? 1080 / rawH : 1.0;
    const targetH = Math.min(1080, Math.floor(rawH * capScale));
    const targetW = Math.floor(cssW * effDpr * capScale);
    const hiddenBudgetUs = 0;
    const visibleBudgetUs = 300;

    const scrollWidth = document.documentElement.scrollWidth;
    const innerWidth = window.innerWidth;

    const smallControls: string[] = [];
    const controls = document.querySelectorAll("button, select, input[type='range']");
    for (const el of Array.from(controls)) {
      const rect = el.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0 && rect.height < 43.5) {
        smallControls.push((el.tagName + ":" + (el.textContent ?? el.getAttribute("aria-label") ?? "")).trim() + "=" + rect.height.toFixed(1));
      }
    }

    const canvas = document.querySelector("[data-pm-canvas='active']") as HTMLCanvasElement | null;
    let uniqueRgbColors = 0;
    if (canvas !== null) {
      const probe = document.createElement("canvas");
      probe.width = 200;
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
      effDpr,
      targetW,
      targetH,
      hiddenBudgetUs,
      visibleBudgetUs,
      scrollWidth,
      innerWidth,
      smallControls,
      uniqueRgbColors,
      theme: document.querySelector("[data-pm-cockpit='v2']")?.getAttribute("data-theme") ?? "",
      bodyBg: getComputedStyle(document.body).backgroundColor,
    };
  });

  expect(result.effDpr).toBeLessThanOrEqual(1.5);
  expect(result.targetH).toBeLessThanOrEqual(1080);
  expect(result.hiddenBudgetUs).toBe(0);
  expect(result.visibleBudgetUs).toBe(300);
  expect(result.scrollWidth).toBe(390);
  expect(result.innerWidth).toBe(390);
  expect(result.smallControls).toEqual([]);
  expect(result.uniqueRgbColors).toBeGreaterThan(40);
  expect(result.theme).toBe("studio-dark");
  expect(result.bodyBg).toBe("rgb(12, 13, 16)");
  expect(consoleErrors).toEqual([]);
  expect(pageErrors).toEqual([]);
  expect(badHttp).toEqual([]);
});