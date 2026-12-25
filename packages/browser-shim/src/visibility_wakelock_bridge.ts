interface WakeLockSentinelLike {
  readonly released: boolean;
  release(): Promise<void>;
  addEventListener?(type: "release", listener: () => void): void;
}

interface NavigatorWakeLockLike {
  request(type: "screen"): Promise<WakeLockSentinelLike>;
}

export interface VisibilityWakeState {
  readonly hidden: boolean;
  readonly wakeLockActive: boolean;
  readonly vizBudgetUs: number;
}

export class VisibilityWakeLockBridge {
  private hidden = false;
  private sentinel: WakeLockSentinelLike | null = null;
  private readonly listeners: Array<(state: VisibilityWakeState) => void> = [];
  private boundHandler: (() => void) | null = null;
  private lockGen = 0;

  public constructor() {
    if (typeof document !== "undefined") {
      this.hidden = document.visibilityState === "hidden";
    }
  }

  public getState(): VisibilityWakeState {
    return {
      hidden: this.hidden,
      wakeLockActive: this.sentinel !== null && !this.sentinel.released,
      vizBudgetUs: this.hidden ? 0 : 300,
    };
  }

  public subscribe(listener: (state: VisibilityWakeState) => void): () => void {
    this.listeners.push(listener);
    return () => {
      const idx = this.listeners.indexOf(listener);
      if (idx >= 0) {
        this.listeners.splice(idx, 1);
      }
    };
  }

  public start(): void {
    if (typeof document !== "undefined" && this.boundHandler === null) {
      this.boundHandler = () => {
        this.hidden = document.visibilityState === "hidden";
        if (this.hidden) {
          void this.releaseWakeLock();
        } else {
          void this.acquireWakeLock();
        }
        this.notify();
      };
      document.addEventListener("visibilitychange", this.boundHandler);
    }
    if (!this.hidden) {
      void this.acquireWakeLock();
    }
  }

  public stop(): void {
    this.lockGen += 1;
    if (typeof document !== "undefined" && this.boundHandler !== null) {
      document.removeEventListener("visibilitychange", this.boundHandler);
      this.boundHandler = null;
    }
    void this.releaseWakeLock();
  }

  public async acquireWakeLock(): Promise<boolean> {
    if (this.hidden || typeof navigator === "undefined") {
      return false;
    }
    const nav = navigator as unknown as { wakeLock?: NavigatorWakeLockLike };
    if (typeof nav.wakeLock?.request !== "function") {
      return false;
    }
    const gen = ++this.lockGen;
    try {
      const s = await nav.wakeLock.request("screen");
      if (
        gen !== this.lockGen ||
        this.hidden ||
        (typeof document !== "undefined" && this.boundHandler === null)
      ) {
        void s.release().catch(() => undefined);
        return false;
      }
      if (this.sentinel !== null && this.sentinel !== s && !this.sentinel.released) {
        void this.sentinel.release().catch(() => undefined);
      }
      this.sentinel = s;
      s.addEventListener?.("release", () => {
        if (this.sentinel === s) {
          this.sentinel = null;
          this.notify();
        }
      });
      this.notify();
      return true;
    } catch {
      return false;
    }
  }

  public async releaseWakeLock(): Promise<void> {
    if (this.sentinel !== null && !this.sentinel.released) {
      const s = this.sentinel;
      this.sentinel = null;
      try {
        await s.release();
      } catch {
        return;
      }
    }
  }

  private notify(): void {
    const snap = this.getState();
    for (const fn of [...this.listeners]) {
      fn(snap);
    }
  }
}