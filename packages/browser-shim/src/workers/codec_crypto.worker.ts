import { attachExistingSab, type SabBootstrapHandle } from "../sab_bootstrap_fallback";
import type { WorkerInitPayload } from "../worker_pool_spawner";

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

async function loadCodecWasm(wasmUrl: string): Promise<CodecCryptoWasmExports | null> {
  if (wasmUrl.length === 0) {
    return null;
  }
  try {
    const resp = await fetch(wasmUrl);
    if (!resp.ok) {
      return null;
    }
    const bytes = await resp.arrayBuffer();
    const inst = await WebAssembly.instantiate(bytes, {});
    return inst.instance.exports as unknown as CodecCryptoWasmExports;
  } catch {
    return null;
  }
}

self.onmessage = (ev: MessageEvent<WorkerInitPayload | CodecCommand>) => {
  const msg = ev.data;
  if (msg.type === "pm_init") {
    const init = msg as WorkerInitPayload;
    sabHandle = attachExistingSab(init.sab);
    void (async () => {
      wasmExports = await loadCodecWasm(init.wasmUrl);
      self.postMessage({
        type: "pm_codec_crypto_ready",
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
      wasmExports !== null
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