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
  readonly type: "pm_init" | "pm_visibility" | "pm_thermal_sample" | "pm_publish_plane";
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

self.onmessage = (ev: MessageEvent<WorkerInitPayload | ComputeCommand>) => {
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
          wasmExports = res.exports as unknown as ComputeWasmExports;
          wasmLoaded = true;
          sharedMemory = res.sharedMemory;
          abiVersion = res.abiVersion;
          sabTotalBytes = res.sabTotalBytes;
          exportFunctionCount = res.exportFunctionCount;
        }
      } catch {
        wasmExports = null;
      }
      try {
        gpuSnap = await gpuBridge.initialize("high-performance");
      } catch {
        gpuSnap = null;
      }
      try {
        await opfsBridge.open();
      } catch {
        opfsBridge.close();
      }
      if (wasmExports !== null && typeof wasmExports.pm_compute_init === "function") {
        const budget = gpuSnap !== null ? Math.min(gpuSnap.maxStorageBindingBytes, 512 * 1024 * 1024) : 64 * 1024 * 1024;
        wasmExports.pm_compute_init(8000, budget);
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
    const obs = msg.observedUs ?? 2900;
    const base = msg.baselineUs ?? 2900;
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
  }
};