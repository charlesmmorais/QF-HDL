// Logical circuit next to the physical plan. Operations the compiler added
// (SWAPs, coupler switches, decompositions) are highlighted and explain
// themselves when selected.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";

import type { Circuit, Op } from "../engine/schemas";
import { layoutCircuit, opAt, opLabel } from "../lib/plan";
import { useStudio } from "../state/store";
import { Empty, Rich, Section } from "../ui/common";

const COL = 52;
const ROW = 40;
const LEFT = 64;

export function CircuitPanel() {
  const { t } = useTranslation();
  const build = useStudio((s) => s.build);
  const circuit = useStudio((s) => s.circuit);
  const selectedPath = useStudio((s) => s.selectedPath);
  const logical = build?.synthesis.logical ?? circuit?.circuit ?? null;
  const physical = build?.synthesis.plan?.circuit ?? null;

  if (!logical) return <Empty>{t("empty.noBuild")}</Empty>;
  const selected = physical && selectedPath ? opAt(physical.ops, selectedPath) : undefined;

  return (
    <div className="circuit-panel">
      <Section title={t("circuit.logical")}>
        <Diagram circuit={logical} kind="logical" />
      </Section>
      {physical && (
        <Section title={t("circuit.physical")} aside={<span className="muted small">{t("circuit.diffHelp")}</span>}>
          <Diagram circuit={physical} kind="physical" />
          {selected && <Origin op={selected} />}
        </Section>
      )}
    </div>
  );
}

function Origin({ op }: { op: Op }) {
  const { t } = useTranslation();
  const o = op.origin;
  const source = useStudio((s) => s.source);
  const line = op.span ? source.slice(0, op.span.start).split("\n").length : null;
  return (
    <div className="origin card">
      <h4>
        {t("circuit.origin")}: <code>{opLabel(op)}</code>
      </h4>
      {(!o || o.kind === "source") && <p>{t("circuit.source")}{line !== null && ` — ${t("circuit.line", { line })}`}</p>}
      {o?.kind === "inserted" && (
        <dl className="kv">
          <div>
            <dt>{t("circuit.strategy")}</dt>
            <dd>
              <code>{o.strategy}</code>
            </dd>
          </div>
          <div>
            <dt>{t("circuit.reason")}</dt>
            <dd>
              <Rich text={o.reason} />
            </dd>
          </div>
        </dl>
      )}
      {o?.kind === "decomposed" && <p>{t("circuit.decomposed", { from: o.from })}</p>}
    </div>
  );
}

function Diagram({ circuit, kind }: { circuit: Circuit; kind: "logical" | "physical" }) {
  const layout = useMemo(() => layoutCircuit(circuit.ops), [circuit]);
  const selectedPath = useStudio((s) => s.selectedPath);
  const selectPath = useStudio((s) => s.selectPath);
  const reveal = useStudio((s) => s.reveal);
  const n = circuit.qubits.length;
  const width = LEFT + Math.max(1, layout.columns) * COL + 24;
  const height = n * ROW + 16;
  const cx = (col: number) => LEFT + col * COL + COL / 2;
  const cy = (w: number) => 20 + w * ROW;

  return (
    <div className="diagram-scroll">
      <svg className="diagram" width={width} height={height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label={circuit.name}>
        {circuit.qubits.map((q, w) => (
          <g key={w}>
            <text className="wire-label" x={LEFT - 10} y={cy(w) + 4} textAnchor="end">
              {kind === "physical" ? q.name.replace(/^s/, "") : q.name}
            </text>
            <line className="wire" x1={LEFT} x2={width - 12} y1={cy(w)} y2={cy(w)} />
          </g>
        ))}
        {layout.ifs.map((b) => (
          <g key={`if${b.path.join()}`} className="if-box">
            <rect x={LEFT + b.from * COL + 3} y={cy(Math.min(...b.wires)) - 17} width={(b.to - b.from) * COL - 6} height={(Math.max(...b.wires) - Math.min(...b.wires)) * ROW + 34} rx={6} />
            <text x={LEFT + b.from * COL + 8} y={cy(Math.min(...b.wires)) - 20} className="if-label">
              if {condText(b.op.cond, circuit.bits)}
            </text>
          </g>
        ))}
        {layout.ops.map((p) => {
          const inserted = p.op.origin?.kind === "inserted" || p.op.origin?.kind === "decomposed";
          const isSel = kind === "physical" && selectedPath?.join() === p.path.join();
          return (
            <g
              key={p.path.join()}
              className={`gate-g ${inserted ? "inserted" : ""} ${isSel ? "selected" : ""} ${p.branch === "else" ? "else" : ""}`}
              role="button"
              tabIndex={0}
              onClick={() => {
                if (kind === "physical") selectPath(p.path);
                reveal(p.op.span ? { start: p.op.span.start, end: p.op.span.end } : null);
              }}
            >
              <OpGlyph op={p.op} x={cx(p.column)} wires={p.wires} cy={cy} />
            </g>
          );
        })}
      </svg>
    </div>
  );
}

function OpGlyph({ op, x, wires, cy }: { op: Op; x: number; wires: number[]; cy: (w: number) => number }) {
  if (op.op === "gate" && (op.gate === "cx" || op.gate === "cz") && wires.length === 2) {
    const [c, tgt] = wires as [number, number];
    return (
      <>
        <line className="link" x1={x} x2={x} y1={cy(c)} y2={cy(tgt)} />
        <circle className="dot" cx={x} cy={cy(c)} r={4.5} />
        {op.gate === "cx" ? (
          <g className="target">
            <circle cx={x} cy={cy(tgt)} r={10} />
            <line x1={x - 10} x2={x + 10} y1={cy(tgt)} y2={cy(tgt)} />
            <line x1={x} x2={x} y1={cy(tgt) - 10} y2={cy(tgt) + 10} />
          </g>
        ) : (
          <circle className="dot" cx={x} cy={cy(tgt)} r={4.5} />
        )}
        <title>{opLabel(op)}</title>
      </>
    );
  }
  if (op.op === "gate" && op.gate === "swap" && wires.length === 2) {
    const [a, b] = wires as [number, number];
    const X = (y: number) => <path className="swap" d={`M ${x - 6} ${y - 6} L ${x + 6} ${y + 6} M ${x - 6} ${y + 6} L ${x + 6} ${y - 6}`} />;
    return (
      <>
        <line className="link" x1={x} x2={x} y1={cy(a)} y2={cy(b)} />
        {X(cy(a))}
        {X(cy(b))}
        <title>swap</title>
      </>
    );
  }
  if (op.op === "configure" && wires.length === 2) {
    const [a, b] = wires as [number, number];
    return (
      <>
        <line className="link configure" x1={x} x2={x} y1={cy(a)} y2={cy(b)} />
        <rect className="box configure" x={x - 15} y={(cy(a) + cy(b)) / 2 - 10} width={30} height={20} rx={4} />
        <text className="box-text" x={x} y={(cy(a) + cy(b)) / 2 + 4}>
          {op.on ? "on" : "off"}
        </text>
        <title>{`configure ${a} ↔ ${b} ${op.on ? "on" : "off"}`}</title>
      </>
    );
  }
  const w = wires[0] ?? 0;
  const y = cy(w);
  const label = op.op === "measure" ? "M" : op.op === "reset" ? "|0⟩" : op.op === "discard" ? "✕" : opLabel(op);
  const wide = Math.max(28, label.length * 7.5 + 10);
  return (
    <>
      <rect className={`box box-${op.op}`} x={x - wide / 2} y={y - 13} width={wide} height={26} rx={5} />
      <text className="box-text" x={x} y={y + 4}>
        {label}
      </text>
      <title>{op.op === "measure" ? `measure → bit ${op.bit}` : opLabel(op)}</title>
    </>
  );
}

const BIN: Record<string, string> = { add: "+", sub: "-", mul: "*", div: "/", eq: "==", ne: "!=", le: "<=", ge: ">=", lt: "<", gt: ">", and: "&&", or: "||" };

/** Classical condition as source-like text, naming bits as the circuit does. */
export function condText(c: Op["cond"], bits: string[]): string {
  if (!c) return "";
  const v = c as Record<string, unknown>;
  const sub = (e: unknown) => condText(e as Op["cond"], bits);
  switch (v.k) {
    case "int":
    case "bool":
      return String(v.v);
    case "bit":
      return bits[v.bit as number] ?? `b${v.bit as number}`;
    case "reg":
      return `[${(v.bits as number[]).map((b) => bits[b] ?? `b${b}`).join(", ")}]`;
    case "unary":
      return `${v.op === "not" ? "!" : "-"}${sub(v.e)}`;
    case "binary":
      return `${sub(v.a)} ${BIN[v.op as string] ?? String(v.op)} ${sub(v.b)}`;
    default:
      return "…";
  }
}
