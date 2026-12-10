// Gantt chart of the physical schedule: one row per site, the critical path
// outlined, compiler-inserted operations hatched, conditional ones dashed.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";

import { formatTime } from "../lib/format";
import { criticalSlots, opAt } from "../lib/plan";
import { useStudio } from "../state/store";
import { NeedsBuild, useWidth } from "../ui/common";

const ROW = 30;
const LEFT = 64;

export function TimelinePanel() {
  const { t } = useTranslation();
  const plan = useStudio((s) => s.build?.synthesis.plan ?? null);
  const selectedPath = useStudio((s) => s.selectedPath);
  const selectPath = useStudio((s) => s.selectPath);
  const reveal = useStudio((s) => s.reveal);
  const [box, W] = useWidth<HTMLDivElement>();

  const model = useMemo(() => {
    if (!plan) return null;
    const { slots, makespan } = plan.schedule;
    const sites = [...new Set(slots.flatMap((s) => s.sites))].sort((a, b) => a - b);
    return { slots, makespan, sites, critical: criticalSlots(slots, makespan) };
  }, [plan]);

  if (!plan || !model) return <div ref={box}><NeedsBuild /></div>;
  const { slots, makespan, sites, critical } = model;
  const unit = plan.schedule.unit;
  const sx = (v: number) => LEFT + (v / (makespan || 1)) * (W - LEFT - 24);
  const height = sites.length * ROW + 34;
  const fmt = (v: number) => (unit ? String(v) : formatTime(v));
  const ticks = Array.from({ length: 6 }, (_, i) => Math.round((makespan * i) / 5));

  return (
    <div className="timeline" ref={box}>
      <div className="panel-toolbar">
        <strong>{t("timeline.makespan", { time: fmt(makespan) })}</strong>
        <span className="legend">
          <span className="swatch swatch-critical" /> {t("timeline.critical")}
          <span className="swatch swatch-inserted" /> {t("timeline.inserted")}
          <span className="swatch swatch-conditional" /> {t("timeline.conditional")}
        </span>
      </div>
      {unit && <p className="hint">{t("timeline.unitDurations")}</p>}
      <svg className="gantt" width={W} height={height} viewBox={`0 0 ${W} ${height}`} role="img" aria-label={t("panels.timeline")}>
        <defs>
          <pattern id="hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <line x1="0" y1="0" x2="0" y2="6" className="hatch" />
          </pattern>
        </defs>
        {ticks.map((v) => (
          <g key={v}>
            <line className="grid" x1={sx(v)} x2={sx(v)} y1={0} y2={sites.length * ROW} />
            <text className="axis" x={sx(v)} y={sites.length * ROW + 16} textAnchor="middle">
              {fmt(v)}
            </text>
          </g>
        ))}
        {sites.map((site, r) => (
          <text key={site} className="row-label" x={8} y={r * ROW + ROW / 2 + 4}>
            {t("timeline.site", { n: site })}
          </text>
        ))}
        {slots.flatMap((s, i) =>
          s.sites.map((site) => {
            const r = sites.indexOf(site);
            const x = sx(s.start);
            const w = Math.max(3, sx(s.end) - x);
            const selected = selectedPath?.join() === s.path.join();
            const cls = ["bar", s.inserted ? "inserted" : "", s.conditional ? "conditional" : "", critical.has(i) ? "critical" : "", selected ? "selected" : ""].join(" ");
            return (
              <g
                key={`${i}-${site}`}
                className={cls}
                role="button"
                tabIndex={0}
                onClick={() => {
                  selectPath(s.path);
                  const span = opAt(plan.circuit.ops, s.path)?.span;
                  reveal(span ? { start: span.start, end: span.end } : null);
                }}
                onKeyDown={(e) => e.key === "Enter" && selectPath(s.path)}
              >
                <rect x={x} y={r * ROW + 4} width={w} height={ROW - 8} rx={4} />
                {s.inserted && <rect x={x} y={r * ROW + 4} width={w} height={ROW - 8} rx={4} fill="url(#hatch)" className="hatch-fill" />}
                {w > 30 && (
                  <text x={x + 6} y={r * ROW + ROW / 2 + 4} className="bar-label">
                    {s.label.length * 6.5 > w - 8 ? s.label.split(" ")[0] : s.label}
                  </text>
                )}
                <title>{`${s.label} · ${fmt(s.start)} → ${fmt(s.end)}${s.inserted ? ` · ${t("timeline.inserted")}` : ""}${s.conditional ? ` · ${t("timeline.conditional")}` : ""}`}</title>
              </g>
            );
          }),
        )}
      </svg>
    </div>
  );
}
