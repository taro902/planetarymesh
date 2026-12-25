import type { FlightRecorderEvent } from "./flight_recorder_scrubber.js";
import type { Cl13ToCl16Snapshot } from "./sab_cl13_cl16_reader.js";
import type { GovernorSnapshot } from "./timestamp_governor.js";
export const FORENSIC_SCHEMA_VERSION = "planetarymesh.fmea.forensic.v2";
export interface ForensicIncidentBundle {
  readonly schema: string; readonly piiFreeCertified: true; readonly exportedFrameSeq: number;
  readonly governor: GovernorSnapshot; readonly telemetry: Cl13ToCl16Snapshot;
  readonly events: readonly FlightRecorderEvent[]; readonly fnv64Hex: string;
}
const h8 = (v: number) => (v >>> 0).toString(16).padStart(8, "0");
const fnv64 = (s: string) => { let h = 0xcbf29ce484222325n; for (let i = 0; i < s.length; i += 1) h = ((h ^ BigInt(s.charCodeAt(i) & 255)) * 0x100000001b3n) & 0xffffffffffffffffn; return h.toString(16).padStart(16, "0"); };
const ser = (v: unknown): string => typeof v === "number" ? (!Number.isFinite(v) ? "0" : Number.isInteger(v) ? String(v) : v.toFixed(4)) : Array.isArray(v) ? "[" + v.map(ser).join(",") + "]" : v && typeof v === "object" ? "{" + Object.keys(v).sort().map((k) => JSON.stringify(k) + ":" + ser((v as Record<string, unknown>)[k])).join(",") + "}" : typeof v === "string" ? JSON.stringify(v) : String(v);
const pk = (s: object, ks: string): Record<string, unknown> => { const o: Record<string, unknown> = {}, r = s as Record<string, unknown>; for (const k of ks.split("|")) o[k] = r[k]; return o; };
export function buildForensicExportJson(exportedFrameSeq: number, g: GovernorSnapshot, t: Cl13ToCl16Snapshot, ev: readonly FlightRecorderEvent[]): { readonly json: string; readonly fnv64Hex: string } {
  const p = g.passes, b = ser({
    events: ev.filter((e) => e !== undefined).map((e) => ({ ...pk(e, "agentCount|epoch|errorCode|frameSeq|gpuUs|metricA|metricB|severity|slotIndex|subsystem|timestampUsHi|timestampUsLo"), digest: [h8(e.digest0), h8(e.digest1), h8(e.digest2), h8(e.digest3)], nodeSlot: e.nodeId })),
    exportedFrameSeq,
    governor: { ...pk(g, "agentCount|frameBudgetPctX10000|hardwareTimestampsActive|readbackFramesCompleted|throttleEvents|totalGpuUs|within300UsBudget"), passes: [p.pass1Us, p.pass2Us, p.pass3Us, p.pass4Us, p.pass5Us, p.pass6Us] },
    piiFreeCertified: true, schema: FORENSIC_SCHEMA_VERSION,
    telemetry: {
      cl13: pk(t.cl13, "abortsTriggered|deltaZeroized|dishonestThreshold|macChecksPassed|numParties|oleCorrelationsReady|prangeIsdBits|seedChunksRx|triplesConsumed|valid"),
      cl14: pk(t.cl14, "coveredLeavesLo|dagDepth|dedupMerkleHashes|foldsVerified|kAry|nu|powBits|proofBytes|tamperRejects|valid"),
      cl15: pk(t.cl15, "activeBarriers|activeSequences|activeShmemElems|aliasingChecksPassed|allocatedKvBlocks|kvReductionX100|subgroupsEnabled|totalKvBlocks|valid|weightReductionX100"),
      cl16: pk(t.cl16, "cellular5gPathRx|fecBurstRecoveries|fecK|fecN|mlkemHandshakesOk|ratchetEpochs|sphinxHops|sphinxMacRejects|sphinxPacketsPeeled|valid|wifiPathRx"),
    },
  }).slice(1, -1), d = fnv64(b);
  return { json: '{"fnv64Hex":"' + d + '",' + b + "}", fnv64Hex: d };
}