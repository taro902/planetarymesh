import type { FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import type { Cl13ToCl16Snapshot } from "./sab_cl13_cl16_reader.js";
import type { GovernorSnapshot } from "./timestamp_governor.js";

export const FORENSIC_SCHEMA_VERSION = "planetarymesh.fmea.forensic.v2";

export interface ForensicIncidentBundle {
    readonly schema: string;
    readonly piiFreeCertified: true;
    readonly exportedFrameSeq: number;
    readonly governor: GovernorSnapshot;
    readonly telemetry: Cl13ToCl16Snapshot;
    readonly events: readonly FlightRecorderEvent[];
    readonly fnv64Hex: string;
}

function fnv1a64Hex(input: string): string {
    let hash = 0xcbf29ce484222325n;
    const prime = 0x100000001b3n;
    const mask = 0xffffffffffffffffn;
    for (let i = 0; i < input.length; i += 1) {
        hash ^= BigInt(input.charCodeAt(i) & 0xff);
        hash = (hash * prime) & mask;
    }
    return hash.toString(16).padStart(16, "0");
}

function formatNum(v: number): string {
    if (!Number.isFinite(v)) {
        return "0";
    }
    return Number.isInteger(v) ? String(v) : v.toFixed(4);
}

function serializeEvent(ev: FlightRecorderEvent): string {
    return (
        '{"agentCount":' +
        formatNum(ev.agentCount) +
        ',"digest":["' +
        (ev.digest0 >>> 0).toString(16).padStart(8, "0") +
        '","' +
        (ev.digest1 >>> 0).toString(16).padStart(8, "0") +
        '","' +
        (ev.digest2 >>> 0).toString(16).padStart(8, "0") +
        '","' +
        (ev.digest3 >>> 0).toString(16).padStart(8, "0") +
        '"],"epoch":' +
        formatNum(ev.epoch) +
        ',"errorCode":' +
        formatNum(ev.errorCode) +
        ',"frameSeq":' +
        formatNum(ev.frameSeq) +
        ',"gpuUs":' +
        formatNum(ev.gpuUs) +
        ',"metricA":' +
        formatNum(ev.metricA) +
        ',"metricB":' +
        formatNum(ev.metricB) +
        ',"nodeSlot":' +
        formatNum(ev.nodeId) +
        ',"severity":' +
        formatNum(ev.severity) +
        ',"slotIndex":' +
        formatNum(ev.slotIndex) +
        ',"subsystem":' +
        formatNum(ev.subsystem) +
        ',"timestampUsHi":' +
        formatNum(ev.timestampUsHi) +
        ',"timestampUsLo":' +
        formatNum(ev.timestampUsLo) +
        "}"
    );
}

export function buildForensicExportJson(
    exportedFrameSeq: number,
    governor: GovernorSnapshot,
    telemetry: Cl13ToCl16Snapshot,
    events: readonly FlightRecorderEvent[],
): { readonly json: string; readonly fnv64Hex: string } {
    const eventStrings: string[] = [];
    for (let i = 0; i < events.length; i += 1) {
        const ev = events[i];
        if (ev !== undefined) {
            eventStrings.push(serializeEvent(ev));
        }
    }

    const coreBody =
        '"events":[' +
        eventStrings.join(",") +
        '],"exportedFrameSeq":' +
        formatNum(exportedFrameSeq) +
        ',"governor":{"agentCount":' +
        formatNum(governor.agentCount) +
        ',"frameBudgetPctX10000":' +
        formatNum(governor.frameBudgetPctX10000) +
        ',"hardwareTimestampsActive":' +
        String(governor.hardwareTimestampsActive) +
        ',"passes":[' +
        formatNum(governor.passes.pass1Us) +
        "," +
        formatNum(governor.passes.pass2Us) +
        "," +
        formatNum(governor.passes.pass3Us) +
        "," +
        formatNum(governor.passes.pass4Us) +
        "," +
        formatNum(governor.passes.pass5Us) +
        "," +
        formatNum(governor.passes.pass6Us) +
        '],"readbackFramesCompleted":' +
        formatNum(governor.readbackFramesCompleted) +
        ',"throttleEvents":' +
        formatNum(governor.throttleEvents) +
        ',"totalGpuUs":' +
        formatNum(governor.totalGpuUs) +
        ',"within300UsBudget":' +
        String(governor.within300UsBudget) +
        '},"piiFreeCertified":true,"schema":"' +
        FORENSIC_SCHEMA_VERSION +
        '","telemetry":{"cl13":{"abortsTriggered":' +
        formatNum(telemetry.cl13.abortsTriggered) +
        ',"deltaZeroized":' +
        String(telemetry.cl13.deltaZeroized) +
        ',"dishonestThreshold":' +
        formatNum(telemetry.cl13.dishonestThreshold) +
        ',"macChecksPassed":' +
        formatNum(telemetry.cl13.macChecksPassed) +
        ',"numParties":' +
        formatNum(telemetry.cl13.numParties) +
        ',"oleCorrelationsReady":' +
        formatNum(telemetry.cl13.oleCorrelationsReady) +
        ',"prangeIsdBits":' +
        formatNum(telemetry.cl13.prangeIsdBits) +
        ',"seedChunksRx":' +
        formatNum(telemetry.cl13.seedChunksRx) +
        ',"triplesConsumed":' +
        formatNum(telemetry.cl13.triplesConsumed) +
        ',"valid":' +
        String(telemetry.cl13.valid) +
        '},"cl14":{"coveredLeavesLo":' +
        formatNum(telemetry.cl14.coveredLeavesLo) +
        ',"dagDepth":' +
        formatNum(telemetry.cl14.dagDepth) +
        ',"dedupMerkleHashes":' +
        formatNum(telemetry.cl14.dedupMerkleHashes) +
        ',"foldsVerified":' +
        formatNum(telemetry.cl14.foldsVerified) +
        ',"kAry":' +
        formatNum(telemetry.cl14.kAry) +
        ',"nu":' +
        formatNum(telemetry.cl14.nu) +
        ',"powBits":' +
        formatNum(telemetry.cl14.powBits) +
        ',"proofBytes":' +
        formatNum(telemetry.cl14.proofBytes) +
        ',"tamperRejects":' +
        formatNum(telemetry.cl14.tamperRejects) +
        ',"valid":' +
        String(telemetry.cl14.valid) +
        '},"cl15":{"activeBarriers":' +
        formatNum(telemetry.cl15.activeBarriers) +
        ',"activeSequences":' +
        formatNum(telemetry.cl15.activeSequences) +
        ',"activeShmemElems":' +
        formatNum(telemetry.cl15.activeShmemElems) +
        ',"aliasingChecksPassed":' +
        formatNum(telemetry.cl15.aliasingChecksPassed) +
        ',"allocatedKvBlocks":' +
        formatNum(telemetry.cl15.allocatedKvBlocks) +
        ',"kvReductionX100":' +
        formatNum(telemetry.cl15.kvReductionX100) +
        ',"subgroupsEnabled":' +
        String(telemetry.cl15.subgroupsEnabled) +
        ',"totalKvBlocks":' +
        formatNum(telemetry.cl15.totalKvBlocks) +
        ',"valid":' +
        String(telemetry.cl15.valid) +
        ',"weightReductionX100":' +
        formatNum(telemetry.cl15.weightReductionX100) +
        '},"cl16":{"cellular5gPathRx":' +
        formatNum(telemetry.cl16.cellular5gPathRx) +
        ',"fecBurstRecoveries":' +
        formatNum(telemetry.cl16.fecBurstRecoveries) +
        ',"fecK":' +
        formatNum(telemetry.cl16.fecK) +
        ',"fecN":' +
        formatNum(telemetry.cl16.fecN) +
        ',"mlkemHandshakesOk":' +
        formatNum(telemetry.cl16.mlkemHandshakesOk) +
        ',"ratchetEpochs":' +
        formatNum(telemetry.cl16.ratchetEpochs) +
        ',"sphinxHops":' +
        formatNum(telemetry.cl16.sphinxHops) +
        ',"sphinxMacRejects":' +
        formatNum(telemetry.cl16.sphinxMacRejects) +
        ',"sphinxPacketsPeeled":' +
        formatNum(telemetry.cl16.sphinxPacketsPeeled) +
        ',"valid":' +
        String(telemetry.cl16.valid) +
        ',"wifiPathRx":' +
        formatNum(telemetry.cl16.wifiPathRx) +
        "}}";

    const digest = fnv1a64Hex(coreBody);
    const json = '{"fnv64Hex":"' + digest + '",' + coreBody + "}";
    return { json, fnv64Hex: digest };
}