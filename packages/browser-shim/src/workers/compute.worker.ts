import { OpfsSyncHandleBridge } from "../opfs_sync_handle_bridge.js";
import {
  attachExistingSab,
  CTRL_WORD_COMPUTE_QUANTUM_US,
  type SabBootstrapHandle,
  waitFreePublishWritePlane,
} from "../sab_bootstrap_fallback.js";
import { instantiatePlanetaryWasm } from "../wasm_shared_loader.js";
import { WebGpuDeviceBridge, type WebGpuBootSnapshot } from "../webgpu_device_bridge.js";
import type { WorkerInitPayload } from "../worker_pool_spawner.js";

interface ComputeWasmExports {
  pm_compute_init(baseQuantumUs: number, vramBudgetBytes: number): number;
  pm_compute_step_thermal(sabPtr: number, sabLen: number, obsUs: number, baseUs: number): number;
  pm_compute_select_gemm_kernel(m: number, n: number, k: number, outlier: number, strict: number): number;
  pm_compute_eval_vram_watermark(usedBytes: number, budgetBytes: number): number;
}

interface ComputeCommand {
  readonly type: "pm_init" | "pm_visibility" | "pm_thermal_sample" | "pm_publish_plane" | "pm_stop";
  readonly hidden?: boolean;
  readonly observedUs?: number;
  readonly baselineUs?: number;
}

const gpuBridge = new WebGpuDeviceBridge();
const opfsBridge = new OpfsSyncHandleBridge();
let sabHandle: SabBootstrapHandle | null = null;
let gpuSnap: WebGpuBootSnapshot | null = null;
let wasmExports: ComputeWasmExports | null = null;
let isHidden = false;
let initGen = 0;

self.onmessage = (ev: MessageEvent<WorkerInitPayload | ComputeCommand>) => {
  const msg = ev.data;
  if (msg.type === "pm_init") {
    const gen = ++initGen;
    opfsBridge.close();
    gpuBridge.destroy();
    gpuSnap = null;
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
        if (res !== null && gen === initGen) {
          wasmExports = res.exports as unknown as ComputeWasmExports;
          wasmLoaded = true;
          sharedMemory = res.sharedMemory;
          abiVersion = res.abiVersion;
          sabTotalBytes = res.sabTotalBytes;
          exportFunctionCount = res.exportFunctionCount;
        }
      } catch {
        if (gen === initGen) wasmExports = null;
      }
      if (gen !== initGen) return;
      try {
        const snap = await gpuBridge.initialize("high-performance");
        if (gen !== initGen) {
          gpuBridge.destroy();
          return;
        }
        gpuSnap = snap;
      } catch {
        gpuSnap = null;
      }
      if (gen !== initGen) return;
      try {
        await opfsBridge.open();
      } catch {
        opfsBridge.close();
      }
      if (gen !== initGen) {
        opfsBridge.close();
        gpuBridge.destroy();
        return;
      }
      if (wasmExports !== null && typeof wasmExports.pm_compute_init === "function") {
        try {
          const budget = gpuSnap !== null ? Math.min(gpuSnap.maxStorageBindingBytes, 512 * 1024 * 1024) : 64 * 1024 * 1024;
          wasmExports.pm_compute_init(8000, budget);
        } catch {
          wasmExports = null;
        }
      }
      self.postMessage({
        type: "pm_compute_ready",
        wasmLoaded,
        sharedMemory,
        abiVersion,
        sabTotalBytes,
        exportFunctionCount,
        gpuAvailable: gpuSnap !== null,
        oomProbe16MiBPassed: gpuSnap?.oomProbe16MiBPassed ?? false,
        opfsOpen: opfsBridge.isOpen(),
      });
    })();
    return;
  }

  if (msg.type === "pm_visibility") {
    isHidden = msg.hidden === true;
    return;
  }

  if (msg.type === "pm_thermal_sample" && sabHandle !== null) {
    const obs = Number.isFinite(msg.observedUs) ? (msg.observedUs as number) : 2900;
    const base = Number.isFinite(msg.baselineUs) ? (msg.baselineUs as number) : 2900;
    const quantum =
      wasmExports !== null && typeof wasmExports.pm_compute_step_thermal === "function"
        ? wasmExports.pm_compute_step_thermal(0, 0, obs, base)
        : isHidden
          ? 2000
          : 8000;
    if (sabHandle.mode === "shared_array_buffer") {
      Atomics.store(sabHandle.ctrlI32, CTRL_WORD_COMPUTE_QUANTUM_US, quantum | 0);
    } else {
      sabHandle.ctrlI32[CTRL_WORD_COMPUTE_QUANTUM_US] = quantum | 0;
    }
    return;
  }

  if (msg.type === "pm_publish_plane" && sabHandle !== null) {
    const next = waitFreePublishWritePlane(sabHandle);
    self.postMessage({ type: "pm_plane_published", epochSeq: next.epochSeq, readyPlane: next.readyPlane });
    return;
  }

  if (msg.type === "pm_stop") {
    initGen += 1;
    opfsBridge.close();
    gpuBridge.destroy();
    gpuSnap = null;
    wasmExports = null;
  }
};