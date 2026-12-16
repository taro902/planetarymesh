import { OffscreenCanvasRenderLoop } from "../offscreen_canvas_render_loop";
import { attachExistingSab, type SabBootstrapHandle } from "../sab_bootstrap_fallback";
import { WebGpuAdaptiveContext } from "../webgpu_adaptive_context";
import { WebGpuDeviceBridge } from "../webgpu_device_bridge";
import type { WorkerInitPayload } from "../worker_pool_spawner";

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

self.onmessage = (ev: MessageEvent<WorkerInitPayload | RenderCommand>) => {
  const msg = ev.data;
  if (msg.type === "pm_init") {
    const init = msg as WorkerInitPayload;
    sabHandle = attachExistingSab(init.sab);
    void (async () => {
      if (init.canvas === undefined) {
        self.postMessage({ type: "pm_render_ready", headless: true });
        return;
      }
      try {
        const snap = await gpuBridge.initialize("low-power");
        const adaptiveCtx = new WebGpuAdaptiveContext(init.canvas, snap.device);
        renderLoop = new OffscreenCanvasRenderLoop(
          sabHandle as SabBootstrapHandle,
          adaptiveCtx,
          (_readPlane, surface, lodLevel, _histSlot) => {
            const baseUs = 160 + Math.round((surface.widthPx * surface.heightPx) / 25000);
            return Math.max(80, baseUs - lodLevel * 28);
          },
        );
        renderLoop.setTelemetryCallback((t) => {
          self.postMessage({ type: "pm_render_telemetry", telemetry: t });
        });
        renderLoop.start();
        self.postMessage({ type: "pm_render_ready", headless: false });
      } catch {
        self.postMessage({ type: "pm_render_ready", headless: true });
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

  if (msg.type === "pm_stop" && renderLoop !== null) {
    renderLoop.stop();
    gpuBridge.destroy();
  }
};