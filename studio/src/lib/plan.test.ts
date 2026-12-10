import { describe, expect, it } from "vitest";

import bell from "../engine/fixtures/bell-adaptive.json";
import reset from "../engine/fixtures/reset-by-feedback.json";
import { BuildReport, CircuitReport } from "../engine/schemas";
import { criticalSlots, explainChoice, layoutCircuit, opAt, paretoFront } from "./plan";

const build = BuildReport.parse(bell.build);
const syn = build.synthesis;

describe("explainChoice", () => {
  it("names the objective that decided the Bell plan", () => {
    const choice = explainChoice(syn.alternatives, syn.plan!.candidate, syn.objectives);
    expect(choice.kind).toBe("winner");
    if (choice.kind === "winner") {
      expect(syn.objectives).toContain(choice.metric);
      expect(choice.admissible).toBe(7);
      // Three other coupler policies produce the identical plan.
      expect(choice.equivalent).toBe(3);
      expect(choice.metric).toBe("two_qubit_gates");
    }
  });
  it("reports a lone candidate", () => {
    expect(explainChoice([syn.plan!.candidate], syn.plan!.candidate, syn.objectives).kind).toBe("only");
  });
});

describe("paretoFront", () => {
  it("keeps only non-dominated points", () => {
    const pts = [
      [1, 5],
      [2, 2],
      [3, 3],
      [5, 1],
    ] as const;
    const front = paretoFront([...pts], (p) => p[0], (p) => p[1]);
    expect([...front].map((p) => p.join())).toEqual(["1,5", "2,2", "5,1"]);
  });
});

describe("criticalSlots", () => {
  it("ends at the makespan and chains back to time zero", () => {
    const { slots, makespan } = syn.plan!.schedule;
    const crit = [...criticalSlots(slots, makespan)].map((i) => slots[i]!);
    expect(crit.some((s) => s.end === makespan)).toBe(true);
    expect(crit.some((s) => s.start === 0)).toBe(true);
  });
});

describe("layoutCircuit", () => {
  it("orders the feedback after the measurement it reads", () => {
    const c = CircuitReport.parse(reset.elaborate).circuit;
    const l = layoutCircuit(c.ops);
    const measure = l.ops.find((p) => p.op.op === "measure")!;
    expect(l.ifs).toHaveLength(1);
    expect(l.ifs[0]!.from).toBeGreaterThan(measure.column);
    const inner = l.ops.find((p) => p.conditional > 0)!;
    expect(inner.path).toEqual([...l.ifs[0]!.path, 0, 0]);
    expect(opAt(c.ops, inner.path)).toBe(inner.op);
  });
  it("places every physical op of the Bell plan", () => {
    const ops = syn.plan!.circuit.ops;
    const l = layoutCircuit(ops);
    expect(l.ops).toHaveLength(ops.length);
    expect(new Set(l.ops.map((p) => `${p.column}:${p.wires.join()}`)).size).toBe(ops.length);
  });
});
