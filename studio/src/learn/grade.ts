// Grades a Learn-mode answer with the same rules as
// crates/qf-api/tests/studio_lessons.rs, which proves every reference solution
// passes and every starter fails.
import type { EngineClient } from "../engine";
import manifest from "./lessons.json";

const sources = import.meta.glob<string>("./lessons/*.qfhdl", { query: "?raw", import: "default", eager: true });

export type Expect = { kind: "distribution"; outcomes: Record<string, number> } | { kind: "clean" } | { kind: "verified"; requirement: string };

export interface Lesson {
  id: string;
  section: string;
  module: string;
  args: number[];
  expect: Expect;
  mustContain: string[];
  start: string;
}

export const LESSONS: Lesson[] = (manifest as Omit<Lesson, "start">[]).map((l) => ({
  ...l,
  start: (sources[`./lessons/${l.id}.start.qfhdl`] ?? "").replace(/\r\n/g, "\n"),
}));

export type Grade = { ok: true } | { ok: false; reason: string };

const TOLERANCE = 1e-9;

export async function grade(engine: EngineClient, lesson: Lesson, source: string): Promise<Grade> {
  for (const needle of lesson.mustContain) {
    if (!source.includes(needle)) return { ok: false, reason: `\`${needle}\`` };
  }
  const analysis = await engine.analyze(source);
  if (analysis.check.errors > 0) {
    const d = analysis.check.diagnostics.find((x) => x.severity === "error");
    return { ok: false, reason: d ? `${d.code}: ${d.message}` : "errors" };
  }
  const e = lesson.expect;
  switch (e.kind) {
    case "clean":
      return { ok: true };
    case "distribution": {
      const run = await engine.run(source, lesson.module, lesson.args, { shots: 16, seed: 1, record_steps: false });
      if (!run.exact) return { ok: false, reason: "no exact distribution" };
      for (const [key, p] of run.exact.outcomes) {
        const want = e.outcomes[key] ?? 0;
        if (Math.abs(p - want) > TOLERANCE) return { ok: false, reason: `P(${key}) = ${p.toFixed(4)}` };
      }
      for (const [key, want] of Object.entries(e.outcomes)) {
        if (want > TOLERANCE && !run.exact.outcomes.some(([k]) => k === key)) return { ok: false, reason: `P(${key}) = 0` };
      }
      return { ok: true };
    }
    case "verified": {
      const build = await engine.build(source, null);
      if (build.verification?.verdict !== "verified") return { ok: false, reason: `verdict: ${build.verification?.verdict ?? "none"}` };
      const ok = build.synthesis.plan?.candidate.requirements.some((r) => r.text === e.requirement && r.truth.value === "true");
      return ok ? { ok: true } : { ok: false, reason: `\`require ${e.requirement}\`` };
    }
  }
}
