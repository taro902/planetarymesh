export const OBSERVER_CHANNEL_NAME = "planetarymesh_observer_channel";

export interface ObserverTelemetrySnapshot {
  readonly epochSeq: number;
  readonly frameSeq: number;
  readonly visibleNodes: number;
  readonly visibleArcs: number;
  readonly gpuPassTotalUs: number;
  readonly defconLevel: number;
  readonly activeTier: number;
  readonly activeTabsCount: number;
}

interface ChannelEnvelope {
  readonly kind: "telemetry_snapshot" | "tab_heartbeat";
  readonly tabId: string;
  readonly timestampMs: number;
  readonly payload?: ObserverTelemetrySnapshot;
}

export class ObserverReadonlyChannel {
  private readonly tabId: string;
  private readonly channel: BroadcastChannel | null;
  private readonly peersSeenMs = new Map<string, number>();
  private latestSnapshot: ObserverTelemetrySnapshot | null = null;
  private readonly snapshotListeners: Array<(snap: ObserverTelemetrySnapshot) => void> = [];
  private closed = false;

  public constructor(tabId: string) {
    this.tabId = tabId;
    this.peersSeenMs.set(tabId, Date.now());
    this.channel =
      typeof BroadcastChannel === "function" ? new BroadcastChannel(OBSERVER_CHANNEL_NAME) : null;
    if (this.channel !== null) {
      this.channel.onmessage = (ev: MessageEvent<unknown>) => {
        this.handleMessage(ev.data);
      };
    }
  }

  public publishTelemetry(snapshot: ObserverTelemetrySnapshot): void {
    this.latestSnapshot = snapshot;
    if (this.channel === null || this.closed) {
      return;
    }
    const env: ChannelEnvelope = {
      kind: "telemetry_snapshot",
      tabId: this.tabId,
      timestampMs: Date.now(),
      payload: snapshot,
    };
    this.channel.postMessage(env);
  }

  public sendTabHeartbeat(): void {
    const now = Date.now();
    this.peersSeenMs.set(this.tabId, now);
    this.pruneStaleTabs(now);
    if (this.channel === null || this.closed) {
      return;
    }
    const env: ChannelEnvelope = {
      kind: "tab_heartbeat",
      tabId: this.tabId,
      timestampMs: now,
    };
    this.channel.postMessage(env);
  }

  public getActiveTabsCount(): number {
    this.pruneStaleTabs(Date.now());
    return Math.max(1, this.peersSeenMs.size);
  }

  public getLatestSnapshot(): ObserverTelemetrySnapshot | null {
    return this.latestSnapshot;
  }

  public onSnapshot(listener: (snap: ObserverTelemetrySnapshot) => void): () => void {
    this.snapshotListeners.push(listener);
    return () => {
      const idx = this.snapshotListeners.indexOf(listener);
      if (idx >= 0) {
        this.snapshotListeners.splice(idx, 1);
      }
    };
  }

  public close(): void {
    this.closed = true;
    if (this.channel !== null) {
      this.channel.onmessage = null;
      this.channel.close();
    }
    this.snapshotListeners.length = 0;
  }

  private handleMessage(raw: unknown): void {
    if (typeof raw !== "object" || raw === null) {
      return;
    }
    const msg = raw as Partial<ChannelEnvelope>;
    if (typeof msg.tabId !== "string" || typeof msg.timestampMs !== "number" || !Number.isFinite(msg.timestampMs)) {
      return;
    }
    const now = Date.now();
    this.peersSeenMs.set(msg.tabId, Math.min(now, msg.timestampMs));
    this.pruneStaleTabs(now);
    if (msg.kind === "telemetry_snapshot" && typeof msg.payload === "object" && msg.payload !== null) {
      this.latestSnapshot = msg.payload;
      for (const fn of [...this.snapshotListeners]) {
        fn(msg.payload);
      }
    }
  }

  private pruneStaleTabs(nowMs: number): void {
    for (const [id, lastMs] of this.peersSeenMs.entries()) {
      if (id !== this.tabId && nowMs - lastMs > 15000) {
        this.peersSeenMs.delete(id);
      }
    }
  }
}