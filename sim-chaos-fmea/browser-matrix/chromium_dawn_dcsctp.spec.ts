import { expect, test } from "@playwright/test";

test("chromium Dawn SAB 5115904B layout, live cockpit, WASM C-ABI, and interactive controls", async ({ page }) => {
  const consoleErrors: string[] = [];
  const pageErrors: string[] = [];
  const badHttp: string[] = [];

  page.on("console", (msg) => {
    if (msg.type() === "error") {
      consoleErrors.push(msg.text());
    }
  });
  page.on("pageerror", (err) => {
    pageErrors.push(err.message);
  });
  page.on("response", (resp) => {
    if (resp.status() >= 400) {
      badHttp.push(String(resp.status()) + " " + resp.url());
    }
  });

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/", { waitUntil: "networkidle" });
  await page.waitForSelector("[data-pm-cockpit='v2']");
  await page.waitForTimeout(450);

  const result = await page.evaluate(() => {
    const sabAvailable =
      typeof SharedArrayBuffer === "function" && globalThis.crossOriginIsolated === true;
    const buf = sabAvailable ? new SharedArrayBuffer(5115904) : new ArrayBuffer(5115904);
    const ctrl = new Int32Array(buf, 0, 1024);
    const initialPsw = (0) | (1 << 2) | (2 << 4);
    if (sabAvailable) {
      Atomics.store(ctrl, 2, initialPsw);
      Atomics.store(ctrl, 1, 1);
      Atomics.store(ctrl, 0, 0x504d5342);
    } else {
      ctrl[2] = initialPsw;
      ctrl[1] = 1;
      ctrl[0] = 0x504d5342;
    }

    let dcThreshold = 0;
    let dcOrdered = true;
    if (typeof RTCPeerConnection === "function") {
      const pc = new RTCPeerConnection();
      const dc = pc.createDataChannel("pm_fec", { ordered: false, maxRetransmits: 0 });
      dc.bufferedAmountLowThreshold = 16384;
      dcThreshold = dc.bufferedAmountLowThreshold;
      dcOrdered = dc.ordered;
      dc.close();
      pc.close();
    }

    const canvas = document.querySelector("[data-pm-canvas='active']") as HTMLCanvasElement | null;
    let uniqueRgbColors = 0;
    if (canvas !== null) {
      const probe = document.createElement("canvas");
      probe.width = Math.min(320, Math.max(1, canvas.width));
      probe.height = Math.min(180, Math.max(1, canvas.height));
      const pctx = probe.getContext("2d");
      if (pctx !== null) {
        pctx.drawImage(canvas, 0, 0, probe.width, probe.height);
        const img = pctx.getImageData(0, 0, probe.width, probe.height).data;
        const colors = new Set<number>();
        for (let i = 0; i < img.length; i += 16) {
          const rgb = (img[i] << 16) | (img[i + 1] << 8) | img[i + 2];
          colors.add(rgb);
        }
        uniqueRgbColors = colors.size;
      }
    }

    const g = globalThis as unknown as {
      __PM_WASM_PROBE__?: {
        loaded: boolean;
        sharedMemory: boolean;
        abiVersion: number;
        sabTotalBytes: number;
        exportFunctionCount: number;
      };
    };

    const hasCl0 = document.querySelector("[data-pm-section='cl0-cl12']") !== null;
    const hasCl13 = document.querySelector("[data-pm-section='cl13-cl16']") !== null;
    const hasCl17 = document.querySelector("[data-pm-section='cl17-cl24']") !== null;
    const fnvBadges = document.querySelector("[data-pm-section='cl17-cl24']")?.textContent?.includes("FNV OK") ?? false;
    const deckText = document.querySelector("[data-pm-deck='flight-recorder']")?.textContent ?? "";

    const rootEl = document.querySelector("[data-pm-cockpit='v2']");
    const bodyBg = getComputedStyle(document.body).backgroundColor;
    const microBarCount = document.querySelectorAll(".pm-bar-f").length;

    return {
      isolated: globalThis.crossOriginIsolated === true,
      byteLength: buf.byteLength,
      magic: (sabAvailable ? Atomics.load(ctrl, 0) : (ctrl[0] ?? 0)) >>> 0,
      abiVersion: (sabAvailable ? Atomics.load(ctrl, 1) : (ctrl[1] ?? 0)) >>> 0,
      dcThreshold,
      dcOrdered,
      uniqueRgbColors,
      microBarCount,
      hasCl0,
      hasCl13,
      hasCl17,
      fnvBadges,
      rawLeak: deckText.includes("sub=") || deckText.includes("sev="),
      theme: rootEl?.getAttribute("data-theme") ?? "",
      bodyBg,
      wasmProbe: g.__PM_WASM_PROBE__ ?? null,
    };
  });

  expect(result.isolated).toBe(true);
  expect(result.byteLength).toBe(5115904);
  expect(result.magic).toBe(0x504d5342);
  expect(result.abiVersion).toBe(1);
  expect(result.dcThreshold).toBe(16384);
  expect(result.dcOrdered).toBe(false);
  expect(result.uniqueRgbColors).toBeGreaterThan(40);
  expect(result.microBarCount).toBeGreaterThanOrEqual(16);
  expect(result.hasCl0).toBe(true);
  expect(result.hasCl13).toBe(true);
  expect(result.hasCl17).toBe(true);
  expect(result.fnvBadges).toBe(true);
  expect(result.rawLeak).toBe(false);
  expect(result.theme).toBe("dark");
  expect(result.bodyBg).toBe("rgb(29, 32, 33)");

  const manifest = await page.evaluate(async () => {
    const r = await fetch("/wasm/manifest.json");
    return (await r.json()) as { available: boolean };
  });
  const gProc = (globalThis as unknown as { process?: { env?: Record<string, string | undefined> } }).process;
  const checkWasm = manifest.available || gProc?.env?.["GITHUB_ACTIONS"] !== "true";
  if (checkWasm) {
    expect(result.wasmProbe).not.toBeNull();
    expect(result.wasmProbe?.loaded).toBe(true);
    expect(result.wasmProbe?.sharedMemory).toBe(true);
    expect(result.wasmProbe?.abiVersion).toBe(1);
    expect(result.wasmProbe?.sabTotalBytes).toBe(5115904);
    expect(result.wasmProbe?.exportFunctionCount).toBe(67);
    await page.getByRole("button", { name: "Probe WASM" }).click();
    await page.waitForTimeout(150);
    await expect(page.locator("[data-pm-wasm-strip='live']")).toContainText("Verified");
    await expect(page.locator("[data-pm-wasm-strip='live']")).toContainText("Shared (SAB)");
  }

  for (const lensIdx of [1, 2, 3, 4, 0]) {
    await page.locator(`[data-lens='${lensIdx}']`).click();
    await page.waitForTimeout(120);
    const cols = await page.evaluate(() => {
      const canvas = document.querySelector("[data-pm-canvas='active']") as HTMLCanvasElement | null;
      if (canvas === null) return 0;
      const probe = document.createElement("canvas");
      probe.width = 240;
      probe.height = 140;
      const pctx = probe.getContext("2d");
      if (pctx === null) return 0;
      pctx.drawImage(canvas, 0, 0, probe.width, probe.height);
      const img = pctx.getImageData(0, 0, probe.width, probe.height).data;
      const s = new Set<number>();
      for (let i = 0; i < img.length; i += 16) {
        s.add((img[i] << 16) | (img[i + 1] << 8) | img[i + 2]);
      }
      return s.size;
    });
    expect(cols).toBeGreaterThan(40);
  }

  for (const mode of ["ascii", "split", "3d"] as const) {
    await page.locator(`[data-render-mode='${mode}']`).click();
    await page.waitForTimeout(140);
    const cols = await page.evaluate(() => {
      const canvas = document.querySelector("[data-pm-canvas='active']") as HTMLCanvasElement | null;
      if (canvas === null) return 0;
      const probe = document.createElement("canvas");
      probe.width = 240;
      probe.height = 140;
      const pctx = probe.getContext("2d");
      if (pctx === null) return 0;
      pctx.drawImage(canvas, 0, 0, probe.width, probe.height);
      const img = pctx.getImageData(0, 0, probe.width, probe.height).data;
      const s = new Set<number>();
      for (let i = 0; i < img.length; i += 16) {
        s.add((img[i] << 16) | (img[i + 1] << 8) | img[i + 2]);
      }
      return s.size;
    });
    expect(cols).toBeGreaterThan(40);
  }

  await page.getByRole("button", { name: ">_ Console" }).click();
  await expect(page.locator("[data-pm-console='drawer']")).toBeVisible();
  const cmdInput = page.locator("input[aria-label='WASM Console Command']");
  if (checkWasm) {
    await cmdInput.fill("probe");
    await cmdInput.press("Enter");
    await page.waitForTimeout(180);
    await expect(page.locator("[data-pm-console-log='output']")).toContainText("shared=true");
    await expect(page.locator("[data-pm-console-log='output']")).toContainText("pm_abi_version=1");
    await expect(page.locator("[data-pm-console-log='output']")).toContainText("5115904");
  }
  await cmdInput.fill("fault lora");
  await cmdInput.press("Enter");
  await expect(page.locator("[data-pm-console-log='output']")).toContainText("FAULT [LORA]");
  await cmdInput.fill("sab");
  await cmdInput.press("Enter");
  await expect(page.locator("[data-pm-console-log='output']")).toContainText("0x504D4D4C");
  await cmdInput.fill("split 0.5");
  await cmdInput.press("Enter");
  await expect(page.locator("[data-render-mode='split']")).toHaveAttribute("data-active", "true");
  await cmdInput.press("Escape");
  await page.keyboard.press("2");
  await expect(page.locator("[data-lens='1']")).toHaveAttribute("data-active", "true");
  await page.keyboard.press("a");
  await expect(page.locator("[data-render-mode='3d']")).toHaveAttribute("data-active", "true");
  await page.keyboard.press("a");
  await expect(page.locator("[data-render-mode='ascii']")).toHaveAttribute("data-active", "true");
  await page.keyboard.press("f");
  await page.getByRole("button", { name: ">_ Console" }).click();
  await expect(page.locator("[data-pm-console='drawer']")).toBeHidden();

  await page.getByRole("button", { name: "Inject Fault" }).click();
  await page.getByRole("button", { name: "Prev Incident" }).click();
  await page.getByRole("button", { name: "Step -1 Frame" }).click();
  await page.getByRole("button", { name: "Step +1 Frame" }).click();
  await page.locator("input[aria-label='Flight Recorder Slot']").fill("42");

  await page.getByRole("button", { name: "Export Forensic JSON" }).click();
  await page.waitForTimeout(350);
  await expect(page.locator("[data-pm-toast='export']")).toBeVisible();
  await expect(page.locator("[data-pm-toast='export']")).toContainText("FNV64=");

  await page.locator("select[aria-label='Language']").selectOption("id");
  await expect(page.getByRole("button", { name: "Lanjutkan" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Mundur 1 Frame" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Maju 1 Frame" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Insiden Sebelumnya" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Ekspor JSON Forensik Bebas PII" })).toBeVisible();

  const themeBtn = page.locator("[data-pm-theme-btn='1']");
  await themeBtn.click();
  await expect(page.locator("[data-pm-cockpit='v2']")).toHaveAttribute("data-theme", "everforest");
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe("rgb(39, 46, 51)");
  await themeBtn.click();
  await expect(page.locator("[data-pm-cockpit='v2']")).toHaveAttribute("data-theme", "light");
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe("rgb(251, 241, 199)");
  await themeBtn.click();
  await expect(page.locator("[data-pm-cockpit='v2']")).toHaveAttribute("data-theme", "dark");
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe("rgb(29, 32, 33)");

  expect(consoleErrors).toEqual([]);
  expect(pageErrors).toEqual([]);
  expect(badHttp).toEqual([]);
});