import type { GpuDeviceLike } from "./webgpu_device_bridge.js";

export const MAX_ADAPTIVE_HEIGHT_PX = 1080;
export const MAX_ADAPTIVE_DPR = 1.5;

export interface GpuCanvasContextLike {
  configure(config: {
    device: GpuDeviceLike;
    format: string;
    alphaMode: "premultiplied" | "opaque";
  }): void;
  getCurrentTexture(): { createView(): unknown };
}

export interface AdaptiveSurfaceDimensions {
  readonly widthPx: number;
  readonly heightPx: number;
  readonly effectiveDpr: number;
  readonly scaleQ12: number;
}

export function computeClampedSurfaceDimensions(
  cssWidthPx: number,
  cssHeightPx: number,
  nativeDpr: number,
  pidScaleQ12: number,
): AdaptiveSurfaceDimensions {
  const safeW = Number.isFinite(cssWidthPx) && cssWidthPx > 0 ? cssWidthPx : 1280;
  const safeH = Number.isFinite(cssHeightPx) && cssHeightPx > 0 ? cssHeightPx : 720;
  const safeDpr = Number.isFinite(nativeDpr) ? nativeDpr : 1.0;
  const safeQ12 = Number.isFinite(pidScaleQ12) ? pidScaleQ12 : 4096;
  const effDpr = Math.min(MAX_ADAPTIVE_DPR, Math.max(1.0, safeDpr));
  const clampedScaleQ12 = Math.min(4096, Math.max(1024, safeQ12 | 0));
  const rawW = safeW * effDpr;
  const rawH = safeH * effDpr;
  const capScale = rawH > MAX_ADAPTIVE_HEIGHT_PX && rawH > 0 ? MAX_ADAPTIVE_HEIGHT_PX / rawH : 1.0;
  const finalScale = Math.min(clampedScaleQ12 / 4096, capScale);
  const widthPx = Math.max(160, Math.floor(rawW * finalScale));
  const heightPx = Math.min(MAX_ADAPTIVE_HEIGHT_PX, Math.max(90, Math.floor(rawH * finalScale)));
  return {
    widthPx,
    heightPx,
    effectiveDpr: effDpr,
    scaleQ12: Math.max(1024, Math.min(4096, Math.round(finalScale * 4096))),
  };
}

export class WebGpuAdaptiveContext {
  private readonly canvas: OffscreenCanvas;
  private readonly context: GpuCanvasContextLike;
  private readonly format: string;
  private currentWidth = 0;
  private currentHeight = 0;

  public constructor(canvas: OffscreenCanvas, device: GpuDeviceLike, preferredFormat = "bgra8unorm") {
    this.canvas = canvas;
    const rawCtx = canvas.getContext("webgpu") as unknown as GpuCanvasContextLike | null;
    if (rawCtx === null) {
      throw new Error("OffscreenCanvas webgpu context unavailable");
    }
    this.context = rawCtx;
    this.format = preferredFormat;
    this.context.configure({
      device,
      format: this.format,
      alphaMode: "premultiplied",
    });
  }

  public getFormat(): string {
    return this.format;
  }

  public getContext(): GpuCanvasContextLike {
    return this.context;
  }

  public applyAdaptiveResize(
    cssWidthPx: number,
    cssHeightPx: number,
    nativeDpr: number,
    pidScaleQ12: number,
  ): AdaptiveSurfaceDimensions {
    const dims = computeClampedSurfaceDimensions(cssWidthPx, cssHeightPx, nativeDpr, pidScaleQ12);
    if (dims.widthPx !== this.currentWidth || dims.heightPx !== this.currentHeight) {
      this.canvas.width = dims.widthPx;
      this.canvas.height = dims.heightPx;
      this.currentWidth = dims.widthPx;
      this.currentHeight = dims.heightPx;
    }
    return dims;
  }
}