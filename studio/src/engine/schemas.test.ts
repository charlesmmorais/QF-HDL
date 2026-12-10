// The recorded engine output must satisfy the Studio's runtime schemas.
import { describe, expect, it } from "vitest";

import bell from "./fixtures/bell-adaptive.json";
import ghz from "./fixtures/ghz.json";
import reset from "./fixtures/reset-by-feedback.json";
import * as S from "./schemas";

describe.each([
  ["bell-adaptive", bell],
  ["ghz", ghz],
  ["reset-by-feedback", reset],
])("contract: %s", (_name, f) => {
  it("analysis", () => expect(() => S.Analysis.parse(f.analysis)).not.toThrow());
  it("elaborate", () => expect(() => S.CircuitReport.parse(f.elaborate)).not.toThrow());
  it("run", () => expect(() => S.RunResult.parse(f.run)).not.toThrow());
  if ("build" in f) {
    it("build", () => expect(() => S.BuildReport.parse(f.build)).not.toThrow());
    it("fabric", () => expect(() => S.FabricView.parse(f.fabric)).not.toThrow());
  }
});

describe("replay engine", () => {
  it("is honest about unknown sources", async () => {
    const { ReplayEngine } = await import("./replay");
    const e = new ReplayEngine();
    await expect(e.run("qfhdl 0.1;")).rejects.toThrow(/native engine/);
    const known = await e.build(bell.source);
    expect(known.verification?.verdict).toBe("verified");
  });
});

describe("inspector default step", () => {
  it("opens on the entangled Bell state, before measurement", async () => {
    const { interestingStep } = await import("../state/store");
    const run = S.RunResult.parse(bell.run);
    const snap = run.steps[interestingStep(run)]!;
    expect(snap.bits.every((b) => b < 0)).toBe(true);
    // Maximally entangled: both reduced states are maximally mixed.
    for (const q of snap.qubits) expect(Math.hypot(...q.bloch)).toBeLessThan(1e-9);
  });
});
