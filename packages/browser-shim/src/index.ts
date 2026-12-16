import { LeaderWebLockElection, type LeaseElectionState } from "./leader_weblock_election";
import { ObserverReadonlyChannel, type ObserverTelemetrySnapshot } from "./observer_readonly_channel";
import {
  bootstrapSabMemory,
  type SabBootstrapHandle,
  validateSabControlWords,
} from "./sab_bootstrap_fallback";
import { VisibilityWakeLockBridge } from "./visibility_wakelock_bridge";
import {
  generateNonExtractableIdentity,
  type NonExtractableIdentity,
} from "./webcrypto_non_extractable";
import {
  type BootstrapClientConfig,
  WebTransportBootstrapClient,
} from "./webtransport_bootstrap_client";
import { type WorkerBootstrapUrls, WorkerPoolSpawner } from "./worker_pool_spawner";

export * from "./leader_weblock_election";
export * from "./observer_readonly_channel";
export * from "./offscreen_canvas_render_loop";
export * from "./opfs_sync_handle_bridge";
export * from "./sab_bootstrap_fallback";
export * from "./visibility_wakelock_bridge";
export * from "./webcrypto_non_extractable";
export * from "./webgpu_adaptive_context";
export * from "./webgpu_device_bridge";
export * from "./webrtc_unreliable_channel";
export * from "./webtransport_bootstrap_client";
export * from "./worker_pool_spawner";
export * from "./migration_0rtt_transport_bridge";
export * from "./sab_ext_telemetry_reader";
export * from "./wgsl_jit_pipeline_cache";

export interface PlanetaryMeshBootConfig {
  readonly workers: WorkerBootstrapUrls;
  readonly bootstrap: BootstrapClientConfig;
  readonly canvas?: HTMLCanvasElement;
  readonly forceSabFallback?: boolean;
}

export class PlanetaryMeshBrowserRuntime {
  private readonly tabId: string;
  private readonly election: LeaderWebLockElection;
  private readonly observerChannel: ObserverReadonlyChannel;
  private readonly visibility: VisibilityWakeLockBridge;
  private readonly pool: WorkerPoolSpawner;
  private readonly transport: WebTransportBootstrapClient;
  private sab: SabBootstrapHandle | null = null;
  private identity: NonExtractableIdentity | null = null;
  private heartbeatTimer: ReturnType<typeof setInterval> | null = null;

  public constructor(cfg: PlanetaryMeshBootConfig) {
    this.tabId = `tab_${Math.random().toString(36).slice(2)}_${Date.now().toString(36)}`;
    this.election = new LeaderWebLockElection();
    this.observerChannel = new ObserverReadonlyChannel(this.tabId);
    this.visibility = new VisibilityWakeLockBridge();
    this.pool = new WorkerPoolSpawner();
    this.transport = new WebTransportBootstrapClient(cfg.bootstrap);
    void cfg;
  }

  public async start(cfg: PlanetaryMeshBootConfig): Promise<LeaseElectionState> {
    this.identity = await generateNonExtractableIdentity();
    this.sab = bootstrapSabMemory(cfg.forceSabFallback === true);
    if (!validateSabControlWords(this.sab.ctrlI32, this.sab.mode === "shared_array_buffer")) {
      throw new Error("SAB control page failed invariant validation");
    }

    this.visibility.subscribe((vs) => {
      this.pool.broadcastVisibility(vs.hidden);
    });
    this.visibility.start();

    this.heartbeatTimer = setInterval(() => {
      this.observerChannel.sendTabHeartbeat();
    }, 5000);

    const leaseState = await this.election.elect();
    if (leaseState.role === "primary_leader") {
      const offscreen =
        cfg.canvas !== undefined && typeof cfg.canvas.transferControlToOffscreen === "function"
          ? cfg.canvas.transferControlToOffscreen()
          : undefined;
      this.pool.spawnAll(cfg.workers, this.sab, offscreen);
      await this.transport.connect();
    }
    return leaseState;
  }

  public getSabHandle(): SabBootstrapHandle | null {
    return this.sab;
  }

  public getIdentity(): NonExtractableIdentity | null {
    return this.identity;
  }

  public onObserverTelemetry(cb: (snap: ObserverTelemetrySnapshot) => void): () => void {
    return this.observerChannel.onSnapshot(cb);
  }

  public stop(): void {
    if (this.heartbeatTimer !== null) {
      clearInterval(this.heartbeatTimer);
      this.heartbeatTimer = null;
    }
    this.visibility.stop();
    this.pool.terminateAll();
    this.transport.close();
    this.observerChannel.close();
    this.election.release();
  }
}