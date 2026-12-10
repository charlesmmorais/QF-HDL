// Step-by-step state inspector over one seeded trajectory. This is simulator
// observation (effect O): it is labelled as such, because no physical device
// can show a state without disturbing it.
import { ChevronLeft, ChevronRight, Eye } from "lucide-react";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";

import type { QubitReport, Snapshot } from "../engine/schemas";
import { formatProb } from "../lib/format";
import { useStudio } from "../state/store";
import { NeedsRun, Section } from "../ui/common";

export function InspectorPanel() {
  const { t } = useTranslation();
  const run = useStudio((s) => s.run);
  const circuit = useStudio((s) => s.circuit);
  const step = useStudio((s) => s.step);
  const setStep = useStudio((s) => s.setStep);
  const reveal = useStudio((s) => s.reveal);

  const snap = run?.steps[step];
  useEffect(() => {
    reveal(snap?.span ? { start: snap.span.start, end: snap.span.end } : null);
  }, [snap, reveal]);

  if (!run || run.steps.length === 0 || !snap) return <NeedsRun />;
  const total = run.steps.length;
  const names = circuit?.circuit.qubits.map((q) => q.name) ?? snap.qubits.map((_, i) => `q${i}`);
  const bitNames = circuit?.circuit.bits ?? snap.bits.map((_, i) => `b${i}`);

  return (
    <div className="inspector">
      <p className="banner banner-info">
        <Eye size={15} aria-hidden /> {t("inspector.observe")}
      </p>
      <div className="stepper">
        <button type="button" className="icon-btn" onClick={() => setStep(Math.max(0, step - 1))} disabled={step === 0} aria-label="←">
          <ChevronLeft size={16} />
        </button>
        <input
          type="range"
          min={0}
          max={total - 1}
          value={step}
          onChange={(e) => setStep(Number(e.target.value))}
          aria-label={t("inspector.step", { n: step + 1, total })}
        />
        <button type="button" className="icon-btn" onClick={() => setStep(Math.min(total - 1, step + 1))} disabled={step === total - 1} aria-label="→">
          <ChevronRight size={16} />
        </button>
        <span className="step-label">
          {t("inspector.step", { n: step + 1, total })} · <code>{snap.label}</code>
        </span>
      </div>

      <Section title={t("inspector.bloch")} aside={<span className="muted small">{t("inspector.blochHelp")}</span>}>
        <div className="bloch-grid">
          {snap.qubits.map((q, i) => (
            <figure key={i} className={`bloch-card ${snap.alive[i] ? "" : "dead"}`}>
              <Bloch q={q} />
              <figcaption>
                <strong>{names[i]}</strong>
                {snap.alive[i] ? (
                  <span className="muted small">
                    {t("inspector.purity")} {q.purity.toFixed(3)} · {t("inspector.entropy")} {q.entropy.toFixed(3)} · P(1) {formatProb(q.p1)}
                  </span>
                ) : (
                  <span className="muted small">{t("inspector.discarded")}</span>
                )}
              </figcaption>
            </figure>
          ))}
        </div>
      </Section>

      {snap.concurrence && snap.qubits.length > 1 && (
        <Section title={t("inspector.concurrence")}>
          <Concurrence snap={snap} names={names} />
        </Section>
      )}

      {snap.amplitudes ? (
        <Section title={t("inspector.amplitudes")}>
          <Amplitudes amps={snap.amplitudes} n={snap.qubits.length} />
        </Section>
      ) : (
        snap.qubits.length > 8 && <p className="muted">{t("inspector.tooLarge")}</p>
      )}

      {snap.bits.length > 0 && (
        <Section title={t("inspector.bits")}>
          <div className="bits">
            {snap.bits.map((b, i) => (
              <span key={i} className={`bit ${b < 0 ? "unset" : ""}`}>
                <span className="muted small">{bitNames[i]}</span>
                <strong>{b < 0 ? "·" : b}</strong>
              </span>
            ))}
          </div>
        </Section>
      )}
    </div>
  );
}

/** Orthographic Bloch sphere: x toward the viewer (lower left), y right, z up. */
function Bloch({ q }: { q: QubitReport }) {
  const R = 46;
  const c = 60;
  const proj = (x: number, y: number, z: number) => ({ px: c + R * (y - 0.42 * x), py: c - R * (z - 0.24 * x) });
  const [x, y, z] = q.bloch;
  const tip = proj(x, y, z);
  const len = Math.hypot(x, y, z);
  const axes: [string, [number, number, number]][] = [
    ["x", [1, 0, 0]],
    ["y", [0, 1, 0]],
    ["|0⟩", [0, 0, 1]],
    ["|1⟩", [0, 0, -1]],
  ];
  return (
    <svg viewBox="0 0 120 120" className="bloch" role="img" aria-label={`Bloch (${x.toFixed(2)}, ${y.toFixed(2)}, ${z.toFixed(2)})`}>
      <circle cx={c} cy={c} r={R} className="sphere" />
      <ellipse cx={c} cy={c} rx={R} ry={R * 0.28} className="equator" />
      {axes.map(([label, [ax, ay, az]]) => {
        const p = proj(ax, ay, az);
        const lp = proj(ax * 1.22, ay * 1.22, az * 1.18);
        return (
          <g key={label}>
            <line x1={c} y1={c} x2={p.px} y2={p.py} className="axis-line" />
            <text x={lp.px} y={lp.py + 3} className="axis-label">
              {label}
            </text>
          </g>
        );
      })}
      <line x1={c} y1={c} x2={tip.px} y2={tip.py} className="vector" style={{ opacity: 0.35 + 0.65 * len }} />
      <circle cx={tip.px} cy={tip.py} r={4} className="vector-tip" />
    </svg>
  );
}

function Concurrence({ snap, names }: { snap: Snapshot; names: string[] }) {
  const m = snap.concurrence!;
  const n = m.length;
  const cell = 34;
  const left = 56;
  return (
    <svg className="heat" viewBox={`0 0 ${left + n * cell} ${20 + n * cell}`} style={{ maxWidth: left + n * cell }} role="img" aria-label="concurrence">
      {names.slice(0, n).map((nm, i) => (
        <g key={nm}>
          <text x={left - 6} y={20 + i * cell + cell / 2 + 4} textAnchor="end" className="axis">
            {nm}
          </text>
          <text x={left + i * cell + cell / 2} y={12} textAnchor="middle" className="axis">
            {nm}
          </text>
        </g>
      ))}
      {m.flatMap((row, i) =>
        row.map((_, j) => {
          const v = i < j ? m[i]![j]! : j < i ? m[j]![i]! : Number.NaN;
          return (
            <g key={`${i}-${j}`}>
              <rect x={left + j * cell + 1} y={20 + i * cell + 1} width={cell - 2} height={cell - 2} rx={4} className="heat-cell" style={{ fillOpacity: Number.isNaN(v) ? 0.04 : 0.08 + 0.92 * v }} />
              {!Number.isNaN(v) && (
                <text x={left + j * cell + cell / 2} y={20 + i * cell + cell / 2 + 4} textAnchor="middle" className={`heat-text ${v > 0.55 ? "on-strong" : ""}`}>
                  {v.toFixed(2)}
                </text>
              )}
            </g>
          );
        }),
      )}
    </svg>
  );
}

function Amplitudes({ amps, n }: { amps: [number, number][]; n: number }) {
  const shown = amps.map((a, i) => ({ i, a, p: a[0] * a[0] + a[1] * a[1] })).filter((x) => x.p > 1e-10);
  const max = Math.max(...shown.map((x) => x.p), 1e-12);
  return (
    <ul className="amps">
      {shown.map(({ i, a, p }) => {
        const phase = Math.atan2(a[1], a[0]);
        const hue = ((phase / (2 * Math.PI)) * 360 + 360) % 360;
        // Basis label, qubit 0 leftmost (little-endian index).
        const label = Array.from({ length: n }, (_, k) => ((i >> k) & 1).toString()).join("");
        return (
          <li key={i}>
            <code>|{label}⟩</code>
            <span className="amp-bar">
              <span style={{ width: `${(p / max) * 100}%`, background: `hsl(${hue} 70% 55%)` }} />
            </span>
            <span className="num small">
              {formatProb(p)} · φ {(phase / Math.PI).toFixed(2)}π
            </span>
          </li>
        );
      })}
    </ul>
  );
}
