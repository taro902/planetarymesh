import { SabExtTelemetryBridge } from "./sab_ext_telemetry_reader.js";

export const WIRE_KIND_MIGRATION_0RTT = 15;
export const MIGRATION_TOKEN_BYTES = 96;

export interface PathMetrics {
  readonly pathId: number;
  readonly rttUs: number;
  readonly owdUs: number;
  readonly cwndBytes: number;
}

export interface OliaWasmSelector {
  pm_net_olia_select_path(rtt0Us: number, owd0Us: number, rtt1Us: number, owd1Us: number): number;
}

export class Migration0RttTransportBridge {
  private epoch: bigint;
  private counter: bigint;
  private readonly sessionId: Uint8Array<ArrayBuffer>;
  private readonly telemetry: SabExtTelemetryBridge | null;

  public constructor(
    sessionIdBytes: Uint8Array,
    initialEpoch: bigint,
    telemetry: SabExtTelemetryBridge | null
  ) {
    if (sessionIdBytes.byteLength !== 32) {
      throw new RangeError("sessionId must be 32 bytes");
    }
    this.sessionId = new Uint8Array(new ArrayBuffer(32));
    this.sessionId.set(sessionIdBytes);
    this.epoch = initialEpoch;
    this.counter = 0n;
    this.telemetry = telemetry;
  }

  public advanceEpoch(nextEpoch: bigint): void {
    if (nextEpoch > this.epoch) {
      this.epoch = nextEpoch;
    }
  }

  public buildUnsignedMigrationFrame(endpointHash: Uint8Array, authTag16: Uint8Array): Uint8Array<ArrayBuffer> {
    if (endpointHash.byteLength !== 32 || authTag16.byteLength !== 16) {
      throw new RangeError("Invalid endpointHash or authTag16 length");
    }
    this.counter += 1n;
    const out = new Uint8Array(new ArrayBuffer(MIGRATION_TOKEN_BYTES));
    const dv = new DataView(out.buffer);
    out.set(this.sessionId, 0);
    dv.setBigUint64(32, this.epoch, true);
    dv.setBigUint64(40, this.counter, true);
    out.set(endpointHash, 48);
    out.set(authTag16, 80);
    return out;
  }

  public selectActivePath(selector: OliaWasmSelector, webrtc: PathMetrics, webtransport: PathMetrics): number {
    const chosen = selector.pm_net_olia_select_path(
      webrtc.rttUs >>> 0,
      webrtc.owdUs >>> 0,
      webtransport.rttUs >>> 0,
      webtransport.owdUs >>> 0
    );
    const active = chosen === 1 ? webtransport : webrtc;
    if (this.telemetry !== null) {
      this.telemetry.recordOliaPath(active.pathId, active.cwndBytes);
    }
    return active.pathId;
  }
}