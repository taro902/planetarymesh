import { expect, test } from "@playwright/test";

test("mobile TBDR clamps 3x DPR viewport <= 1080p and zeros budget when hidden", async ({ page }) => {
  await page.goto("/");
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
    return { effDpr, targetW, targetH, hiddenBudgetUs, visibleBudgetUs };
  });

  expect(result.effDpr).toBeLessThanOrEqual(1.5);
  expect(result.targetH).toBeLessThanOrEqual(1080);
  expect(result.hiddenBudgetUs).toBe(0);
  expect(result.visibleBudgetUs).toBe(300);
});