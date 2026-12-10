// The architecture-synthesis explorer: every evaluated candidate, the Pareto
// view, why the selected plan won, and a what-if on the objective order.
import { ArrowDown, ArrowUp, CircleCheck, CircleHelp, CircleX, ShieldCheck } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import type { Candidate } from "../engine/schemas";
import { formatTime } from "../lib/format";
import { utf16Offset } from "../lib/positions";
import { explainChoice, metricValue, paretoFront } from "../lib/plan";
import { prefers } from "../lib/rewrite";
import { useStudio } from "../state/store";
import { Badge, NeedsBuild, Rich, Section } from "../ui/common";

const W = 420;
const H = 220;
const M = { l: 52, r: 16, t: 14, b: 36 };

export function StrategiesPanel() {
  const build = useStudio((s) => s.build);
  if (!build?.synthesis.plan) return <NeedsBuild />;
  return <Explorer />;
}

function Explorer() {
  const { t } = useTranslation();
  const syn = useStudio((s) => s.build!.synthesis);
  const verdict = useStudio((s) => s.build!.verification?.verdict);
  const selected = syn.plan!.candidate;
  const all = syn.alternatives;
  const [hover, setHover] = useState<number | null>(null);

  const yMetric = all.some((c) => c.metrics.latency !== null) ? "latency" : "depth";
  const xOf = (c: Candidate) => c.metrics.two_qubit_gates;
  const yOf = (c: Candidate) => metricValue(c.metrics, yMetric);
  const front = useMemo(() => paretoFront(all.filter((c) => c.status !== "rejected"), xOf, yOf), [all, yMetric]); // eslint-disable-line react-hooks/exhaustive-deps

  const finite = all.filter((c) => Number.isFinite(yOf(c)));
  const [x0, x1] = extent(all.map(xOf));
  const [y0, y1] = extent(finite.map(yOf));
  const sx = (v: number) => M.l + ((v - x0) / (x1 - x0 || 1)) * (W - M.l - M.r);
  const sy = (v: number) => H - M.b - ((v - y0) / (y1 - y0 || 1)) * (H - M.t - M.b);
  const fmtY = (v: number) => (yMetric === "latency" ? formatTime(v) : String(v));

  const choice = explainChoice(all, selected, syn.objectives);
  const frontLine = [...front].sort((a, b) => xOf(a) - xOf(b) || yOf(b) - yOf(a)).filter((c) => Number.isFinite(yOf(c)));

  return (
    <div className="strategies">
      <Section
        title={t("strategies.pareto")}
        aside={
          <span className="muted small">
            x: {t("strategies.xAxis")} · y: {t(yMetric === "latency" ? "strategies.yLatency" : "strategies.yDepth")}
          </span>
        }
      >
        <svg className="chart" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("strategies.pareto")}>
          {ticks(x0, x1).map((v) => (
            <g key={`x${v}`}>
              <line className="grid" x1={sx(v)} x2={sx(v)} y1={M.t} y2={H - M.b} />
              <text className="axis" x={sx(v)} y={H - M.b + 16} textAnchor="middle">
                {v}
              </text>
            </g>
          ))}
          {[y0, (y0 + y1) / 2, y1].map((v, i) => (
            <g key={`y${i}`}>
              <line className="grid" x1={M.l} x2={W - M.r} y1={sy(v)} y2={sy(v)} />
              <text className="axis" x={M.l - 6} y={sy(v) + 4} textAnchor="end">
                {fmtY(Math.round(v))}
              </text>
            </g>
          ))}
          {frontLine.length > 1 && <polyline className="front" points={frontLine.map((c) => `${sx(xOf(c))},${sy(yOf(c))}`).join(" ")} />}
          {finite.map((c) => {
            const isSel = c.id === selected.id;
            const shape = c.status === "rejected" ? "rejected" : front.has(c) ? "front" : "dominated";
            return (
              <g key={c.id} transform={`translate(${sx(xOf(c))} ${sy(yOf(c))})`} onPointerEnter={() => setHover(c.id)} onPointerLeave={() => setHover(null)}>
                {c.status === "rejected" ? (
                  <path className={`pt ${shape}`} d="M -5 -5 L 5 5 M -5 5 L 5 -5" />
                ) : (
                  <circle className={`pt ${shape} ${hover === c.id ? "hover" : ""}`} r={isSel ? 7 : 5} />
                )}
                {isSel && <circle className="pt-ring" r={12} />}
                <title>{`#${c.id} ${c.policy_label}: ${xOf(c)} · ${fmtY(yOf(c))} — ${t(`strategies.${c.status}`)}`}</title>
              </g>
            );
          })}
        </svg>
      </Section>

      <Section title={t("strategies.why")}>
        <p className="why">
          {choice.kind === "only" && t("strategies.whyOnly")}
          {choice.kind === "winner" && (
            <Rich
              text={t("strategies.whyWinner", {
                n: choice.admissible,
                metric: choice.metric,
                value: choice.metric === "latency" && typeof choice.value === "number" ? formatTime(choice.value) : String(choice.value),
                tie: choice.tied.length ? t("strategies.whyTie", { tied: choice.tied.join(", ") }) : "",
              })}
            />
          )}
          {choice.kind === "tie" && t("strategies.whyTieAll")}
          {choice.kind !== "only" && choice.equivalent > 0 && <> {t("strategies.whyEquivalent", { count: choice.equivalent })}</>}
        </p>
        <p className="muted small">{t("strategies.onlySelectedVerified")}</p>
      </Section>

      <Section title={t("strategies.candidates")}>
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>#</th>
                <th>{t("strategies.policy")}</th>
                <th>2q</th>
                <th>{t("strategies.yLatency")}</th>
                <th>{t("strategies.yDepth")}</th>
                <th>swap</th>
                <th>cfg</th>
                <th>{t("strategies.status")}</th>
              </tr>
            </thead>
            <tbody>
              {all.map((c) => (
                <tr key={c.id} className={`${c.id === selected.id ? "selected" : ""} ${hover === c.id ? "hover" : ""}`} onPointerEnter={() => setHover(c.id)} onPointerLeave={() => setHover(null)}>
                  <td>{c.id}</td>
                  <td>
                    <code>{c.policy_label}</code>
                  </td>
                  <td className="num">{c.metrics.two_qubit_gates}</td>
                  <td className="num">{formatTime(c.metrics.latency)}</td>
                  <td className="num">{c.metrics.depth}</td>
                  <td className="num">{c.metrics.swaps ?? "—"}</td>
                  <td className="num">{c.metrics.configures}</td>
                  <td>
                    {c.id === selected.id ? (
                      <Badge tone={verdict === "verified" ? "ok" : "warn"} icon={<ShieldCheck size={13} />}>
                        {t("strategies.selected")} · {t(verdict === "verified" ? "strategies.verified" : "strategies.notVerified")}
                      </Badge>
                    ) : (
                      <StatusBadge status={c.status} />
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Section>

      <WhatIf />
    </div>
  );
}

function StatusBadge({ status }: { status: Candidate["status"] }) {
  const { t } = useTranslation();
  if (status === "accepted") return <Badge tone="muted" icon={<CircleCheck size={13} />}>{t("strategies.accepted")}</Badge>;
  if (status === "rejected") return <Badge tone="err" icon={<CircleX size={13} />}>{t("strategies.rejected")}</Badge>;
  return <Badge tone="warn" icon={<CircleHelp size={13} />}>{t("strategies.inconclusive")}</Badge>;
}

/** Reorder the deployment's `prefer` rules (rewriting the source) and rebuild. */
function WhatIf() {
  const { t } = useTranslation();
  const source = useStudio((s) => s.source);
  const deploy = useStudio((s) => s.analysis?.check.deploys.find((d) => d.id === s.deploy));
  const reorder = useStudio((s) => s.reorderObjectives);
  const synthesize = useStudio((s) => s.synthesize);
  const current = useMemo(() => {
    if (!deploy) return [];
    const block = { from: utf16Offset(source, deploy.range.start_byte), to: utf16Offset(source, deploy.range.end_byte) };
    return prefers(source, block).map((p) => p.metric);
  }, [source, deploy]);
  const [order, setOrder] = useState<string[] | null>(null);
  const shown = order && order.length === current.length ? order : current;
  const changed = shown.join() !== current.join();
  const move = (i: number, d: -1 | 1) => {
    const next = [...shown];
    [next[i], next[i + d]] = [next[i + d]!, next[i]!];
    setOrder(next);
  };

  return (
    <Section title={t("strategies.whatIf")}>
      {current.length === 0 ? (
        <p className="muted">
          <Rich text={t("strategies.noPrefers")} />
        </p>
      ) : (
        <>
          <p className="muted small">
            <Rich text={t("strategies.whatIfHelp")} />
          </p>
          <ol className="reorder">
            {shown.map((m, i) => (
              <li key={m}>
                <code>prefer minimize {m};</code>
                <span className="reorder-actions">
                  <button type="button" className="icon-btn" disabled={i === 0} onClick={() => move(i, -1)} aria-label={`${m} ↑`}>
                    <ArrowUp size={14} />
                  </button>
                  <button type="button" className="icon-btn" disabled={i === shown.length - 1} onClick={() => move(i, 1)} aria-label={`${m} ↓`}>
                    <ArrowDown size={14} />
                  </button>
                </span>
              </li>
            ))}
          </ol>
          <div className="row">
            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={!changed}
              onClick={() => {
                reorder(shown);
                setOrder(null);
                void synthesize();
              }}
            >
              {t("actions.rebuild")}
            </button>
            <button type="button" className="btn btn-ghost btn-sm" disabled={!changed} onClick={() => setOrder(null)}>
              {t("actions.reset")}
            </button>
          </div>
        </>
      )}
    </Section>
  );
}

function extent(v: number[]): [number, number] {
  if (v.length === 0) return [0, 1];
  const lo = Math.min(...v);
  const hi = Math.max(...v);
  return lo === hi ? [lo - 1, hi + 1] : [lo, hi];
}

function ticks(lo: number, hi: number): number[] {
  const step = Math.max(1, Math.ceil((hi - lo) / 6));
  const out: number[] = [];
  for (let v = Math.ceil(lo); v <= hi; v += step) out.push(v);
  return out;
}
