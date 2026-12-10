// Runtime schemas of the qf-api results the Studio consumes. Every engine
// response is validated here, so a contract change in Rust surfaces as a
// clear error instead of a silent UI bug. Objects are "loose": fields added
// by newer engines pass through untouched.
import { z } from "zod";

const obj = z.looseObject;

export const Position = obj({ line: z.number(), character: z.number() });
export const Range = obj({ start: Position, end: Position, start_byte: z.number(), end_byte: z.number() });
export type Range = z.infer<typeof Range>;

export const Severity = z.enum(["error", "warning", "info", "hint"]);
export const Diagnostic = obj({
  code: z.string(),
  severity: Severity,
  message: z.string(),
  title: z.string().optional(),
  range: Range.optional(),
  labels: z.array(obj({ range: Range, message: z.string(), primary: z.boolean() })),
  notes: z.array(z.string()).optional(),
  suggestions: z
    .array(obj({ message: z.string(), verified: z.boolean(), edits: z.array(obj({ range: Range, text: z.string() })) }))
    .optional(),
  rule: z.string().optional(),
});
export type Diagnostic = z.infer<typeof Diagnostic>;

export const Effect = z.enum([
  "unitary",
  "allocate",
  "measure",
  "discard_or_reset",
  "classical_control_or_wait",
  "quantum_communication",
  "reconfigure",
  "simulator_observe",
]);
export type Effect = z.infer<typeof Effect>;

export const DeployInfo = obj({ id: z.string(), module: z.string(), fabric: z.string(), generic_args: z.array(z.number()), range: Range });
export type DeployInfo = z.infer<typeof DeployInfo>;

export const CheckReport = obj({
  schema: z.literal("qf.check.v1"),
  ok: z.boolean(),
  errors: z.number(),
  warnings: z.number(),
  diagnostics: z.array(Diagnostic),
  callables: z.array(
    obj({ name: z.string(), kind: z.string(), generics: z.array(z.string()), instances: z.array(z.array(z.number())), effects: z.array(Effect), ports: z.array(z.string()) }),
  ),
  fabrics: z.array(obj({ name: z.string(), sites: z.number(), edges: z.number(), couplers: z.number(), native: z.array(z.string()) })),
  deploys: z.array(DeployInfo),
});
export type CheckReport = z.infer<typeof CheckReport>;

export const Symbol = obj({ kind: z.enum(["module", "unitary", "fabric", "deploy"]), name: z.string(), range: Range, selection_range: Range });
export type Symbol = z.infer<typeof Symbol>;
export const Completion = obj({ label: z.string(), kind: z.enum(["keyword", "gate", "capability", "metric", "callable", "fabric"]), detail: z.string() });
export type Completion = z.infer<typeof Completion>;

/** One editor analysis: diagnostics, outline and completion vocabulary. */
export const Analysis = obj({ check: CheckReport, outline: z.array(Symbol), completions: z.array(Completion) });
export type Analysis = z.infer<typeof Analysis>;

export const Hover = obj({ range: Range, text: z.string() }).nullable();
export type Hover = z.infer<typeof Hover>;

// ── circuits ──────────────────────────────────────────────────────────────
export const SrcSpan = obj({ start: z.number(), end: z.number() });
export const Origin = z.union([
  obj({ kind: z.literal("source") }),
  obj({ kind: z.literal("inserted"), strategy: z.string(), for_op: z.number().nullable().optional(), reason: z.string() }),
  obj({ kind: z.literal("decomposed"), from: z.string() }),
]);
export type Origin = z.infer<typeof Origin>;

export type CExpr = { k: string } & Record<string, unknown>;
export const CExpr: z.ZodType<CExpr> = obj({ k: z.string() }) as unknown as z.ZodType<CExpr>;

export type Op = {
  op: "gate" | "measure" | "reset" | "discard" | "configure" | "if";
  gate?: string;
  params?: number[];
  qubits?: number[];
  qubit?: number;
  bit?: number;
  a?: number;
  b?: number;
  on?: boolean;
  cond?: CExpr;
  then_ops?: Op[];
  else_ops?: Op[];
  span?: { start: number; end: number } | null;
  origin?: Origin;
  logical?: number | null;
};
export const Op: z.ZodType<Op> = z.lazy(() =>
  obj({
    op: z.enum(["gate", "measure", "reset", "discard", "configure", "if"]),
    gate: z.string().optional(),
    params: z.array(z.number()).optional(),
    qubits: z.array(z.number()).optional(),
    qubit: z.number().optional(),
    bit: z.number().optional(),
    a: z.number().optional(),
    b: z.number().optional(),
    on: z.boolean().optional(),
    cond: CExpr.optional(),
    then_ops: z.array(Op).optional(),
    else_ops: z.array(Op).optional(),
    span: SrcSpan.nullable().optional(),
    origin: Origin.optional(),
    logical: z.number().nullable().optional(),
  }),
) as unknown as z.ZodType<Op>;

export const Circuit = obj({
  name: z.string(),
  qubits: z.array(obj({ name: z.string(), port: z.string().optional(), input: z.boolean().optional() })),
  bits: z.array(z.string()),
  ops: z.array(Op),
  output: obj({ kind: z.enum(["none", "bits", "qubits"]), items: z.array(z.number()).optional() }),
});
export type Circuit = z.infer<typeof Circuit>;

export const CircuitReport = obj({
  schema: z.literal("qf.circuit.v1"),
  module: z.string(),
  generic_args: z.array(z.number()),
  effects: z.array(Effect),
  circuit: Circuit,
  listing: z.string(),
});
export type CircuitReport = z.infer<typeof CircuitReport>;

// ── simulation ────────────────────────────────────────────────────────────
export const QubitReport = obj({ bloch: z.tuple([z.number(), z.number(), z.number()]), purity: z.number(), entropy: z.number(), p1: z.number() });
export type QubitReport = z.infer<typeof QubitReport>;
export const Snapshot = obj({
  step: z.number(),
  label: z.string(),
  span: SrcSpan.optional(),
  bits: z.array(z.number()),
  alive: z.array(z.boolean()),
  qubits: z.array(QubitReport),
  concurrence: z.array(z.array(z.number())).optional(),
  probabilities: z.array(z.number()).optional(),
  amplitudes: z.array(z.tuple([z.number(), z.number()])).optional(),
});
export type Snapshot = z.infer<typeof Snapshot>;
export const RunResult = obj({
  schema: z.literal("qf.run.v1"),
  backend: z.string(),
  method: z.string(),
  shots: z.number(),
  seed: z.number(),
  key_bits: z.array(z.string()),
  counts: z.record(z.string(), z.number()),
  exact: obj({ outcomes: z.array(z.tuple([z.string(), z.number()])), branches: z.number() }).optional(),
  output_state: obj({ qubits: z.array(z.string()), reports: z.array(QubitReport) }).optional(),
  steps: z.array(Snapshot),
  notes: z.array(z.string()),
});
export type RunResult = z.infer<typeof RunResult>;

export const RunConfig = obj({ shots: z.number(), seed: z.number(), record_steps: z.boolean() });
export type RunConfig = z.infer<typeof RunConfig>;

// ── fabrics ───────────────────────────────────────────────────────────────
export const Edge = obj({ a: z.number(), b: z.number() });
export const Fabric = obj({
  name: z.string(),
  sites: z.number(),
  edges: z.array(Edge),
  couplers: z.array(obj({ edge: Edge, initially_on: z.boolean() })),
  native: z.array(z.string()),
  durations: z.record(z.string(), z.number()),
  errors: z.record(z.string(), z.number()),
});
export type Fabric = z.infer<typeof Fabric>;
export const FabricView = obj({
  schema: z.literal("qf.fabric.v1"),
  fabric: Fabric,
  layout: obj({
    kind: z.union([z.literal("line"), z.literal("stress"), obj({ grid: obj({ rows: z.number(), cols: z.number() }) })]),
    points: z.array(obj({ x: z.number(), y: z.number() })),
  }),
});
export type FabricView = z.infer<typeof FabricView>;

// ── synthesis and verification ────────────────────────────────────────────
export const Truth = obj({ value: z.enum(["true", "false", "unknown"]), reason: z.string().optional() });
export const Metrics = obj({
  qubits: z.number(),
  latency: z.number().nullable(),
  two_qubit_gates: z.number(),
  depth: z.number(),
  risk: z.number().nullable(),
  preserve_layout: z.boolean(),
  gates: z.number(),
  /** Unknown when routing SWAPs cannot be attributed (never for the synthesizer's own candidates). */
  swaps: z.number().nullable(),
  configures: z.number(),
});
export type Metrics = z.infer<typeof Metrics>;
export const Candidate = obj({
  id: z.number(),
  policy: obj({ routing: z.string(), couplers: z.boolean() }),
  policy_label: z.string(),
  placement: z.array(z.number()),
  metrics: Metrics,
  requirements: z.array(obj({ text: z.string(), truth: Truth })),
  status: z.enum(["accepted", "inconclusive", "rejected"]),
});
export type Candidate = z.infer<typeof Candidate>;
export const Slot = obj({
  path: z.array(z.number()),
  label: z.string(),
  sites: z.array(z.number()),
  start: z.number(),
  end: z.number(),
  inserted: z.boolean(),
  logical: z.number().optional(),
  conditional: z.boolean(),
});
export type Slot = z.infer<typeof Slot>;
export const StrategyUse = obj({
  logical_op: z.number(),
  strategy: z.string(),
  from_sites: z.tuple([z.number(), z.number()]),
  path: z.array(z.number()),
  detail: z.string(),
  span: SrcSpan.optional(),
});
export type StrategyUse = z.infer<typeof StrategyUse>;
export const Plan = obj({
  candidate: Candidate,
  circuit: Circuit,
  initial_map: z.record(z.string(), z.number()),
  final_map: z.record(z.string(), z.number()),
  schedule: obj({ unit: z.boolean(), makespan: z.number(), missing_durations: z.array(z.string()), slots: z.array(Slot) }),
  strategies: z.array(StrategyUse),
  assumptions: z.array(z.string()),
});
export type Plan = z.infer<typeof Plan>;
export const Quality = z.union([
  obj({ kind: z.literal("optimal"), metric: z.string(), value: z.number(), scope: z.string() }),
  obj({ kind: z.literal("best_found"), exhaustive: z.boolean(), note: z.string() }),
  obj({ kind: z.literal("inconclusive"), unknown: z.array(z.string()) }),
  obj({ kind: z.literal("proven_infeasible"), reasons: z.array(z.string()) }),
  obj({ kind: z.literal("no_plan_found"), note: z.string() }),
]);
export type Quality = z.infer<typeof Quality>;
export const Check = obj({ name: z.string(), status: z.enum(["pass", "fail", "undecided"]), detail: z.string() });
export type Check = z.infer<typeof Check>;
export const Verification = obj({
  schema: z.literal("qf.verify.v1"),
  verdict: z.enum(["verified", "failed", "inconclusive"]),
  checks: z.array(Check),
  requirements: z.array(obj({ text: z.string(), truth: Truth })),
  assumptions: z.array(z.string()),
  method: z.string(),
});
export type Verification = z.infer<typeof Verification>;
export const BuildReport = obj({
  schema: z.literal("qf.build.v1"),
  deploy: z.string(),
  synthesis: obj({
    module: z.string(),
    fabric: z.string(),
    logical: Circuit,
    plan: Plan.nullable(),
    alternatives: z.array(Candidate),
    pareto: z.array(Candidate),
    exploration: obj({ placements: z.number(), policies: z.number(), candidates: z.number(), exhaustive: z.boolean() }),
    lower_bounds: obj({ qubits: z.number(), two_qubit_gates: z.number() }),
    quality: Quality,
    objectives: z.array(z.string()),
  }),
  warnings: z.array(Diagnostic),
  verification: Verification.optional(),
  qfc: z.record(z.string(), z.unknown()).optional(),
});
export type BuildReport = z.infer<typeof BuildReport>;

export const Explanation = obj({ code: z.string(), title: z.string(), origin: z.string(), explanation: z.string() });
export type Explanation = z.infer<typeof Explanation>;

export const Translation = obj({ text: z.string(), report: obj({ entries: z.array(obj({ level: z.enum(["info", "loss"]), line: z.number().optional(), message: z.string() })) }) });
export type Translation = z.infer<typeof Translation>;
export const ImportReport = obj({ schema: z.literal("qf.import.v1"), openqasm_version: z.string(), source: z.string(), report: Translation.shape.report });
export type ImportReport = z.infer<typeof ImportReport>;

/** Structured engine error (`qf.error.v1`). */
export const EngineErrorBody = obj({
  schema: z.literal("qf.error.v1"),
  kind: z.string(),
  message: z.string(),
  diagnostics: z.array(Diagnostic).optional(),
  candidates: z.array(z.string()).optional(),
});
export type EngineErrorBody = z.infer<typeof EngineErrorBody>;
