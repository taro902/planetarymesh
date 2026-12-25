import { LeaderWebLockElection, type LeaseElectionState } from "./leader_weblock_election.js";
import { ObserverReadonlyChannel, type ObserverTelemetrySnapshot } from "./observer_readonly_channel.js";
import {
  bootstrapSabMemory,
  type SabBootstrapHandle,
  validateSabControlWords,
} from "./sab_bootstrap_fallback.js";
import { VisibilityWakeLockBridge } from "./visibility_wakelock_bridge.js";
import {
  generateNonExtractableIdentity,
  type NonExtractableIdentity,
} from "./webcrypto_non_extractable.js";
import {
  type BootstrapClientConfig,
  WebTransportBootstrapClient,
} from "./webtransport_bootstrap_client.js";
import { type WorkerBootstrapUrls, WorkerPoolSpawner } from "./worker_pool_spawner.js";

export * from "./leader_weblock_election.js";
export * from "./observer_readonly_channel.js";
export * from "./offscreen_canvas_render_loop.js";
export * from "./opfs_sync_handle_bridge.js";
export * from "./sab_bootstrap_fallback.js";
export * from "./visibility_wakelock_bridge.js";
export * from "./wasm_shared_loader.js";
export * from "./webcrypto_non_extractable.js";
export * from "./webgpu_adaptive_context.js";
export * from "./webgpu_device_bridge.js";
export * from "./webrtc_unreliable_channel.js";
export * from "./webtransport_bootstrap_client.js";
export * from "./worker_pool_spawner.js";
export * from "./migration_0rtt_transport_bridge.js";
export * from "./sab_ext_telemetry_reader.js";
export * from "./wgsl_jit_pipeline_cache.js";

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
  private unsubVisibility: (() => void) | null = null;
  private startGen = 0;

  public constructor(cfg: PlanetaryMeshBootConfig) {
    this.tabId = `tab_${Math.random().toString(36).slice(2)}_${Date.now().toString(36)}`;
    this.election = new LeaderWebLockElection();
    this.observerChannel = new ObserverReadonlyChannel(this.tabId);
    this.visibility = new VisibilityWakeLockBridge();
    this.pool = new WorkerPoolSpawner();
    this.transport = new WebTransportBootstrapClient(cfg.bootstrap);
  }

  public async start(cfg: PlanetaryMeshBootConfig): Promise<LeaseElectionState> {
    const gen = ++this.startGen;
    this.teardownActiveRun();
    const id = await generateNonExtractableIdentity();
    if (gen !== this.startGen) return this.election.getState();
    this.identity = id;
    this.sab = bootstrapSabMemory(cfg.forceSabFallback === true);
    if (!validateSabControlWords(this.sab.ctrlI32, this.sab.mode === "shared_array_buffer")) {
      throw new Error("SAB control page failed invariant validation");
    }

    try {
      this.unsubVisibility = this.visibility.subscribe((vs) => {
        this.pool.broadcastVisibility(vs.hidden);
      });
      this.visibility.start();

      this.heartbeatTimer = setInterval(() => {
        this.observerChannel.sendTabHeartbeat();
      }, 5000);

      const leaseState = await this.election.elect();
      if (gen !== this.startGen) return this.election.getState();
      if (leaseState.role === "primary_leader") {
        const offscreen =
          cfg.canvas !== undefined && typeof cfg.canvas.transferControlToOffscreen === "function"
            ? cfg.canvas.transferControlToOffscreen()
            : undefined;
        this.pool.spawnAll(cfg.workers, this.sab, offscreen);
        await this.transport.connect();
        if (gen !== this.startGen) {
          this.transport.close();
          this.pool.terminateAll();
        }
      }
      return leaseState;
    } catch (err) {
      if (gen === this.startGen) {
        this.teardownActiveRun();
      }
      throw err;
    }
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
    this.startGen += 1;
    this.teardownActiveRun();
    this.observerChannel.close();
  }

  private teardownActiveRun(): void {
    if (this.heartbeatTimer !== null) {
      clearInterval(this.heartbeatTimer);
      this.heartbeatTimer = null;
    }
    if (this.unsubVisibility !== null) {
      this.unsubVisibility();
      this.unsubVisibility = null;
    }
    this.visibility.stop();
    this.pool.terminateAll();
    this.transport.close();
    this.election.release();
  }
}