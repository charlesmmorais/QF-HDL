import { Check, Copy } from "lucide-react";
import { useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { useTranslation } from "react-i18next";

import { useStudio } from "../state/store";

export function Empty({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="empty">
      <p>{children}</p>
      {action}
    </div>
  );
}

export function Section({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className="section">
      <header className="section-head">
        <h3>{title}</h3>
        {aside}
      </header>
      {children}
    </section>
  );
}

export type Tone = "ok" | "warn" | "err" | "info" | "muted" | "accent";

/** A status label: always icon + text, never color alone. */
export function Badge({ tone, icon, children }: { tone: Tone; icon?: ReactNode; children: ReactNode }) {
  return (
    <span className={`badge badge-${tone}`}>
      {icon}
      {children}
    </span>
  );
}

export function CopyButton({ text, label }: { text: string; label?: string }) {
  const { t } = useTranslation();
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      className="btn btn-ghost btn-sm"
      onClick={() => {
        void navigator.clipboard.writeText(text).then(() => {
          setDone(true);
          setTimeout(() => setDone(false), 1500);
        });
      }}
      aria-label={label ?? t("actions.copy")}
    >
      {done ? <Check size={14} /> : <Copy size={14} />}
      {done ? t("actions.copied") : (label ?? t("actions.copy"))}
    </button>
  );
}

/** Text with `code` spans rendered as <code>. */
export function Rich({ text }: { text: string }) {
  const parts = text.split(/(`[^`]+`)/g);
  return (
    <>
      {parts.map((p, i) => (p.startsWith("`") && p.endsWith("`") ? <code key={i}>{p.slice(1, -1)}</code> : <span key={i}>{p}</span>))}
    </>
  );
}

/** Empty state for panels that need a synthesis result. */
export function NeedsBuild() {
  const { t } = useTranslation();
  const hasDeploy = useStudio((s) => (s.analysis?.check.deploys.length ?? 0) > 0);
  const errors = useStudio((s) => s.analysis?.check.errors ?? 0);
  const synthesize = useStudio((s) => s.synthesize);
  if (errors > 0) return <Empty>{t("empty.fixErrors")}</Empty>;
  if (!hasDeploy) return <Empty>{<Rich text={t("empty.noDeploy")} />}</Empty>;
  return (
    <Empty
      action={
        <button type="button" className="btn btn-primary" onClick={() => void synthesize()}>
          {t("actions.build")}
        </button>
      }
    >
      {t("empty.noBuild")}
    </Empty>
  );
}

/** Empty state for panels that need a simulation result. */
export function NeedsRun() {
  const { t } = useTranslation();
  const errors = useStudio((s) => s.analysis?.check.errors ?? 0);
  const hasModule = useStudio((s) => s.module !== null);
  const simulate = useStudio((s) => s.simulate);
  if (errors > 0) return <Empty>{t("empty.fixErrors")}</Empty>;
  return (
    <Empty
      action={
        hasModule ? (
          <button type="button" className="btn btn-primary" onClick={() => void simulate()}>
            {t("actions.run")}
          </button>
        ) : undefined
      }
    >
      {t("empty.noRun")}
    </Empty>
  );
}

/** Live pixel width of an element, so charts draw at 1:1 instead of scaling text. */
export function useWidth<T extends HTMLElement>(fallback = 640): [RefObject<T | null>, number] {
  const ref = useRef<T>(null);
  const [width, setWidth] = useState(fallback);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(([entry]) => entry && setWidth(Math.max(320, Math.floor(entry.contentRect.width))));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, width];
}
