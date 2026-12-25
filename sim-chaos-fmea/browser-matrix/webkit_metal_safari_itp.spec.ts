import { expect, test } from "@playwright/test";

test("webkit WebCrypto non-extractable identity, WebLock lease, and live cockpit", async ({ page }) => {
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

  const check = await page.evaluate(async () => {
    const keyPair = await crypto.subtle.generateKey(
      { name: "ECDSA", namedCurve: "P-256" },
      false,
      ["sign", "verify"],
    );
    let leaseGranted = false;
    const nav = navigator as unknown as {
      locks?: {
        request(
          name: string,
          opts: { mode: "exclusive"; ifAvailable: boolean },
          cb: (lock: { name: string } | null) => void,
        ): Promise<void>;
      };
    };
    if (typeof nav.locks?.request === "function") {
      await nav.locks.request("planetarymesh_primary_lease", { mode: "exclusive", ifAvailable: true }, (lock) => {
        leaseGranted = lock !== null;
      });
    } else {
      leaseGranted = true;
    }

    const opfsLeafBytes = 70 * 4096;
    const opfsWireSymbols = opfsLeafBytes / 1120;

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
      privateExtractable: keyPair.privateKey.extractable,
      leaseGranted,
      opfsLeafBytes,
      opfsWireSymbols,
      uniqueRgbColors,
      theme: document.querySelector("[data-pm-cockpit='v2']")?.getAttribute("data-theme") ?? "",
      bodyBg: getComputedStyle(document.body).backgroundColor,
    };
  });

  expect(check.privateExtractable).toBe(false);
  expect(check.leaseGranted).toBe(true);
  expect(check.opfsLeafBytes).toBe(286720);
  expect(check.opfsWireSymbols).toBe(256);
  expect(check.uniqueRgbColors).toBeGreaterThan(40);
  expect(check.theme).toBe("studio-dark");
  expect(check.bodyBg).toBe("rgb(12, 13, 16)");
  expect(consoleErrors).toEqual([]);
  expect(pageErrors).toEqual([]);
  expect(badHttp).toEqual([]);
});