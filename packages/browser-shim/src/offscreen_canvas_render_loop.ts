import {
  CTRL_WORD_HIST_ACTIVE_SLOT,
  CTRL_WORD_HIST_READY_SEQ,
  type SabBootstrapHandle,
  waitFreeAcquireReadPlane,
} from "./sab_bootstrap_fallback.js";
import type { AdaptiveSurfaceDimensions, WebGpuAdaptiveContext } from "./webgpu_adaptive_context.js";

export const VIZ_FRAME_BUDGET_US = 300;
export const VIZ_STAGE_BUDGETS_US: readonly number[] = [10, 22, 48, 52, 78, 72, 18];

export interface RenderFrameTelemetry {
  readonly frameSeq: number;
  readonly epochSeq: number;
  readonly readPlane: number;
  readonly swappedPlane: boolean;
  readonly gpuTimeUs: number;
  readonly budgetUs: number;
  readonly surface: AdaptiveSurfaceDimensions;
  readonly lodLevel: number;
  readonly histogramSlot: number;
}

export type FramePassExecutor = (
  readPlane: number,
  surface: AdaptiveSurfaceDimensions,
  lodLevel: number,
  histogramSlot: number,
) => number;

export class OffscreenCanvasRenderLoop {
  private readonly sab: SabBootstrapHandle;
  private readonly adaptiveCtx: WebGpuAdaptiveContext;
  private readonly executePasses: FramePassExecutor;
  private running = false;
  private hidden = false;
  private cssWidth = 1280;
  private cssHeight = 720;
  private nativeDpr = 1.0;
  private scaleQ12 = 4096;
  private lodLevel = 0;
  private frameSeq = 0;
  private overBudgetStreak = 0;
  private underBudgetStreak = 0;
  private lastGpuUs = 240;
  private rafHandle: number | null = null;
  private timeoutHandle: ReturnType<typeof setTimeout> | null = null;
  private onTelemetry: ((t: RenderFrameTelemetry) => void) | null = null;

  public constructor(
    sab: SabBootstrapHandle,
    adaptiveCtx: WebGpuAdaptiveContext,
    executePasses: FramePassExecutor,
  ) {
    this.sab = sab;
    this.adaptiveCtx = adaptiveCtx;
    this.executePasses = executePasses;
  }

  public setTelemetryCallback(cb: (t: RenderFrameTelemetry) => void): void {
    this.onTelemetry = cb;
  }

  public setVisibilityHidden(hidden: boolean): void {
    this.hidden = hidden;
  }

  public setViewport(cssWidth: number, cssHeight: number, nativeDpr: number): void {
    this.cssWidth = cssWidth;
    this.cssHeight = cssHeight;
    this.nativeDpr = nativeDpr;
  }

  public start(): void {
    if (this.running) {
      return;
    }
    this.running = true;
    this.scheduleNextTick();
  }

  public stop(): void {
    this.running = false;
    if (this.rafHandle !== null && typeof cancelAnimationFrame === "function") {
      cancelAnimationFrame(this.rafHandle);
      this.rafHandle = null;
    }
    if (this.timeoutHandle !== null) {
      clearTimeout(this.timeoutHandle);
      this.timeoutHandle = null;
    }
  }

  public tickOnce(): RenderFrameTelemetry | null {
    if (this.hidden) {
      return null;
    }

    const acquired = waitFreeAcquireReadPlane(this.sab);
    const surface = this.adaptiveCtx.applyAdaptiveResize(
      this.cssWidth,
      this.cssHeight,
      this.nativeDpr,
      this.scaleQ12,
    );
    const histSlot = this.frameSeq & 1;
    this.frameSeq = (this.frameSeq + 1) >>> 0;

    if (this.sab.mode === "shared_array_buffer") {
      Atomics.store(this.sab.ctrlI32, CTRL_WORD_HIST_ACTIVE_SLOT, histSlot);
    } else {
      this.sab.ctrlI32[CTRL_WORD_HIST_ACTIVE_SLOT] = histSlot;
    }

    const rawGpuUs = this.executePasses(acquired.readPlane, surface, this.lodLevel, histSlot);
    const gpuUs = Number.isFinite(rawGpuUs) && rawGpuUs >= 0 ? rawGpuUs : VIZ_FRAME_BUDGET_US;
    this.lastGpuUs = gpuUs;
    this.updatePidScaleAndLod(gpuUs);

    if (this.sab.mode === "shared_array_buffer") {
      Atomics.store(this.sab.ctrlI32, CTRL_WORD_HIST_READY_SEQ, this.frameSeq | 0);
    } else {
      this.sab.ctrlI32[CTRL_WORD_HIST_READY_SEQ] = this.frameSeq | 0;
    }

    const telemetry: RenderFrameTelemetry = {
      frameSeq: this.frameSeq,
      epochSeq: acquired.epochSeq,
      readPlane: acquired.readPlane,
      swappedPlane: acquired.swapped,
      gpuTimeUs: gpuUs,
      budgetUs: VIZ_FRAME_BUDGET_US,
      surface,
      lodLevel: this.lodLevel,
      histogramSlot: histSlot,
    };
    if (this.onTelemetry !== null) {
      this.onTelemetry(telemetry);
    }
    return telemetry;
  }

  private updatePidScaleAndLod(measuredUs: number): void {
    const err = VIZ_FRAME_BUDGET_US * 0.92 - measuredUs;
    const nextScale = Math.round(this.scaleQ12 + err * 3.2);
    this.scaleQ12 = Math.min(4096, Math.max(1024, nextScale));

    if (measuredUs > VIZ_FRAME_BUDGET_US) {
      this.overBudgetStreak += 1;
      this.underBudgetStreak = 0;
      if (this.overBudgetStreak >= 3 && this.lodLevel < 3) {
        this.lodLevel += 1;
        this.overBudgetStreak = 0;
      }
    } else if (measuredUs < 220) {
      this.underBudgetStreak += 1;
      this.overBudgetStreak = 0;
      if (this.underBudgetStreak >= 15 && this.lodLevel > 0) {
        this.lodLevel -= 1;
        this.underBudgetStreak = 0;
      }
    } else {
      this.overBudgetStreak = 0;
      this.underBudgetStreak = 0;
    }
  }

  private scheduleNextTick(): void {
    if (!this.running) {
      return;
    }
    const step = (): void => {
      this.rafHandle = null;
      this.timeoutHandle = null;
      if (!this.running) return;
      this.tickOnce();
      this.scheduleNextTick();
    };
    if (typeof requestAnimationFrame === "function") {
      this.rafHandle = requestAnimationFrame(step);
    } else {
      this.timeoutHandle = setTimeout(step, 16);
    }
  }

  public getLastGpuTimeUs(): number {
    return this.lastGpuUs;
  }
}