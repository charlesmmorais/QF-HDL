// Pure analyses of synthesis results used by the panels. Kept free of React
// so they are unit-tested against the recorded engine output.
import type { Candidate, Metrics, Op, Slot } from "../engine/schemas";

// ── why this plan ────────────────────────────────────────────────────────────

export type Choice =
  | { kind: "only" }
  | {
      kind: "winner";
      admissible: number;
      metric: string;
      value: number | boolean | null;
      tied: string[];
      /** Other candidates equal on every objective (the lowest id is chosen). */
      equivalent: number;
    }
  | { kind: "tie"; admissible: number; equivalent: number };

/** Metric value as the synthesizer compares it (lower is better; unknown is worst). */
export function metricValue(m: Metrics, metric: string): number {
  switch (metric) {
    case "preserve_layout":
      return m.preserve_layout ? 0 : 1;
    case "latency":
      return m.latency ?? Number.POSITIVE_INFINITY;
    case "risk":
      return m.risk ?? Number.POSITIVE_INFINITY;
    default: {
      const v = (m as Record<string, unknown>)[metric];
      return typeof v === "number" ? v : Number.POSITIVE_INFINITY;
    }
  }
}

/**
 * Reconstructs the lexicographic decision: walking the objectives in order,
 * the first one that separates the selected plan from every other admissible
 * candidate is the reason it won; the objectives before it were ties.
 */
export function explainChoice(candidates: Candidate[], selected: Candidate, objectives: string[]): Choice {
  const admissible = candidates.filter((c) => c.status === "accepted");
  if (admissible.length <= 1) return { kind: "only" };
  const same = (c: Candidate) => objectives.every((m) => metricValue(c.metrics, m) === metricValue(selected.metrics, m));
  // Candidates equal on every objective are separated only by id (the engine's
  // deterministic tie-break), so they are reported apart.
  const equivalent = admissible.filter((c) => c.id !== selected.id && same(c)).length;
  let pool = admissible.filter((c) => c.id === selected.id || !same(c));
  const tied: string[] = [];
  for (const metric of objectives) {
    if (pool.length === 1) break;
    const best = Math.min(...pool.map((c) => metricValue(c.metrics, metric)));
    const next = pool.filter((c) => metricValue(c.metrics, metric) === best);
    if (next.length === pool.length) {
      tied.push(metric);
      continue;
    }
    pool = next;
    if (pool.length === 1) {
      const raw = (selected.metrics as Record<string, unknown>)[metric];
      return { kind: "winner", admissible: admissible.length, metric, value: (raw as number | boolean | null) ?? null, tied, equivalent };
    }
  }
  return { kind: "tie", admissible: admissible.length, equivalent };
}

/** Candidates not dominated on (two-qubit gates, y) — the visual Pareto front. */
export function paretoFront<T>(points: T[], x: (p: T) => number, y: (p: T) => number): Set<T> {
  return new Set(points.filter((p) => !points.some((q) => q !== p && x(q) <= x(p) && y(q) <= y(p) && (x(q) < x(p) || y(q) < y(p)))));
}

// ── schedule ─────────────────────────────────────────────────────────────────

/**
 * Slots on a critical path: a chain of slots, each starting exactly when a
 * slot sharing one of its sites ends, that finishes at the makespan.
 */
export function criticalSlots(slots: Slot[], makespan: number): Set<number> {
  const critical = new Set<number>();
  const stack = slots.flatMap((s, i) => (s.end === makespan && s.end > s.start ? [i] : []));
  while (stack.length) {
    const i = stack.pop()!;
    if (critical.has(i)) continue;
    critical.add(i);
    const s = slots[i]!;
    slots.forEach((p, j) => {
      if (j !== i && p.end === s.start && p.end > p.start && p.sites.some((x) => s.sites.includes(x))) stack.push(j);
    });
  }
  return critical;
}

// ── circuit layout ───────────────────────────────────────────────────────────

export interface PlacedOp {
  op: Op;
  path: number[];
  column: number;
  wires: number[];
  /** Depth of `if` nesting. */
  conditional: number;
  /** Which branch of the enclosing `if`, when conditional. */
  branch?: "then" | "else";
}

export interface IfBox {
  path: number[];
  op: Op;
  from: number;
  to: number;
  wires: number[];
}

export interface CircuitLayout {
  ops: PlacedOp[];
  ifs: IfBox[];
  columns: number;
}

export function wiresOf(op: Op): number[] {
  switch (op.op) {
    case "gate":
      return op.qubits ?? [];
    case "measure":
    case "reset":
    case "discard":
      return op.qubit !== undefined ? [op.qubit] : [];
    case "configure":
      return [op.a, op.b].filter((x): x is number => x !== undefined);
    case "if":
      return [...new Set([...(op.then_ops ?? []), ...(op.else_ops ?? [])].flatMap(wiresOf))];
  }
}

/** As-soon-as-possible columns; an `if` occupies its wires for its whole body. */
export function layoutCircuit(ops: Op[]): CircuitLayout {
  const placed: PlacedOp[] = [];
  const ifs: IfBox[] = [];
  const free = new Map<number, number>();
  // Classical order: a measurement must precede the `if` that reads it.
  let barrier = 0;
  const colFor = (wires: number[]) => {
    const lo = Math.min(...wires.map((w) => free.get(w) ?? 0));
    const span = wires.length > 1 ? range(Math.min(...wires), Math.max(...wires)) : wires;
    return Math.max(barrier, ...span.map((w) => free.get(w) ?? 0), lo);
  };
  const occupy = (wires: number[], col: number) => {
    const span = wires.length > 1 ? range(Math.min(...wires), Math.max(...wires)) : wires;
    for (const w of span) free.set(w, col + 1);
  };
  const walk = (list: Op[], prefix: number[], depth: number, branch?: "then" | "else") => {
    list.forEach((op, i) => {
      const path = [...prefix, i];
      const wires = wiresOf(op);
      if (op.op === "if") {
        const start = colFor(wires.length ? wires : [0]);
        for (const w of wires) free.set(w, start);
        barrier = Math.max(barrier, start);
        walk(op.then_ops ?? [], [...path, 0], depth + 1, "then");
        walk(op.else_ops ?? [], [...path, 1], depth + 1, "else");
        const end = Math.max(start + 1, ...wires.map((w) => free.get(w) ?? 0));
        for (const w of wires) free.set(w, end);
        ifs.push({ path, op, from: start, to: end, wires });
        return;
      }
      const col = colFor(wires.length ? wires : [0]);
      occupy(wires, col);
      if (op.op === "measure") barrier = Math.max(barrier, col + 1);
      placed.push({ op, path, column: col, wires, conditional: depth, branch });
    });
  };
  walk(ops, [], 0);
  const columns = Math.max(0, ...placed.map((p) => p.column + 1), ...ifs.map((b) => b.to));
  return { ops: placed, ifs, columns };
}

function range(a: number, b: number): number[] {
  return Array.from({ length: b - a + 1 }, (_, i) => a + i);
}

/** The op at an index path (`if` bodies: `[i, 0|1, j]`). */
export function opAt(ops: Op[], path: number[]): Op | undefined {
  let list = ops;
  let op: Op | undefined;
  for (let k = 0; k < path.length; k++) {
    op = list[path[k]!];
    if (!op) return undefined;
    if (k + 1 < path.length) {
      list = (path[++k] === 0 ? op.then_ops : op.else_ops) ?? [];
    }
  }
  return op;
}

/** Short text of an op, as drawn in circuit diagrams. */
export function opLabel(op: Op): string {
  switch (op.op) {
    case "gate":
      return op.params?.length ? `${op.gate}(${op.params.map((p) => Number(p.toFixed(3))).join(",")})` : (op.gate ?? "?");
    case "configure":
      return op.on ? "on" : "off";
    default:
      return op.op;
  }
}
