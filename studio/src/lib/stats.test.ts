import { describe, expect, it } from "vitest";

import { chiSquare, gammaQ, wilson } from "./stats";

describe("stats", () => {
  it("Wilson interval matches published values", () => {
    // 81 of 263 (Wilson 1927 style example): [0.2553, 0.3662] at 95%.
    const [lo, hi] = wilson(81, 263);
    expect(lo).toBeCloseTo(0.2553, 3);
    expect(hi).toBeCloseTo(0.3662, 3);
    expect(wilson(0, 10)[0]).toBe(0);
  });
  it("χ² survival function matches tables", () => {
    // P(χ²₁ > 3.841) = 0.05; P(χ²₃ > 7.815) = 0.05; P(χ²₁₀ > 23.209) = 0.01.
    expect(gammaQ(0.5, 3.841459 / 2)).toBeCloseTo(0.05, 5);
    expect(gammaQ(1.5, 7.814728 / 2)).toBeCloseTo(0.05, 5);
    expect(gammaQ(5, 23.209251 / 2)).toBeCloseTo(0.01, 5);
  });
  it("χ² test of a fair Bell sample", () => {
    const r = chiSquare({ "00": 512, "11": 512 }, { "00": 0.5, "11": 0.5 });
    expect(r.statistic).toBe(0);
    expect(r.pValue).toBeCloseTo(1, 10);
    expect(chiSquare({ "00": 500, "01": 3 }, { "00": 1 }).pValue).toBe(0);
  });
});
