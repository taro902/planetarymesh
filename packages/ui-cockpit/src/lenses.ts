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

export const COCKPIT_LENSES: ReadonlyArray<LensDefinition> = [
  {
    id: 0,
    hotkey: "1",
    titleKey: "lens0",
    swatches: [
      { colorHex: "#009E73", labelKey: "legendHonest" },
      { colorHex: "#0072B2", labelKey: "legendQuorum" },
      { colorHex: "#56B4E9", labelKey: "legendMoe" },
      { colorHex: "#D55E00", labelKey: "legendByzantine" },
    ],
  },
  {
    id: 1,
    hotkey: "2",
    titleKey: "lens1",
    swatches: [
      { colorHex: "#0072B2", labelKey: "legendQuorum" },
      { colorHex: "#009E73", labelKey: "legendHonest" },
      { colorHex: "#D55E00", labelKey: "legendByzantine" },
    ],
  },
  {
    id: 2,
    hotkey: "3",
    titleKey: "lens2",
    swatches: [
      { colorHex: "#56B4E9", labelKey: "legendMoe" },
      { colorHex: "#E69F00", labelKey: "legendHedged" },
      { colorHex: "#D55E00", labelKey: "legendByzantine" },
    ],
  },
  {
    id: 3,
    hotkey: "4",
    titleKey: "lens3",
    swatches: [
      { colorHex: "#CC79A7", labelKey: "legendMpc" },
      { colorHex: "#009E73", labelKey: "legendHonest" },
      { colorHex: "#D55E00", labelKey: "legendByzantine" },
    ],
  },
  {
    id: 4,
    hotkey: "5",
    titleKey: "lens4",
    swatches: [
      { colorHex: "#009E73", labelKey: "legendHonest" },
      { colorHex: "#E69F00", labelKey: "legendHedged" },
      { colorHex: "#D55E00", labelKey: "legendByzantine" },
    ],
  },
];
