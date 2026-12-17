import type {
    GpuBufferLike,
    GpuCommandEncoderLike,
    GpuDeviceLike,
    GpuPassTimestampWrites,
    GpuQuerySetLike,
    PassTimingMicros,
} from "./webgpu_types.js";

export const PASS_COUNT = 6;
export const TIMESTAMP_QUERY_COUNT = 12;
export const READBACK_RING_SIZE = 3;
export const TARGET_BUDGET_US = 300;
export const GOVERNOR_TRIGGER_US = 285;
export const GOVERNOR_SETPOINT_US = 270;
export const GOVERNOR_RECOVERY_US = 245;
export const MIN_AGENT_COUNT = 1024;
export const MAX_AGENT_COUNT = 16384;
export const PASS_BUDGETS_US: readonly number[] = [18, 34, 68, 74, 58, 48];

const GPU_BUFFER_USAGE_QUERY_RESOLVE = 0x0200;
const GPU_BUFFER_USAGE_COPY_SRC = 0x0004;
const GPU_BUFFER_USAGE_COPY_DST = 0x0008;
const GPU_BUFFER_USAGE_MAP_READ = 0x0001;
const GPU_MAP_MODE_READ = 0x0001;

export interface GovernorSnapshot {
    readonly hardwareTimestampsActive: boolean;
    readonly agentCount: number;
    readonly totalGpuUs: number;
    readonly frameBudgetPctX10000: number;
    readonly within300UsBudget: boolean;
    readonly throttleEvents: number;
    readonly readbackFramesCompleted: number;
    readonly passes: PassTimingMicros;
}

export function clampAgentCount(value: number): number {
    if (value < MIN_AGENT_COUNT) {
        return MIN_AGENT_COUNT;
    }
    if (value > MAX_AGENT_COUNT) {
        return MAX_AGENT_COUNT;
    }
    return value;
}

export function computeNextAgentCount(
    currentAgents: number,
    totalGpuUs: number,
    integralTerm: number,
): { readonly nextAgents: number; readonly nextIntegral: number; readonly throttled: boolean } {
    if (totalGpuUs > GOVERNOR_TRIGGER_US) {
        const scaled = Math.floor((currentAgents * GOVERNOR_SETPOINT_US) / totalGpuUs);
        const clamped = clampAgentCount(scaled);
        return {
            nextAgents: clamped,
            nextIntegral: 0,
            throttled: true,
        };
    }
    if (totalGpuUs > 0 && totalGpuUs < GOVERNOR_RECOVERY_US && currentAgents < MAX_AGENT_COUNT) {
        const errorUs = GOVERNOR_SETPOINT_US - totalGpuUs;
        const nextIntegral = Math.min(integralTerm + errorUs, 4096);
        const step = Math.max(64, Math.floor(nextIntegral / 8));
        return {
            nextAgents: clampAgentCount(currentAgents + step),
            nextIntegral,
            throttled: false,
        };
    }
    return {
        nextAgents: clampAgentCount(currentAgents),
        nextIntegral: integralTerm,
        throttled: false,
    };
}

export class TimestampGovernor {
    private readonly querySet: GpuQuerySetLike | null;
    private readonly resolveBuffer: GpuBufferLike | null;
    private readonly readbackRing: readonly (GpuBufferLike | null)[];
    private readonly slotBusy: boolean[];
    private readonly slotSubmitted: boolean[];
    private readonly passUs: number[];
    private readonly hardwareEnabled: boolean;
    private frameIndex: number;
    private agentCount: number;
    private integralUs: number;
    private totalGpuUs: number;
    private throttleEvents: number;
    private readbackFramesCompleted: number;

    public constructor(device: GpuDeviceLike | null, initialAgents = MAX_AGENT_COUNT) {
        this.agentCount = clampAgentCount(initialAgents);
        this.integralUs = 0;
        this.totalGpuUs = 0;
        this.throttleEvents = 0;
        this.readbackFramesCompleted = 0;
        this.frameIndex = 0;
        this.passUs = [18, 34, 68, 74, 58, 48];
        this.slotBusy = [false, false, false];
        this.slotSubmitted = [false, false, false];

        const hasFeature =
            device !== null &&
            device.features !== undefined &&
            device.features.has("timestamp-query") &&
            device.createQuerySet !== undefined;

        if (hasFeature && device !== null && device.createQuerySet !== undefined) {
            const byteSize = TIMESTAMP_QUERY_COUNT * 8;
            this.querySet = device.createQuerySet({
                type: "timestamp",
                count: TIMESTAMP_QUERY_COUNT,
            });
            this.resolveBuffer = device.createBuffer({
                size: byteSize,
                usage: GPU_BUFFER_USAGE_QUERY_RESOLVE | GPU_BUFFER_USAGE_COPY_SRC,
            });
            const ring: GpuBufferLike[] = [];
            for (let i = 0; i < READBACK_RING_SIZE; i += 1) {
                ring.push(
                    device.createBuffer({
                        size: byteSize,
                        usage: GPU_BUFFER_USAGE_COPY_DST | GPU_BUFFER_USAGE_MAP_READ,
                    }),
                );
            }
            this.readbackRing = ring;
            this.hardwareEnabled = true;
        } else {
            this.querySet = null;
            this.resolveBuffer = null;
            this.readbackRing = [null, null, null];
            this.hardwareEnabled = false;
        }
    }

    public isHardwareEnabled(): boolean {
        return this.hardwareEnabled;
    }

    public currentAgentCount(): number {
        return this.agentCount;
    }

    public timestampWritesForPass(passIndex: number): GpuPassTimestampWrites | undefined {
        if (!this.hardwareEnabled || this.querySet === null) {
            return undefined;
        }
        if (passIndex < 0 || passIndex >= PASS_COUNT) {
            return undefined;
        }
        return {
            querySet: this.querySet,
            beginningOfPassWriteIndex: passIndex * 2,
            endOfPassWriteIndex: passIndex * 2 + 1,
        };
    }

    public encodeResolve(encoder: GpuCommandEncoderLike): number {
        const writeSlot = this.frameIndex % READBACK_RING_SIZE;
        if (
            this.hardwareEnabled &&
            this.querySet !== null &&
            this.resolveBuffer !== null &&
            encoder.resolveQuerySet !== undefined
        ) {
            const staging = this.readbackRing[writeSlot] ?? null;
            if (staging !== null && !(this.slotBusy[writeSlot] ?? false)) {
                encoder.resolveQuerySet(
                    this.querySet,
                    0,
                    TIMESTAMP_QUERY_COUNT,
                    this.resolveBuffer,
                    0,
                );
                encoder.copyBufferToBuffer(
                    this.resolveBuffer,
                    0,
                    staging,
                    0,
                    TIMESTAMP_QUERY_COUNT * 8,
                );
                this.slotSubmitted[writeSlot] = true;
            }
        }
        return writeSlot;
    }

    public scheduleReadbackNMinus2(): void {
        const currentFrame = this.frameIndex;
        this.frameIndex += 1;
        if (!this.hardwareEnabled || currentFrame < 2) {
            return;
        }
        const readSlot = (currentFrame - 2) % READBACK_RING_SIZE;
        const staging = this.readbackRing[readSlot] ?? null;
        if (
            staging === null ||
            (this.slotBusy[readSlot] ?? false) ||
            !(this.slotSubmitted[readSlot] ?? false)
        ) {
            return;
        }
        this.slotBusy[readSlot] = true;
        this.slotSubmitted[readSlot] = false;
        void staging.mapAsync(GPU_MAP_MODE_READ).then(
            () => {
                try {
                    const mapped = staging.getMappedRange(0, TIMESTAMP_QUERY_COUNT * 8);
                    const rawNs = new BigUint64Array(mapped);
                    this.ingestHardwareTimestampsNs(rawNs);
                } finally {
                    staging.unmap();
                    this.slotBusy[readSlot] = false;
                }
            },
            () => {
                this.slotBusy[readSlot] = false;
            },
        );
    }

    public ingestHardwareTimestampsNs(timestampsNs: BigUint64Array): GovernorSnapshot {
        let sumUs = 0;
        for (let p = 0; p < PASS_COUNT; p += 1) {
            const startNs = timestampsNs[p * 2] ?? 0n;
            const endNs = timestampsNs[p * 2 + 1] ?? startNs;
            const deltaNs = endNs >= startNs ? endNs - startNs : 0n;
            const us = Number(deltaNs) / 1000;
            this.passUs[p] = us;
            sumUs += us;
        }
        return this.applyControlStep(sumUs);
    }

    public ingestSyntheticPassUs(passMicros: readonly number[]): GovernorSnapshot {
        let sumUs = 0;
        for (let p = 0; p < PASS_COUNT; p += 1) {
            const v = passMicros[p] ?? 0;
            const safe = v > 0 ? v : 0;
            this.passUs[p] = safe;
            sumUs += safe;
        }
        return this.applyControlStep(sumUs);
    }

    private applyControlStep(sumUs: number): GovernorSnapshot {
        this.totalGpuUs = sumUs;
        this.readbackFramesCompleted += 1;
        const next = computeNextAgentCount(this.agentCount, sumUs, this.integralUs);
        this.agentCount = next.nextAgents;
        this.integralUs = next.nextIntegral;
        if (next.throttled) {
            this.throttleEvents += 1;
        }
        return this.snapshot();
    }

    public snapshot(): GovernorSnapshot {
        const pctX10000 = Math.round((this.totalGpuUs / 16666.6667) * 1000000);
        return {
            hardwareTimestampsActive: this.hardwareEnabled,
            agentCount: this.agentCount,
            totalGpuUs: this.totalGpuUs,
            frameBudgetPctX10000: pctX10000,
            within300UsBudget: this.totalGpuUs <= TARGET_BUDGET_US,
            throttleEvents: this.throttleEvents,
            readbackFramesCompleted: this.readbackFramesCompleted,
            passes: {
                pass1Us: this.passUs[0] ?? 0,
                pass2Us: this.passUs[1] ?? 0,
                pass3Us: this.passUs[2] ?? 0,
                pass4Us: this.passUs[3] ?? 0,
                pass5Us: this.passUs[4] ?? 0,
                pass6Us: this.passUs[5] ?? 0,
            },
        };
    }

    public destroy(): void {
        if (this.querySet !== null) {
            this.querySet.destroy();
        }
        if (this.resolveBuffer !== null) {
            this.resolveBuffer.destroy();
        }
        for (let i = 0; i < this.readbackRing.length; i += 1) {
            const b = this.readbackRing[i] ?? null;
            if (b !== null) {
                b.destroy();
            }
        }
    }
}