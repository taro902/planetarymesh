import { attachExistingSab, type SabBootstrapHandle } from "../sab_bootstrap_fallback.js";
import { instantiatePlanetaryWasm } from "../wasm_shared_loader.js";
import { WIRE_MAX_PACKET_BYTES } from "../webrtc_unreliable_channel.js";
import type { WorkerInitPayload } from "../worker_pool_spawner.js";

interface NetworkWasmExports {
  pm_net_dcsctp_can_send(bufferedBytes: number, bdpBytes: number, packetBytes: number): number;
  pm_net_weibull_probe_secs(sessionAgeSecs: bigint): number;
}

interface NetworkCommand {
  readonly type: "pm_init" | "pm_tx_gate" | "pm_weibull_probe" | "pm_rx_wire_frame";
  readonly bufferedBytes?: number;
  readonly bdpBytes?: number;
  readonly packetBytes?: number;
  readonly sessionAgeSecs?: number;
  readonly frame?: Uint8Array;
}

let sabHandle: SabBootstrapHandle | null = null;
let wasmExports: NetworkWasmExports | null = null;
let rxFrames = 0;

self.onmessage = (ev: MessageEvent<WorkerInitPayload | NetworkCommand>) => {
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
          wasmExports = res.exports as unknown as NetworkWasmExports;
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
        type: "pm_network_ready",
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

  if (msg.type === "pm_tx_gate") {
    const buffered = Number.isFinite(msg.bufferedBytes) ? Math.max(0, Math.floor(msg.bufferedBytes as number)) : 0;
    const bdp = Number.isFinite(msg.bdpBytes) ? Math.max(0, Math.floor(msg.bdpBytes as number)) : 131072;
    const pkt = Number.isFinite(msg.packetBytes) ? Math.max(0, Math.floor(msg.packetBytes as number)) : WIRE_MAX_PACKET_BYTES;
    const allowed =
      wasmExports !== null && typeof wasmExports.pm_net_dcsctp_can_send === "function"
        ? wasmExports.pm_net_dcsctp_can_send(buffered, bdp, pkt) === 1
        : buffered + pkt <= Math.max(16384, Math.min(65536, Math.floor(bdp / 2)));
    self.postMessage({ type: "pm_tx_gate_result", allowed });
    return;
  }

  if (msg.type === "pm_weibull_probe") {
    const age = Number.isFinite(msg.sessionAgeSecs) ? Math.max(0, Math.floor(msg.sessionAgeSecs as number)) : 10;
    const nextSecs =
      wasmExports !== null && typeof wasmExports.pm_net_weibull_probe_secs === "function"
        ? Number(wasmExports.pm_net_weibull_probe_secs(BigInt(age))) >>> 0
        : 15;
    self.postMessage({ type: "pm_weibull_probe_result", nextProbeSecs: nextSecs });
    return;
  }

  if (msg.type === "pm_rx_wire_frame" && msg.frame !== undefined) {
    if (msg.frame.byteLength >= 32 && msg.frame.byteLength <= WIRE_MAX_PACKET_BYTES) {
      rxFrames += 1;
      self.postMessage({ type: "pm_rx_wire_accepted", totalRxFrames: rxFrames });
    }
  }
};