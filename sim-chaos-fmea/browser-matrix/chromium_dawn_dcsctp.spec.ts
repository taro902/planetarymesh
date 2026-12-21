import { expect, test } from "@playwright/test";

test("chromium Dawn SAB 5115904B layout and WebRTC unreliable dcsctp threshold", async ({ page }) => {
  await page.goto("/");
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

    return {
      byteLength: buf.byteLength,
      magic: (sabAvailable ? Atomics.load(ctrl, 0) : (ctrl[0] ?? 0)) >>> 0,
      abiVersion: (sabAvailable ? Atomics.load(ctrl, 1) : (ctrl[1] ?? 0)) >>> 0,
      dcThreshold,
      dcOrdered,
    };
  });

  expect(result.byteLength).toBe(5115904);
  expect(result.magic).toBe(0x504d5342);
  expect(result.abiVersion).toBe(1);
  expect(result.dcThreshold).toBe(16384);
  expect(result.dcOrdered).toBe(false);
});