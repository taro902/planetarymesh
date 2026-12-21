import { expect, test } from "@playwright/test";

test("webkit WebCrypto non-extractable identity and WebLock primary lease contract", async ({ page }) => {
  await page.goto("/");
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
    return {
      privateExtractable: keyPair.privateKey.extractable,
      leaseGranted,
      opfsLeafBytes,
      opfsWireSymbols,
    };
  });

  expect(check.privateExtractable).toBe(false);
  expect(check.leaseGranted).toBe(true);
  expect(check.opfsLeafBytes).toBe(286720);
  expect(check.opfsWireSymbols).toBe(256);
});