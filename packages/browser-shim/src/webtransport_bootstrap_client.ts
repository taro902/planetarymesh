import { WIRE_MAX_PACKET_BYTES } from "./webrtc_unreliable_channel.js";

interface WebTransportDatagramDuplex {
  readonly readable: ReadableStream<Uint8Array>;
  readonly writable: WritableStream<Uint8Array>;
}

interface WebTransportLike {
  readonly ready: Promise<void>;
  readonly closed: Promise<unknown>;
  readonly datagrams: WebTransportDatagramDuplex;
  close(): void;
}

type WebTransportCtor = new (url: string, options?: { serverCertificateHashes?: unknown[] }) => WebTransportLike;

export type BootstrapTransportMode = "webtransport_h3" | "http2_fallback";

export interface BootstrapClientConfig {
  readonly webtransportUrl: string;
  readonly http2FallbackUrl: string;
}

export class WebTransportBootstrapClient {
  private readonly cfg: BootstrapClientConfig;
  private transport: WebTransportLike | null = null;
  private writer: WritableStreamDefaultWriter<Uint8Array> | null = null;
  private mode: BootstrapTransportMode = "http2_fallback";
  private onDatagramCb: ((data: Uint8Array) => void) | null = null;
  private connectGen = 0;

  public constructor(cfg: BootstrapClientConfig) {
    this.cfg = cfg;
  }

  public getMode(): BootstrapTransportMode {
    return this.mode;
  }

  public onDatagram(cb: (data: Uint8Array) => void): void {
    this.onDatagramCb = cb;
  }

  public async connect(): Promise<BootstrapTransportMode> {
    const gen = ++this.connectGen;
    const g = globalThis as unknown as { WebTransport?: WebTransportCtor };
    if (typeof g.WebTransport === "function") {
      let wt: WebTransportLike | null = null;
      try {
        wt = new g.WebTransport(this.cfg.webtransportUrl);
        void wt.closed?.catch?.(() => undefined);
        await wt.ready;
        if (gen !== this.connectGen) {
          wt.close();
          return this.mode;
        }
        const writer = wt.datagrams.writable.getWriter();
        this.transport = wt;
        this.writer = writer;
        this.mode = "webtransport_h3";
        void this.pumpIncomingDatagrams(wt.datagrams.readable);
        return this.mode;
      } catch {
        if (wt !== null && this.transport !== wt) {
          wt.close();
        }
        if (gen !== this.connectGen) {
          return this.mode;
        }
        this.transport = null;
        this.writer = null;
      }
    }
    if (gen === this.connectGen) {
      this.mode = "http2_fallback";
    }
    return this.mode;
  }

  public async sendBeaconPacket(packet: Uint8Array): Promise<boolean> {
    if (packet.byteLength > WIRE_MAX_PACKET_BYTES) {
      throw new RangeError(`Beacon packet exceeds ${WIRE_MAX_PACKET_BYTES} bytes`);
    }
    if (this.mode === "webtransport_h3" && this.writer !== null) {
      await this.writer.write(packet);
      return true;
    }
    const copy = new Uint8Array(new ArrayBuffer(packet.byteLength));
    copy.set(packet);
    const resp = await fetch(`${this.cfg.http2FallbackUrl}/v1/signal`, {
      method: "POST",
      headers: { "Content-Type": "application/octet-stream" },
      body: copy.buffer,
    });
    return resp.ok;
  }

  public async submitAuditFallback(packet: Uint8Array): Promise<boolean> {
    if (packet.byteLength > WIRE_MAX_PACKET_BYTES) {
      throw new RangeError(`Audit packet exceeds ${WIRE_MAX_PACKET_BYTES} bytes`);
    }
    const copy = new Uint8Array(new ArrayBuffer(packet.byteLength));
    copy.set(packet);
    const resp = await fetch(`${this.cfg.http2FallbackUrl}/v1/audit`, {
      method: "POST",
      headers: { "Content-Type": "application/octet-stream" },
      body: copy.buffer,
    });
    return resp.ok;
  }

  public close(): void {
    this.connectGen += 1;
    if (this.writer !== null) {
      void this.writer.close().catch(() => undefined);
      this.writer = null;
    }
    if (this.transport !== null) {
      this.transport.close();
      this.transport = null;
    }
  }

  private async pumpIncomingDatagrams(stream: ReadableStream<Uint8Array>): Promise<void> {
    const reader = stream.getReader();
    try {
      while (true) {
        const res = await reader.read();
        if (res.done) {
          break;
        }
        if (res.value.byteLength <= WIRE_MAX_PACKET_BYTES && this.onDatagramCb !== null) {
          this.onDatagramCb(res.value);
        }
      }
    } catch {
      return;
    } finally {
      reader.releaseLock();
    }
  }
}