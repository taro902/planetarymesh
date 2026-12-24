export type LensId = 0 | 1 | 2 | 3 | 4;

export interface LegendSwatch {
  readonly colorHex: string;
  readonly labelKey:
    | "legendHonest"
    | "legendQuorum"
    | "legendMoe"
    | "legendMpc"
    | "legendHedged"
    | "legendByzantine";
}

export interface LensDefinition {
  readonly id: LensId;
  readonly hotkey: string;
  readonly titleKey: "lens0" | "lens1" | "lens2" | "lens3" | "lens4";
  readonly swatches: ReadonlyArray<LegendSwatch>;
}

const G = "#b8bb26";
const B = "#83a598";
const A = "#8ec07c";
const P = "#d3869b";
const Y = "#fabd2f";
const R = "#fb4934";

const s = (colorHex: string, labelKey: LegendSwatch["labelKey"]): LegendSwatch => ({
  colorHex,
  labelKey,
});

export const COCKPIT_LENSES: ReadonlyArray<LensDefinition> = [
  { id: 0, hotkey: "1", titleKey: "lens0", swatches: [s(G, "legendHonest"), s(B, "legendQuorum"), s(A, "legendMoe"), s(R, "legendByzantine")] },
  { id: 1, hotkey: "2", titleKey: "lens1", swatches: [s(B, "legendQuorum"), s(G, "legendHonest"), s(R, "legendByzantine")] },
  { id: 2, hotkey: "3", titleKey: "lens2", swatches: [s(A, "legendMoe"), s(Y, "legendHedged"), s(R, "legendByzantine")] },
  { id: 3, hotkey: "4", titleKey: "lens3", swatches: [s(P, "legendMpc"), s(G, "legendHonest"), s(R, "legendByzantine")] },
  { id: 4, hotkey: "5", titleKey: "lens4", swatches: [s(G, "legendHonest"), s(Y, "legendHedged"), s(R, "legendByzantine")] },
];
