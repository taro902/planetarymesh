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

const PAL = ["#b8bb26", "#83a598", "#8ec07c", "#d3869b", "#fabd2f", "#fb4934"] as const;
const LK: readonly LegendSwatch["labelKey"][] = ["legendHonest", "legendQuorum", "legendMoe", "legendMpc", "legendHedged", "legendByzantine"];
const SPEC: readonly (readonly number[])[] = [[0, 1, 2, 5], [1, 0, 5], [2, 4, 5], [3, 0, 5], [0, 4, 5]];

export const COCKPIT_LENSES: ReadonlyArray<LensDefinition> = SPEC.map((sw, i) => ({
  id: i as LensId,
  hotkey: String(i + 1),
  titleKey: ("lens" + i) as LensDefinition["titleKey"],
  swatches: sw.map((k) => ({ colorHex: PAL[k], labelKey: LK[k] })),
}));
