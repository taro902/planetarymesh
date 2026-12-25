import { OffscreenCanvasRenderLoop } from "../offscreen_canvas_render_loop.js";
import {
  attachExistingSab,
  CTRL_WORD_PLANE_STATE,
  decodePlaneStateWord,
  type SabBootstrapHandle,
} from "../sab_bootstrap_fallback.js";
import { WebGpuAdaptiveContext } from "../webgpu_adaptive_context.js";
import { WebGpuDeviceBridge } from "../webgpu_device_bridge.js";
import type { WorkerInitPayload } from "../worker_pool_spawner.js";

interface RenderCommand {
  readonly type: "pm_init" | "pm_visibility" | "pm_resize" | "pm_stop";
  readonly hidden?: boolean;
  readonly cssWidth?: number;
  readonly cssHeight?: number;
  readonly nativeDpr?: number;
}

const gpuBridge = new WebGpuDeviceBridge();
let sabHandle: SabBootstrapHandle | null = null;
let renderLoop: OffscreenCanvasRenderLoop | null = null;
let unsubLost: (() => void) | null = null;
let initGen = 0;

function readHeartbeatWord(handle: SabBootstrapHandle): number {
  const raw =
    handle.mode === "shared_array_buffer"
      ? Atomics.load(handle.ctrlI32, CTRL_WORD_PLANE_STATE)
      : (handle.ctrlI32[CTRL_WORD_PLANE_STATE] ?? 0);
  return raw >>> 0;
}

function cleanupActive(): void {
  if (unsubLost !== null) {
    unsubLost();
    unsubLost = null;
  }
  if (renderLoop !== null) {
    renderLoop.stop();
    renderLoop = null;
  }
  gpuBridge.destroy();
}

self.onmessage = (ev: MessageEvent<WorkerInitPayload | RenderCommand>) => {
  const msg = ev.data;
  if (msg.type === "pm_init") {
    const gen = ++initGen;
    cleanupActive();
    const init = msg as WorkerInitPayload;
    sabHandle = attachExistingSab(init.sab);
    void (async () => {
      if (init.canvas === undefined) {
        self.postMessage({
          type: "pm_render_ready",
          headless: true,
          backendMode: "fallback_headless",
          planeEpoch: decodePlaneStateWord(readHeartbeatWord(sabHandle as SabBootstrapHandle)).epochSeq,
        });
        return;
      }
      try {
        const snap = await gpuBridge.initialize("low-power");
        if (gen !== initGen) {
          gpuBridge.destroy();
          return;
        }
        if (unsubLost !== null) {
          unsubLost();
        }
        unsubLost = gpuBridge.onDeviceLost((reason) => {
          if (renderLoop !== null) {
            renderLoop.stop();
            renderLoop = null;
          }
          self.postMessage({
            type: "pm_render_fallback",
            backendMode: "fallback_headless",
            reason,
          });
        });
        const adaptiveCtx = new WebGpuAdaptiveContext(init.canvas, snap.device);
        const handleRef = sabHandle as SabBootstrapHandle;
        renderLoop = new OffscreenCanvasRenderLoop(
          handleRef,
          adaptiveCtx,
          () => {
            const t0 = performance.now();
            void readHeartbeatWord(handleRef);
            const elapsedUs = Math.max(0, Math.round((performance.now() - t0) * 1000));
            return elapsedUs;
          },
        );
        renderLoop.setTelemetryCallback((t) => {
          const decoded = decodePlaneStateWord(readHeartbeatWord(handleRef));
          self.postMessage({
            type: "pm_render_telemetry",
            backendMode: "webgpu_active",
            telemetry: t,
            planeRead: decoded.readPlane,
            planeReady: decoded.readyPlane,
            planeWrite: decoded.writePlane,
            planeEpoch: decoded.epochSeq,
          });
        });
        renderLoop.start();
        self.postMessage({
          type: "pm_render_ready",
          headless: false,
          backendMode: "webgpu_active",
          hasTimestampQuery: snap.hasTimestampQuery,
        });
      } catch {
        if (gen === initGen) {
          cleanupActive();
          self.postMessage({
            type: "pm_render_ready",
            headless: true,
            backendMode: "fallback_headless",
          });
        }
      }
    })();
    return;
  }

  if (msg.type === "pm_visibility" && renderLoop !== null) {
    renderLoop.setVisibilityHidden(msg.hidden === true);
    return;
  }

  if (msg.type === "pm_resize" && renderLoop !== null) {
    renderLoop.setViewport(
      msg.cssWidth ?? 1280,
      msg.cssHeight ?? 720,
      msg.nativeDpr ?? 1.0,
    );
    return;
  }

  if (msg.type === "pm_stop") {
    initGen += 1;
    cleanupActive();
  }
};