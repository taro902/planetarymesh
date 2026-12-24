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

const fmt = (v: number): string => (!Number.isFinite(v) ? "0" : Number.isInteger(v) ? String(v) : v.toFixed(4));
const hex8 = (v: number): string => (v >>> 0).toString(16).padStart(8, "0");

function fnv64(input: string): string {
  let h = 0xcbf29ce484222325n;
  for (let i = 0; i < input.length; i += 1) h = ((h ^ BigInt(input.charCodeAt(i) & 0xff)) * 0x100000001b3n) & 0xffffffffffffffffn;
  return h.toString(16).padStart(16, "0");
}

function ser(v: unknown): string {
  if (typeof v === "number") return fmt(v);
  if (typeof v === "boolean" || v === null) return String(v);
  if (typeof v === "string") return JSON.stringify(v);
  if (Array.isArray(v)) return "[" + v.map(ser).join(",") + "]";
  const o = v as Record<string, unknown>;
  return "{" + Object.keys(o).sort().map((k) => JSON.stringify(k) + ":" + ser(o[k])).join(",") + "}";
}

const pick = (src: object, ks: string): Record<string, unknown> => {
  const s = src as Record<string, unknown>, o: Record<string, unknown> = {};
  for (const k of ks.split("|")) o[k] = s[k];
  return o;
};

export function buildForensicExportJson(
  exportedFrameSeq: number,
  governor: GovernorSnapshot,
  telemetry: Cl13ToCl16Snapshot,
  events: readonly FlightRecorderEvent[],
): { readonly json: string; readonly fnv64Hex: string } {
  const p = governor.passes;
  const payload = {
    events: events.filter((e) => e !== undefined).map((e) => ({
      ...pick(e, "agentCount|epoch|errorCode|frameSeq|gpuUs|metricA|metricB|severity|slotIndex|subsystem|timestampUsHi|timestampUsLo"),
      digest: [hex8(e.digest0), hex8(e.digest1), hex8(e.digest2), hex8(e.digest3)],
      nodeSlot: e.nodeId,
    })),
    exportedFrameSeq,
    governor: {
      ...pick(governor, "agentCount|frameBudgetPctX10000|hardwareTimestampsActive|readbackFramesCompleted|throttleEvents|totalGpuUs|within300UsBudget"),
      passes: [p.pass1Us, p.pass2Us, p.pass3Us, p.pass4Us, p.pass5Us, p.pass6Us],
    },
    piiFreeCertified: true,
    schema: FORENSIC_SCHEMA_VERSION,
    telemetry: {
      cl13: pick(telemetry.cl13, "abortsTriggered|deltaZeroized|dishonestThreshold|macChecksPassed|numParties|oleCorrelationsReady|prangeIsdBits|seedChunksRx|triplesConsumed|valid"),
      cl14: pick(telemetry.cl14, "coveredLeavesLo|dagDepth|dedupMerkleHashes|foldsVerified|kAry|nu|powBits|proofBytes|tamperRejects|valid"),
      cl15: pick(telemetry.cl15, "activeBarriers|activeSequences|activeShmemElems|aliasingChecksPassed|allocatedKvBlocks|kvReductionX100|subgroupsEnabled|totalKvBlocks|valid|weightReductionX100"),
      cl16: pick(telemetry.cl16, "cellular5gPathRx|fecBurstRecoveries|fecK|fecN|mlkemHandshakesOk|ratchetEpochs|sphinxHops|sphinxMacRejects|sphinxPacketsPeeled|valid|wifiPathRx"),
    },
  };
  const body = ser(payload).slice(1, -1);
  const digest = fnv64(body);
  return { json: '{"fnv64Hex":"' + digest + '",' + body + "}", fnv64Hex: digest };
}