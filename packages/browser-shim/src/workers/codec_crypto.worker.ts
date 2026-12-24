import { attachExistingSab, type SabBootstrapHandle } from "../sab_bootstrap_fallback.js";
import { instantiatePlanetaryWasm } from "../wasm_shared_loader.js";
import type { WorkerInitPayload } from "../worker_pool_spawner.js";

interface CodecCryptoWasmExports {
  pm_crypto_record_audit_defcon(byzantineFault: number): number;
}

interface CodecCommand {
  readonly type: "pm_init" | "pm_audit_outcome" | "pm_verify_rlnc_frame";
  readonly byzantineFault?: boolean;
  readonly bodyBytes?: Uint8Array;
}

let sabHandle: SabBootstrapHandle | null = null;
let wasmExports: CodecCryptoWasmExports | null = null;
let localAudits = 0;
let localFaults = 0;

self.onmessage = (ev: MessageEvent<WorkerInitPayload | CodecCommand>) => {
  const msg = ev.data;
  if (msg.type === "pm_init") {
    const init = msg as WorkerInitPayload;
    sabHandle = attachExistingSab(init.sab);
    void (async () => {
      let wasmLoaded = false;
      let sharedMemory = false;
      let abiVersion = 0;
      let sabTotalBytes = 0;
      let exportFunctionCount = 0;
      try {
        const res = await instantiatePlanetaryWasm(init.wasmUrl, init.wasmMemory);
        if (res !== null) {
          wasmExports = res.exports as unknown as CodecCryptoWasmExports;
          wasmLoaded = true;
          sharedMemory = res.sharedMemory;
          abiVersion = res.abiVersion;
          sabTotalBytes = res.sabTotalBytes;
          exportFunctionCount = res.exportFunctionCount;
        }
      } catch {
        wasmExports = null;
      }
      self.postMessage({
        type: "pm_codec_crypto_ready",
        wasmLoaded,
        sharedMemory,
        abiVersion,
        sabTotalBytes,
        exportFunctionCount,
        sabMode: sabHandle?.mode ?? "message_channel_fallback",
      });
    })();
    return;
  }

  if (msg.type === "pm_audit_outcome") {
    const fault = msg.byzantineFault === true;
    localAudits += 1;
    if (fault) {
      localFaults += 1;
    }
    const defcon =
      wasmExports !== null && typeof wasmExports.pm_crypto_record_audit_defcon === "function"
        ? wasmExports.pm_crypto_record_audit_defcon(fault ? 1 : 0)
        : localAudits >= 50 && localFaults * 10000 >= localAudits * 200
          ? 3
          : 0;
    self.postMessage({ type: "pm_defcon_status", defconLevel: defcon });
    return;
  }

  if (msg.type === "pm_verify_rlnc_frame" && msg.bodyBytes !== undefined) {
    const validShape = msg.bodyBytes.byteLength === 1120;
    self.postMessage({ type: "pm_rlnc_verify_result", validShape });
  }
};