import type { SabBootstrapHandle } from "./sab_bootstrap_fallback.js";

export type WorkerKind = "compute" | "network" | "codec_crypto" | "render";

export interface WorkerBootstrapUrls {
  readonly compute: string | URL;
  readonly network: string | URL;
  readonly codecCrypto: string | URL;
  readonly render: string | URL;
  readonly wasmUrl: string;
}

export interface WorkerInitPayload {
  readonly type: "pm_init";
  readonly role: WorkerKind;
  readonly wasmUrl: string;
  readonly wasmMemory?: WebAssembly.Memory;
  readonly sab: SharedArrayBuffer | ArrayBuffer;
  readonly sabMode: "shared_array_buffer" | "message_channel_fallback";
  readonly canvas?: OffscreenCanvas;
}

export class WorkerPoolSpawner {
  private readonly workers = new Map<WorkerKind, Worker>();

  public spawnAll(
    urls: WorkerBootstrapUrls,
    sab: SabBootstrapHandle,
    offscreenCanvas?: OffscreenCanvas,
    wasmMemory?: WebAssembly.Memory,
  ): void {
    this.terminateAll();
    try {
      this.spawnOne("compute", urls.compute, urls.wasmUrl, sab, undefined, wasmMemory);
      this.spawnOne("network", urls.network, urls.wasmUrl, sab, undefined, wasmMemory);
      this.spawnOne("codec_crypto", urls.codecCrypto, urls.wasmUrl, sab, undefined, wasmMemory);
      this.spawnOne("render", urls.render, urls.wasmUrl, sab, offscreenCanvas, wasmMemory);
    } catch (err) {
      this.terminateAll();
      throw err;
    }
  }

  public getWorker(kind: WorkerKind): Worker | undefined {
    return this.workers.get(kind);
  }

  public postToWorker(kind: WorkerKind, message: unknown, transfer?: Transferable[]): void {
    const worker = this.workers.get(kind);
    if (worker === undefined) {
      return;
    }
    if (transfer !== undefined && transfer.length > 0) {
      worker.postMessage(message, transfer);
    } else {
      worker.postMessage(message);
    }
  }

  public broadcastVisibility(hidden: boolean): void {
    const msg = { type: "pm_visibility", hidden };
    for (const worker of this.workers.values()) {
      worker.postMessage(msg);
    }
  }

  public terminateAll(): void {
    for (const worker of this.workers.values()) {
      worker.terminate();
    }
    this.workers.clear();
  }

  private spawnOne(
    role: WorkerKind,
    scriptUrl: string | URL,
    wasmUrl: string,
    sab: SabBootstrapHandle,
    canvas?: OffscreenCanvas,
    wasmMemory?: WebAssembly.Memory,
  ): void {
    const prev = this.workers.get(role);
    if (prev !== undefined) {
      prev.terminate();
      this.workers.delete(role);
    }
    const worker = new Worker(scriptUrl, { type: "module", name: `pm_${role}` });
    this.workers.set(role, worker);

    const payload: WorkerInitPayload = {
      type: "pm_init",
      role,
      wasmUrl,
      ...(wasmMemory !== undefined ? { wasmMemory } : {}),
      sab: sab.mode === "shared_array_buffer" ? sab.buffer : sab.buffer.slice(0),
      sabMode: sab.mode,
      ...(canvas !== undefined ? { canvas } : {}),
    };

    const transfers: Transferable[] = [];
    if (sab.mode !== "shared_array_buffer" && payload.sab instanceof ArrayBuffer) {
      transfers.push(payload.sab);
    }
    if (canvas !== undefined) {
      transfers.push(canvas);
    }
    worker.postMessage(payload, transfers);
  }
}