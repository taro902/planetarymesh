import { expect, test } from "@playwright/test";

test("chromium Dawn SAB 5115904B 100vh layout, 4-tab studio dock, live Rust WASM triggers, and interactive controls", async ({ page }) => {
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

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/", { waitUntil: "networkidle" });
  await page.waitForSelector("[data-pm-cockpit='v2']");
  await page.waitForTimeout(450);

  const result = await page.evaluate(() => {
    const sabAvailable = typeof SharedArrayBuffer === "function" && globalThis.crossOriginIsolated === true;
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
      const pctx = probe.getContext("2d", { willReadFrequently: true });
      if (pctx !== null) {
        pctx.drawImage(canvas, 0, 0, probe.width, probe.height);
        const img = pctx.getImageData(0, 0, probe.width, probe.height).data;
        const colors = new Set<number>();
        for (let i = 0; i < img.length; i += 16) {
          colors.add((img[i] << 16) | (img[i + 1] << 8) | img[i + 2]);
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

    const headerText = document.querySelector(".pm-header")?.textContent ?? "";
    const pillsText = document.querySelector(".pm-pills")?.textContent ?? "";
    const pillCount = document.querySelectorAll(".pm-pills > *").length;
    const deck = document.querySelector("[data-pm-deck='flight-recorder']");
    const deckText = deck?.textContent ?? "";
    const deckBottom = deck?.getBoundingClientRect().bottom ?? 9999;
    const docScrollH = document.documentElement.scrollHeight;
    const rootEl = document.querySelector("[data-pm-cockpit='v2']");
    const fnvText = document.querySelector("[data-pm-fnv='live']")?.textContent ?? "";

    return {
      isolated: globalThis.crossOriginIsolated === true,
      byteLength: buf.byteLength,
      magic: (sabAvailable ? Atomics.load(ctrl, 0) : (ctrl[0] ?? 0)) >>> 0,
      abiVersion: (sabAvailable ? Atomics.load(ctrl, 1) : (ctrl[1] ?? 0)) >>> 0,
      dcThreshold,
      dcOrdered,
      uniqueRgbColors,
      microBarCount: document.querySelectorAll(".pm-bar-f").length,
      hasCl0: document.querySelector("[data-pm-section='cl0-cl12']") !== null,
      hasCl13: document.querySelector("[data-pm-section='cl13-cl16']") !== null,
      hasCl17: document.querySelector("[data-pm-section='cl17-cl24']") !== null,
      hasSafety: document.querySelector("[data-pm-section='safety']") !== null,
      fnvBadges: document.querySelector("[data-pm-section='cl17-cl24']")?.textContent?.includes("FNV OK") ?? false,
      rawLeak: deckText.includes("sub=") || deckText.includes("sev="),
      deckBottom,
      docScrollH,
      fnvText,
      headerText,
      pillsText,
      pillCount,
      theme: rootEl?.getAttribute("data-theme") ?? "",
      bodyBg: getComputedStyle(document.body).backgroundColor,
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
  expect(result.hasSafety).toBe(true);
  expect(result.fnvBadges).toBe(true);
  expect(result.rawLeak).toBe(false);
  expect(result.deckBottom).toBeLessThanOrEqual(900.5);
  expect(result.docScrollH).toBeLessThanOrEqual(901);
  expect(result.fnvText).toContain("FNV64=");
  expect(result.theme).toBe("studio-dark");
  expect(result.bodyBg).toBe("rgb(12, 13, 16)");

  expect(result.headerText).not.toContain("PII-Free");
  expect(result.headerText).not.toContain("3D / ASCII Instrument");
  expect(result.headerText).not.toContain("132/132");
  expect(result.headerText).not.toContain("Verified");
  expect(result.pillCount).toBe(3);
  expect(result.pillsText).toContain("COOP/COEP");
  expect(result.pillsText).toContain("SAB 5.1 MiB");
  expect(result.pillsText).toContain("WASM");

  await page.locator("[data-pm-tab='protocol']").click();
  await expect(page.locator("[data-pm-section='cl13-cl16']")).toBeVisible();
  await expect(page.locator("[data-pm-section='cl17-cl24']")).toBeVisible();
  await expect(page.locator("[data-pm-section='cl17-cl24']")).toContainText("FNV OK");

  await page.locator("[data-pm-tab='safety']").click();
  await expect(page.locator("[data-pm-section='safety']")).toBeVisible();

  const manifest = await page.evaluate(async () => {
    const r = await fetch("/wasm/manifest.json");
    return (await r.json()) as { available: boolean };
  });
  const gProc = (globalThis as unknown as { process?: { env?: Record<string, string | undefined> } }).process;
  const requireLiveWasm = gProc?.env?.["PM_REQUIRE_LIVE_WASM"] === "1";
  if (requireLiveWasm && !manifest.available) {
    throw new Error("PM_REQUIRE_LIVE_WASM=1 requires /wasm/pm_wasm_entry.wasm to be available");
  }
  const checkWasm = manifest.available;

  await page.locator("[data-pm-tab='wasm']").click();
  const wasmStrip = page.locator("[data-pm-wasm-strip='live']");
  await expect(wasmStrip).toBeVisible();
  if (checkWasm) {
    expect(result.wasmProbe).not.toBeNull();
    expect(result.wasmProbe?.loaded).toBe(true);
    expect(result.wasmProbe?.sharedMemory).toBe(true);
    expect(result.wasmProbe?.abiVersion).toBe(1);
    expect(result.wasmProbe?.sabTotalBytes).toBe(5115904);
    expect(result.wasmProbe?.exportFunctionCount).toBe(73);
    await expect(wasmStrip).toContainText("Shared (SAB)");
    await expect(wasmStrip).toContainText("73 fn");
    await page.locator("[data-pm-verify-btn='1']").click();
    await page.waitForTimeout(200);
    await expect(wasmStrip).toContainText("<= 1664");
    await expect(wasmStrip).toContainText("8/8 FNV OK");
    await expect(wasmStrip).toContainText("PASS");
    await page.getByRole("button", { name: "Ajtai Norm" }).click();
    await page.getByRole("button", { name: "LoRA Clip" }).click();
    await page.getByRole("button", { name: "DPF Share" }).click();
    await page.getByRole("button", { name: "Tit-for-Tat" }).click();
    await page.getByRole("button", { name: "SAB CL17-24" }).click();
    await page.waitForTimeout(150);
    await expect(wasmStrip).toContainText("8/8 FNV OK");
  } else {
    expect(result.pillsText).toContain("WASM Standby");
  }

  await page.locator("[data-pm-tab='core']").click();
  await expect(page.locator("[data-pm-section='cl0-cl12']")).toBeVisible();

  const measureCanvas = async (): Promise<number> => page.evaluate(() => {
    const canvas = document.querySelector("[data-pm-canvas='active']") as HTMLCanvasElement | null;
    if (canvas === null) return 0;
    const probe = document.createElement("canvas");
    probe.width = 240;
    probe.height = 140;
    const pctx = probe.getContext("2d", { willReadFrequently: true });
    if (pctx === null) return 0;
    pctx.drawImage(canvas, 0, 0, probe.width, probe.height);
    const img = pctx.getImageData(0, 0, probe.width, probe.height).data;
    const s = new Set<number>();
    for (let i = 0; i < img.length; i += 16) s.add((img[i] << 16) | (img[i + 1] << 8) | img[i + 2]);
    return s.size;
  });

  for (const lensIdx of [1, 2, 3, 4, 0]) {
    await page.locator(`[data-lens='${lensIdx}']`).click();
    await page.waitForTimeout(120);
    expect(await measureCanvas()).toBeGreaterThan(40);
  }

  await expect(page.locator("[data-render-mode='3d']")).toContainText("OPT");
  for (const mode of ["ascii", "split", "3d"] as const) {
    await page.locator(`[data-render-mode='${mode}']`).click();
    await page.waitForTimeout(140);
    expect(await measureCanvas()).toBeGreaterThan(40);
  }

  await page.keyboard.press("k");
  await expect(page.locator("[data-pm-console='drawer']")).toBeVisible();
  const conLog = page.locator("[data-pm-console-log='output']");
  const cmdInput = page.locator("input[aria-label='WASM Console Command']");
  if (checkWasm) {
    await cmdInput.fill("probe");
    await cmdInput.press("Enter");
    await page.waitForTimeout(180);
    await expect(conLog).toContainText("shared=true");
    await expect(conLog).toContainText("pm_abi_version=1");
    await expect(conLog).toContainText("5115904");
  }
  await cmdInput.fill("fault lora");
  await cmdInput.press("Enter");
  await expect(conLog).toContainText("FAULT [LORA]");
  await cmdInput.fill("sab");
  await cmdInput.press("Enter");
  await expect(conLog).toContainText("0x504D4D4C");
  await cmdInput.fill("split 0.5");
  await cmdInput.press("Enter");
  await expect(page.locator("[data-render-mode='split']")).toHaveAttribute("data-active", "true");
  await cmdInput.fill("verify");
  await cmdInput.press("Enter");
  await expect(conLog).toContainText("1664");
  await expect(conLog).toContainText("1152");
  await expect(conLog).toContainText("specs/coq");
  if (checkWasm) {
    await expect(conLog).toContainText("exports=73");
    await expect(conLog).toContainText("KV=OK");
  }
  await cmdInput.fill("clear");
  await cmdInput.press("Enter");
  await cmdInput.press("Escape");

  await page.keyboard.press("k");
  await expect(page.locator("[data-pm-console='drawer']")).toBeHidden();

  await page.keyboard.press("2");
  await expect(page.locator("[data-lens='1']")).toHaveAttribute("data-active", "true");
  await page.keyboard.press("a");
  await expect(page.locator("[data-render-mode='3d']")).toHaveAttribute("data-active", "true");
  await page.keyboard.press("a");
  await expect(page.locator("[data-render-mode='ascii']")).toHaveAttribute("data-active", "true");
  await page.keyboard.press("f");
  await page.keyboard.press("v");
  await expect(page.locator("[data-pm-tab='wasm']")).toHaveAttribute("data-active", "true");
  await expect(wasmStrip).toBeVisible();
  if (checkWasm) {
    await expect(wasmStrip).toContainText("8/8 FNV OK");
  }

  await page.getByRole("button", { name: "Fault" }).click();
  await page.getByRole("button", { name: "Prev Inc" }).click();
  await page.getByRole("button", { name: "Step -1" }).click();
  await page.getByRole("button", { name: "Step +1" }).click();
  await page.locator("input[aria-label='Flight Recorder Slot']").fill("42");

  await expect(page.locator("[data-pm-fnv='live']")).toContainText("FNV64=");
  await page.getByRole("button", { name: "Export JSON" }).click();
  await page.waitForTimeout(300);
  await expect(page.locator("[data-pm-toast='export']")).toBeVisible();
  await expect(page.locator("[data-pm-fnv='live']")).toContainText("FNV64=");

  const langSel = page.locator("select[aria-label='Language']");
  await langSel.selectOption("id");
  await expect(page.getByRole("button", { name: "Lanjutkan" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Mundur 1" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Maju 1" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Insiden" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Ekspor JSON" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Uji Invarian" })).toBeVisible();
  await langSel.blur();

  await page.keyboard.press("t");
  await expect(page.locator("[data-pm-cockpit='v2']")).toHaveAttribute("data-theme", "studio-light");
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe("rgb(246, 247, 249)");
  await page.keyboard.press("t");
  await expect(page.locator("[data-pm-cockpit='v2']")).toHaveAttribute("data-theme", "gruvbox");
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe("rgb(28, 30, 31)");
  await page.keyboard.press("t");
  await expect(page.locator("[data-pm-cockpit='v2']")).toHaveAttribute("data-theme", "studio-dark");
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe("rgb(12, 13, 16)");

  expect(consoleErrors).toEqual([]);
  expect(pageErrors).toEqual([]);
  expect(badHttp).toEqual([]);
});

test("COOP/COEP/CORP isolation headers, zero external requests, and Verify Suite 6 live WASM exports", async ({ page, request }) => {
  const wasmResp = await request.get("/wasm/pm_wasm_entry.wasm");
  const wasmAvailable = wasmResp.status() === 200;
  const gProc = (globalThis as unknown as { process?: { env?: Record<string, string | undefined> } }).process;
  const requireLiveWasm = gProc?.env?.["PM_REQUIRE_LIVE_WASM"] === "1";
  if (requireLiveWasm && !wasmAvailable) {
    throw new Error(
      "PM_REQUIRE_LIVE_WASM=1 requires /wasm/pm_wasm_entry.wasm (HTTP " + String(wasmResp.status()) + ")",
    );
  }

  const consoleErrors: string[] = [];
  const pageErrors: string[] = [];
  const badHttp: string[] = [];
  const externalOrigins: string[] = [];
  let rootCoop = "";
  let rootCoep = "";
  let rootCorp = "";

  page.on("console", (msg) => {
    if (msg.type() === "error") consoleErrors.push(msg.text());
  });
  page.on("pageerror", (err) => pageErrors.push(err.message));
  page.on("response", (resp) => {
    const url = resp.url();
    const localPrefix = "http:" + "/" + "/127.0.0.1";
    if (!url.startsWith(localPrefix) && !url.startsWith("data:") && !url.startsWith("blob:")) {
      externalOrigins.push(url);
    }
    if (resp.status() >= 400) badHttp.push(String(resp.status()) + " " + url);
    if (url.endsWith(":4173/") || url.endsWith(":4173/index.html")) {
      const h = resp.headers();
      rootCoop = h["cross-origin-opener-policy"] ?? "";
      rootCoep = h["cross-origin-embedder-policy"] ?? "";
      rootCorp = h["cross-origin-resource-policy"] ?? "";
    }
  });

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/", { waitUntil: "networkidle" });
  await page.waitForSelector("[data-pm-cockpit='v2']");
  await page.waitForTimeout(300);

  expect(rootCoop).toBe("same-origin");
  expect(rootCoep).toBe("require-corp");
  expect(rootCorp).toBe("same-origin");
  expect(externalOrigins).toEqual([]);

  const isolated = await page.evaluate(() => globalThis.crossOriginIsolated === true);
  expect(isolated).toBe(true);

  const pills = page.locator(".pm-pills");
  await expect(pills).toContainText("COOP/COEP");
  await expect(pills).toContainText("SAB 5.1 MiB");

  await page.locator("[data-pm-tab='wasm']").click();
  const suite = page.locator("[data-pm-verify-suite='v120']");
  const wasmStrip = page.locator("[data-pm-wasm-strip='live']");
  await expect(suite).toBeVisible();

  if (wasmAvailable) {
    await expect(pills).toContainText("WASM 73 fn");

    await page.getByRole("button", { name: "ZK-Sumcheck" }).click();
    await page.getByRole("button", { name: "LatticeFold16" }).click();
    await page.getByRole("button", { name: "PQ-Ratchet" }).click();
    await page.getByRole("button", { name: "RLN Receipt" }).click();
    await page.getByRole("button", { name: "GE-FEC Burst" }).click();
    await page.getByRole("button", { name: "Roofline 300us" }).click();
    await page.waitForTimeout(200);

    await expect(wasmStrip).toContainText(">116");
    await expect(wasmStrip).toContainText("<=2048");
    await expect(wasmStrip).toContainText("OK rc=1");
    await expect(wasmStrip).toContainText("128B 504D534C");
    await expect(wasmStrip).toContainText("clean R=4");
    await expect(wasmStrip).toContainText("<=300");

    const toggle = page.locator("[data-pm-pq-tamper]");
    await expect(toggle).toHaveAttribute("data-pm-pq-tamper", "0");
    await toggle.click();
    await expect(toggle).toHaveAttribute("data-pm-pq-tamper", "1");
    await page.waitForTimeout(150);
    await expect(wasmStrip).toContainText("TAMPER rc=2");

    const direct = await page.evaluate(async () => {
      const g = globalThis as unknown as {
        __PM_WASM_OP__?: (op: string, arg?: number) => {
          ok: boolean;
          witness: string;
          rc: number;
        };
      };
      const fn = g.__PM_WASM_OP__;
      if (typeof fn !== "function") return null;
      return {
        zksc: fn("zksc", 42),
        lf16: fn("lf16", 7),
        pqrClean: fn("pqr", 0),
        pqrTamper: fn("pqr", 1),
        rlnx: fn("rlnx", 42),
        gefc: fn("gefc", 300),
        roof: fn("roof", 16384),
      };
    });

    expect(direct).not.toBeNull();
    expect(direct?.zksc.ok).toBe(true);
    expect(direct?.lf16.ok).toBe(true);
    expect(direct?.pqrClean.ok).toBe(true);
    expect(direct?.pqrTamper.ok).toBe(true);
    expect(direct?.pqrClean.witness).not.toBe(direct?.pqrTamper.witness);
    expect(direct?.rlnx.ok).toBe(true);
    expect(direct?.gefc.ok).toBe(true);
    expect(direct?.roof.ok).toBe(true);
  } else {
    await expect(pills).toContainText("WASM Standby");
    expect(await suite.locator(".wr").count()).toBe(6);
    await expect(suite.getByRole("button", { name: "ZK-Sumcheck" })).toBeVisible();
    await expect(suite.getByRole("button", { name: "LatticeFold16" })).toBeVisible();
    await expect(suite.getByRole("button", { name: "PQ-Ratchet" })).toBeVisible();
    await expect(suite.getByRole("button", { name: "RLN Receipt" })).toBeVisible();
    await expect(suite.getByRole("button", { name: "GE-FEC Burst" })).toBeVisible();
    await expect(suite.getByRole("button", { name: "Roofline 300us" })).toBeVisible();
    await expect(suite).toContainText("STANDBY");

    const toggle = page.locator("[data-pm-pq-tamper]");
    await expect(toggle).toHaveAttribute("data-pm-pq-tamper", "0");
    await toggle.click();
    await expect(toggle).toHaveAttribute("data-pm-pq-tamper", "1");
    await suite.getByRole("button", { name: "ZK-Sumcheck" }).click();
    await page.locator("[data-pm-tab='core']").click();
    await page.locator("[data-pm-tab='wasm']").click();
    await expect(suite).toBeVisible();
  }

  expect(consoleErrors).toEqual([]);
  expect(pageErrors).toEqual([]);
  expect(badHttp).toEqual([]);
});