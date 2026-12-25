export const DCSCTP_MAX_BUFFER_BYTES = 65536;
export const DCSCTP_LOW_THRESHOLD_BYTES = 16384;
export const WIRE_MAX_PACKET_BYTES = 1152;

export interface UnreliableChannelStats {
  readonly packetsSent: number;
  readonly packetsReceived: number;
  readonly backpressurePauses: number;
  readonly effectiveCapBytes: number;
  readonly bufferedAmount: number;
}

export class WebRtcUnreliableChannel {
  private readonly dc: RTCDataChannel;
  private effectiveCapBytes = DCSCTP_MAX_BUFFER_BYTES;
  private pausedForDrain = false;
  private packetsSent = 0;
  private packetsReceived = 0;
  private backpressurePauses = 0;
  private onPacketCb: ((packet: Uint8Array) => void) | null = null;
  private onDrainCb: (() => void) | null = null;

  public constructor(dc: RTCDataChannel) {
    this.dc = dc;
    this.dc.binaryType = "arraybuffer";
    this.dc.bufferedAmountLowThreshold = DCSCTP_LOW_THRESHOLD_BYTES;

    this.dc.onmessage = (ev: MessageEvent<unknown>) => {
      if (ev.data instanceof ArrayBuffer) {
        const bytes = new Uint8Array(ev.data);
        if (bytes.byteLength <= WIRE_MAX_PACKET_BYTES) {
          this.packetsReceived += 1;
          if (this.onPacketCb !== null) {
            this.onPacketCb(bytes);
          }
        }
      }
    };

    this.dc.onbufferedamountlow = () => {
      if (this.dc.bufferedAmount <= DCSCTP_LOW_THRESHOLD_BYTES) {
        this.pausedForDrain = false;
        if (this.onDrainCb !== null) {
          this.onDrainCb();
        }
      }
    };
  }

  public static createOnPeerConnection(pc: RTCPeerConnection, label = "pm_unreliable_fec"): WebRtcUnreliableChannel {
    const dc = pc.createDataChannel(label, {
      ordered: false,
      maxRetransmits: 0,
    });
    return new WebRtcUnreliableChannel(dc);
  }

  public updateBdpBytes(bdpBytes: number): void {
    const safeBdp = Number.isFinite(bdpBytes) ? Math.max(0, bdpBytes) : 0;
    const halfBdp = Math.floor(safeBdp / 2);
    const capped = Math.min(DCSCTP_MAX_BUFFER_BYTES, halfBdp);
    this.effectiveCapBytes = Math.max(DCSCTP_LOW_THRESHOLD_BYTES, capped);
    this.dc.bufferedAmountLowThreshold = Math.min(DCSCTP_LOW_THRESHOLD_BYTES, this.effectiveCapBytes);
  }

  public onPacket(cb: (packet: Uint8Array) => void): void {
    this.onPacketCb = cb;
  }

  public onDrainReady(cb: () => void): void {
    this.onDrainCb = cb;
  }

  public trySendPacket(packet: Uint8Array): boolean {
    if (this.dc.readyState !== "open") {
      return false;
    }
    if (packet.byteLength === 0 || packet.byteLength > WIRE_MAX_PACKET_BYTES) {
      throw new RangeError(`Packet size ${packet.byteLength} exceeds 1152-byte wire MTU`);
    }
    if (this.pausedForDrain) {
      if (this.dc.bufferedAmount <= DCSCTP_LOW_THRESHOLD_BYTES) {
        this.pausedForDrain = false;
      } else {
        return false;
      }
    }
    if (this.dc.bufferedAmount + packet.byteLength > this.effectiveCapBytes) {
      this.pausedForDrain = true;
      this.backpressurePauses += 1;
      return false;
    }
    const copy = new Uint8Array(packet.byteLength);
    copy.set(packet);
    this.dc.send(copy);
    this.packetsSent += 1;
    return true;
  }

  public getStats(): UnreliableChannelStats {
    return {
      packetsSent: this.packetsSent,
      packetsReceived: this.packetsReceived,
      backpressurePauses: this.backpressurePauses,
      effectiveCapBytes: this.effectiveCapBytes,
      bufferedAmount: this.dc.bufferedAmount,
    };
  }

  public close(): void {
    this.dc.onmessage = null;
    this.dc.onbufferedamountlow = null;
    this.onPacketCb = null;
    this.onDrainCb = null;
    this.dc.close();
  }
}