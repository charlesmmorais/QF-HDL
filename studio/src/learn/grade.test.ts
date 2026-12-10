import { describe, expect, it } from "vitest";

import type { EngineClient } from "../engine";
import { LESSONS, grade } from "./grade";

const clean = { check: { schema: "qf.check.v1", ok: true, errors: 0, warnings: 0, diagnostics: [], callables: [], fabrics: [], deploys: [] }, outline: [], completions: [] };

function fakeEngine(outcomes: [string, number][]): EngineClient {
  return {
    analyze: async () => clean,
    run: async () => ({ exact: { outcomes, branches: outcomes.length } }),
  } as unknown as EngineClient;
}

describe("Learn mode", () => {
  it("loads every lesson's starter", () => {
    expect(LESSONS).toHaveLength(7);
    for (const l of LESSONS) expect(l.start).toMatch(/^qfhdl 0\.1;/);
  });
  it("grades distributions exactly, both ways", async () => {
    const bell = LESSONS.find((l) => l.id === "bell")!;
    expect(await grade(fakeEngine([["00", 0.5], ["11", 0.5]]), bell, bell.start)).toEqual({ ok: true });
    expect((await grade(fakeEngine([["00", 1]]), bell, bell.start)).ok).toBe(false);
    expect((await grade(fakeEngine([["00", 0.5], ["11", 0.25], ["01", 0.25]]), bell, bell.start)).ok).toBe(false);
  });
  it("requires the asked-for construct", async () => {
    const adj = LESSONS.find((l) => l.id === "adjoint")!;
    const r = await grade(fakeEngine([["0", 1]]), adj, adj.start);
    expect(r).toEqual({ ok: false, reason: "`adjoint`" });
  });
});
