// Sampled outcomes against the exact distribution: frequencies with 95%
// Wilson intervals, exact probabilities as marks, and a χ² goodness-of-fit
// test — never an equality check on frequencies (manuscript §14.1).
import { CircleCheck, TriangleAlert } from "lucide-react";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";

import { formatProb } from "../lib/format";
import { chiSquare, wilson } from "../lib/stats";
import { useStudio } from "../state/store";
import { Badge, NeedsRun, Section } from "../ui/common";

const ALPHA = 0.01;
const MAX_ROWS = 32;

export function MeasurementPanel() {
  const { t } = useTranslation();
  const run = useStudio((s) => s.run);

  const model = useMemo(() => {
    if (!run) return null;
    const exact = run.exact ? Object.fromEntries(run.exact.outcomes) : null;
    const keys = [...new Set([...Object.keys(run.counts), ...Object.keys(exact ?? {})])];
    const rows = keys
      .map((k) => {
        const c = run.counts[k] ?? 0;
        return { key: k, count: c, freq: c / run.shots, ci: wilson(c, run.shots), exact: exact?.[k] };
      })
      .sort((a, b) => (b.exact ?? b.freq) - (a.exact ?? a.freq) || a.key.localeCompare(b.key));
    const test = exact ? chiSquare(run.counts, exact) : null;
    return { rows, test };
  }, [run]);

  if (!run || !model) return <NeedsRun />;
  const { rows, test } = model;
  const top = Math.max(...rows.map((r) => Math.max(r.ci[1], r.exact ?? 0)), 1e-9);

  return (
    <div className="measurement">
      <div className="panel-toolbar">
        <strong>{run.key_bits.join(" ")}</strong>
        <span className="muted">{t("measurement.shots", { count: run.shots, seed: run.seed })}</span>
        <span className="muted small">
          {run.backend} · {run.method}
        </span>
      </div>
      <Section title={t("panels.measurement")} aside={<span className="muted small">{t("measurement.interval")}</span>}>
        <ul className="histogram">
          {rows.slice(0, MAX_ROWS).map((r) => (
            <li key={r.key}>
              <code className="outcome">{r.key}</code>
              <span className="track" aria-hidden>
                <span className="bar" style={{ width: `${(r.freq / top) * 100}%` }} />
                <span className="ci" style={{ left: `${(r.ci[0] / top) * 100}%`, width: `${((r.ci[1] - r.ci[0]) / top) * 100}%` }} />
                {r.exact !== undefined && <span className="exact" style={{ left: `${(r.exact / top) * 100}%` }} />}
              </span>
              <span className="num small">
                {r.count} · {formatProb(r.freq)}
                {r.exact !== undefined && <span className="muted"> / {formatProb(r.exact)}</span>}
              </span>
            </li>
          ))}
        </ul>
        {rows.length > MAX_ROWS && <p className="muted small">+{rows.length - MAX_ROWS}</p>}
      </Section>
      <Section title={t("measurement.chi")}>
        {test ? (
          <div className="chi">
            <Badge tone={test.pValue >= ALPHA ? "ok" : "err"} icon={test.pValue >= ALPHA ? <CircleCheck size={13} /> : <TriangleAlert size={13} />}>
              {t(test.pValue >= ALPHA ? "measurement.consistent" : "measurement.inconsistent")}
            </Badge>
            <span className="num">
              {t("measurement.chiResult", {
                stat: Number.isFinite(test.statistic) ? test.statistic.toFixed(3) : "∞",
                df: test.df,
                p: test.pValue < 1e-4 ? test.pValue.toExponential(2) : test.pValue.toFixed(4),
              })}
            </span>
            {test.pooled > 0 && <span className="muted small">{t("measurement.pooled", { count: test.pooled })}</span>}
          </div>
        ) : (
          <p className="muted">{t("measurement.noExact")}</p>
        )}
      </Section>
      {run.notes.length > 0 && (
        <ul className="notes muted small">
          {run.notes.map((n) => (
            <li key={n}>{n}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
