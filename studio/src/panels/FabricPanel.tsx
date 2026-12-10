// The fabric as a graph with the plan's placement. Dragging a qubit onto
// another site rewrites its `place` rule in the source and re-synthesizes.
import { useMemo, useRef, useState, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";

import { formatTime } from "../lib/format";
import { useStudio } from "../state/store";
import { NeedsBuild, Rich } from "../ui/common";

const UNIT = 92;
const PAD = 56;
const R = 22;

interface Token {
  logical: string;
  port: string | undefined;
  site: number;
  finalSite: number;
}

export function FabricPanel() {
  const { t } = useTranslation();
  const view = useStudio((s) => s.fabricView);
  const build = useStudio((s) => s.build);
  const selectedPath = useStudio((s) => s.selectedPath);
  const place = useStudio((s) => s.place);
  const synthesize = useStudio((s) => s.synthesize);
  const svgRef = useRef<SVGSVGElement>(null);
  const [drag, setDrag] = useState<{ token: Token; x: number; y: number } | null>(null);

  const geometry = useMemo(() => {
    if (!view) return null;
    const pts = view.layout.points;
    const minX = Math.min(...pts.map((p) => p.x));
    const minY = Math.min(...pts.map((p) => p.y));
    const xy = pts.map((p) => ({ x: PAD + (p.x - minX) * UNIT, y: PAD + (p.y - minY) * UNIT }));
    const width = Math.max(...xy.map((p) => p.x)) + PAD;
    const height = Math.max(...xy.map((p) => p.y)) + PAD;
    return { xy, width, height };
  }, [view]);

  const plan = build?.synthesis.plan ?? null;
  const tokens: Token[] = useMemo(() => {
    if (!plan || !build) return [];
    const ports = new Map(build.synthesis.logical.qubits.map((q) => [q.name, q.port]));
    return Object.entries(plan.initial_map).map(([logical, site]) => ({
      logical,
      port: ports.get(logical),
      site,
      finalSite: plan.final_map[logical] ?? site,
    }));
  }, [plan, build]);

  // Couplers the plan switches on, and the route of the selected operation.
  const switchedOn = useMemo(() => {
    const on = new Set<string>();
    const walk = (ops: NonNullable<typeof plan>["circuit"]["ops"]) => {
      for (const op of ops) {
        if (op.op === "configure" && op.on && op.a !== undefined && op.b !== undefined) on.add(key(op.a, op.b));
        if (op.op === "if") {
          walk(op.then_ops ?? []);
          walk(op.else_ops ?? []);
        }
      }
    };
    if (plan) walk(plan.circuit.ops);
    return on;
  }, [plan]);

  const route = useMemo(() => {
    if (!plan || !selectedPath) return new Set<string>();
    const slot = plan.schedule.slots.find((s) => s.path.join() === selectedPath.join());
    const use = slot?.logical !== undefined ? plan.strategies.find((u) => u.logical_op === slot.logical) : undefined;
    const path = use?.path ?? [];
    return new Set(path.slice(1).map((b, i) => key(path[i]!, b)));
  }, [plan, selectedPath]);

  if (!view || !geometry || !plan) return <NeedsBuild />;
  const f = view.fabric;
  const { xy, width, height } = geometry;

  const toSvg = (e: PointerEvent) => {
    const box = svgRef.current!.getBoundingClientRect();
    return { x: ((e.clientX - box.left) / box.width) * width, y: ((e.clientY - box.top) / box.height) * height };
  };
  const nearest = (x: number, y: number) => {
    let best = -1;
    let dist = Infinity;
    xy.forEach((p, i) => {
      const d = Math.hypot(p.x - x, p.y - y);
      if (d < dist) [best, dist] = [i, d];
    });
    return dist < UNIT * 0.6 ? best : -1;
  };
  const drop = (e: PointerEvent) => {
    if (!drag) return;
    const { x, y } = toSvg(e);
    const site = nearest(x, y);
    setDrag(null);
    if (site >= 0 && site !== drag.token.site && drag.token.port) {
      place(drag.token.port, site);
      void synthesize();
    }
  };

  const occupied = new Map(tokens.map((tk) => [tk.site, tk]));
  const timing = Object.entries(f.durations);

  return (
    <div className="fabric-panel">
      <div className="panel-toolbar">
        <strong>{f.name}</strong>
        <span className="muted">{t("fabric.sites", { count: f.sites })}</span>
        <span className="legend">
          <svg width="28" height="10" aria-hidden>
            <line x1="2" y1="5" x2="26" y2="5" className="edge" />
          </svg>
          {t("fabric.legendEdge")}
          <svg width="28" height="10" aria-hidden>
            <line x1="2" y1="5" x2="26" y2="5" className="coupler" />
          </svg>
          {t("fabric.legendCoupler")}
        </span>
      </div>
      <svg
        ref={svgRef}
        className="fabric-svg"
        viewBox={`0 0 ${width} ${height}`}
        role="img"
        aria-label={`${f.name}: ${t("fabric.sites", { count: f.sites })}`}
        onPointerMove={(e) => drag && setDrag({ ...drag, ...toSvg(e) })}
        onPointerUp={drop}
        onPointerLeave={() => setDrag(null)}
      >
        {f.edges.map((e) => (
          <line
            key={`e${key(e.a, e.b)}`}
            className={`edge ${route.has(key(e.a, e.b)) ? "route" : ""}`}
            x1={xy[e.a]!.x}
            y1={xy[e.a]!.y}
            x2={xy[e.b]!.x}
            y2={xy[e.b]!.y}
          />
        ))}
        {f.couplers.map((c) => {
          const on = switchedOn.has(key(c.edge.a, c.edge.b));
          const [p, q] = [xy[c.edge.a]!, xy[c.edge.b]!];
          const bend = curve(p, q);
          return (
            <path key={`c${key(c.edge.a, c.edge.b)}`} className={`coupler ${on ? "on" : ""} ${route.has(key(c.edge.a, c.edge.b)) ? "route" : ""}`} d={bend}>
              <title>{`${c.edge.a} ↔ ${c.edge.b}: ${on ? t("fabric.couplerOn") : t("fabric.coupler")}`}</title>
            </path>
          );
        })}
        {xy.map((p, i) => (
          <g key={`s${i}`} className={`site ${drag && nearest(drag.x, drag.y) === i ? "target" : ""}`}>
            <circle cx={p.x} cy={p.y} r={R} />
            <text x={p.x} y={p.y + R + 16} className="site-label">
              {i}
            </text>
          </g>
        ))}
        {tokens.map((tk) => {
          const p = xy[tk.site]!;
          const dragging = drag?.token.logical === tk.logical;
          const moved = tk.finalSite !== tk.site;
          return (
            <g key={tk.logical}>
              {moved && (
                <line className="moved" x1={p.x} y1={p.y} x2={xy[tk.finalSite]!.x} y2={xy[tk.finalSite]!.y} markerEnd="url(#arrow)" />
              )}
              <g
                className={`qubit ${tk.port ? "draggable" : ""} ${dragging ? "dragging" : ""}`}
                transform={`translate(${dragging ? drag.x : p.x} ${dragging ? drag.y : p.y})`}
                tabIndex={0}
                role="button"
                aria-label={`${tk.logical} → ${tk.site}`}
                onPointerDown={(e) => {
                  if (!tk.port) return;
                  (e.target as Element).setPointerCapture?.(e.pointerId);
                  setDrag({ token: tk, ...toSvg(e) });
                }}
                onKeyDown={(e) => {
                  if (!tk.port || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
                  const next = tk.site + (e.key === "ArrowRight" ? 1 : -1);
                  if (next >= 0 && next < f.sites && !occupied.has(next)) {
                    place(tk.port, next);
                    void synthesize();
                  }
                }}
              >
                <title>{tk.port ? `${tk.logical} (${tk.port}) — ${t("fabric.dragHint").replace(/`/g, "")}` : t("fabric.noPort").replace(/`/g, "")}</title>
                <circle r={R - 5} />
                <text y={4}>{tk.logical}</text>
              </g>
            </g>
          );
        })}
        <defs>
          <marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
            <path d="M 0 0 L 10 5 L 0 10 z" className="arrowhead" />
          </marker>
        </defs>
      </svg>
      <p className="hint">
        <Rich text={t("fabric.dragHint")} />
      </p>
      {timing.length > 0 && (
        <dl className="kv">
          {timing.map(([cap, ps]) => (
            <div key={cap}>
              <dt>{cap}</dt>
              <dd>
                {formatTime(ps)}
                {f.errors[cap] !== undefined && <span className="muted"> · ε {f.errors[cap]}</span>}
              </dd>
            </div>
          ))}
        </dl>
      )}
    </div>
  );
}

function key(a: number, b: number) {
  return a < b ? `${a}-${b}` : `${b}-${a}`;
}

/** A gentle arc so a coupler is visible even over a straight chain of edges. */
function curve(p: { x: number; y: number }, q: { x: number; y: number }) {
  const mx = (p.x + q.x) / 2;
  const my = (p.y + q.y) / 2;
  const dx = q.x - p.x;
  const dy = q.y - p.y;
  const len = Math.hypot(dx, dy) || 1;
  const k = Math.min(60, len * 0.25);
  return `M ${p.x} ${p.y} Q ${mx - (dy / len) * k} ${my + (dx / len) * k} ${q.x} ${q.y}`;
}
