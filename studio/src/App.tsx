import { Activity, BarChart3, Boxes, CircleAlert, Clock, GitCompareArrows, Network, ShieldCheck, TriangleAlert, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState, type ComponentType } from "react";
import { useTranslation } from "react-i18next";

import { Editor } from "./editor/Editor";
import { LearnDrawer } from "./learn/LearnDrawer";
import { CircuitPanel } from "./panels/CircuitPanel";
import { EvidencePanel } from "./panels/EvidencePanel";
import { FabricPanel } from "./panels/FabricPanel";
import { InspectorPanel } from "./panels/InspectorPanel";
import { MeasurementPanel } from "./panels/MeasurementPanel";
import { StrategiesPanel } from "./panels/StrategiesPanel";
import { TimelinePanel } from "./panels/TimelinePanel";
import { selectStale, useStudio, type PanelId } from "./state/store";
import { installShortcuts } from "./ui/commands";
import { DiscardDialog, ExplanationDialog, ExportDialog } from "./ui/Dialogs";
import { Palette } from "./ui/Palette";
import { Problems } from "./ui/Problems";
import { Toolbar } from "./ui/Toolbar";

const PANELS: { id: PanelId; icon: ComponentType<{ size?: number }>; view: ComponentType }[] = [
  { id: "fabric", icon: Network, view: FabricPanel },
  { id: "strategies", icon: Boxes, view: StrategiesPanel },
  { id: "timeline", icon: Clock, view: TimelinePanel },
  { id: "circuit", icon: GitCompareArrows, view: CircuitPanel },
  { id: "inspector", icon: Activity, view: InspectorPanel },
  { id: "measurement", icon: BarChart3, view: MeasurementPanel },
  { id: "evidence", icon: ShieldCheck, view: EvidencePanel },
];

const SPLIT_KEY = "qf.studio.split";

export function App() {
  const { t } = useTranslation();
  const theme = useStudio((s) => s.theme);
  const panel = useStudio((s) => s.panel);
  const setPanel = useStudio((s) => s.setPanel);
  const [cursor, setCursor] = useState({ line: 1, col: 1 });
  const onCursor = useCallback((line: number, col: number) => setCursor({ line, col }), []);
  const [split, setSplit] = useState(() => Number(localStorage.getItem(SPLIT_KEY)) || 0.46);
  const main = useRef<HTMLDivElement>(null);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  useEffect(() => installShortcuts(), []);

  const startResize = (e: React.PointerEvent) => {
    const box = main.current!.getBoundingClientRect();
    const move = (ev: PointerEvent) => setSplit(Math.min(0.75, Math.max(0.25, (ev.clientX - box.left) / box.width)));
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setSplit((v) => (localStorage.setItem(SPLIT_KEY, String(v)), v));
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    e.preventDefault();
  };

  const Active = PANELS.find((p) => p.id === panel)!.view;

  return (
    <div className="app">
      <Toolbar />
      <div className="main" ref={main} style={{ gridTemplateColumns: `${split}fr 6px ${1 - split}fr` }}>
        <section className="left">
          <Editor onCursor={onCursor} />
          <div className="problems-pane">
            <header className="pane-head">
              <h2>{t("panels.problems")}</h2>
            </header>
            <Problems />
          </div>
        </section>
        <div
          className="splitter"
          role="separator"
          aria-orientation="vertical"
          aria-valuenow={Math.round(split * 100)}
          aria-valuemin={25}
          aria-valuemax={75}
          tabIndex={0}
          onPointerDown={startResize}
          onKeyDown={(e) => {
            if (e.key === "ArrowLeft") setSplit((v) => Math.max(0.25, v - 0.02));
            if (e.key === "ArrowRight") setSplit((v) => Math.min(0.75, v + 0.02));
          }}
        />
        <section className="right">
          <nav className="tabs" role="tablist" aria-label="Panels">
            {PANELS.map(({ id, icon: Icon }, i) => (
              <button key={id} type="button" role="tab" id={`tab-${id}`} aria-selected={panel === id} aria-controls="panel" className={panel === id ? "active" : ""} onClick={() => setPanel(id)} title={`Alt+${i + 1}`}>
                <Icon size={15} />
                <span>{t(`panels.${id}`)}</span>
              </button>
            ))}
          </nav>
          <StaleBanner />
          <div className="panel" id="panel" role="tabpanel" aria-labelledby={`tab-${panel}`}>
            <Active />
          </div>
        </section>
        <LearnDrawer />
      </div>
      <StatusBar line={cursor.line} col={cursor.col} />
      <Palette />
      <ExplanationDialog />
      <ExportDialog />
      <DiscardDialog />
      <Notices />
    </div>
  );
}

function StaleBanner() {
  const { t } = useTranslation();
  const stale = useStudio(selectStale);
  if (!stale) return null;
  return (
    <p className="banner banner-warn stale" role="status">
      <TriangleAlert size={14} aria-hidden /> {t("status.stale")}
    </p>
  );
}

function StatusBar({ line, col }: { line: number; col: number }) {
  const { t } = useTranslation();
  const info = useStudio((s) => s.engineInfo);
  const busy = useStudio((s) => s.busy);
  const errors = useStudio((s) => s.analysis?.check.errors ?? 0);
  const warnings = useStudio((s) => s.analysis?.check.warnings ?? 0);
  return (
    <footer className="statusbar" role="status" aria-live="polite">
      <span className={`engine engine-${info?.kind ?? "none"}`}>
        <span className="dot" />
        {info ? (info.kind === "native" ? `${t("status.engineNative")} ${info.version}` : t("status.engineReplay")) : "…"}
      </span>
      <span className={errors ? "err" : "muted"}>
        <CircleAlert size={13} aria-hidden /> {t("status.errors", { count: errors })}
      </span>
      <span className={warnings ? "warn" : "muted"}>
        <TriangleAlert size={13} aria-hidden /> {t("status.warnings", { count: warnings })}
      </span>
      <span className="grow">{busy ? <span className="spinner-text">{t(`status.${busy}`)}</span> : t("status.ready")}</span>
      <span>{t("status.position", { line, col })}</span>
      <span>QF-HDL 0.1 · UTF-8</span>
    </footer>
  );
}

function Notices() {
  const notices = useStudio((s) => s.notices);
  const dismiss = useStudio((s) => s.dismiss);
  return (
    <div className="notices" aria-live="assertive">
      {notices.map((n) => (
        <div key={n.id} className={`notice notice-${n.kind}`} role={n.kind === "error" ? "alert" : "status"}>
          <div>
            <strong>{n.title}</strong>
            {n.detail && <p>{n.detail}</p>}
          </div>
          <button type="button" className="icon-btn" onClick={() => dismiss(n.id)} aria-label="×">
            <X size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}
