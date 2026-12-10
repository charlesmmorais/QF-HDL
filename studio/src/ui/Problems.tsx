import { CircleAlert, Info, Lightbulb, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { Diagnostic } from "../engine/schemas";
import { useStudio } from "../state/store";

/** Stable fallback: a selector must not return a fresh `[]` on every read. */
const NO_DIAGNOSTICS: readonly Diagnostic[] = [];

export function Problems() {
  const { t } = useTranslation();
  const diagnostics = useStudio((s) => s.analysis?.check.diagnostics ?? NO_DIAGNOSTICS);
  const reveal = useStudio((s) => s.reveal);
  const explain = useStudio((s) => s.explain);

  if (diagnostics.length === 0) {
    return <p className="problems-empty muted small">{t("empty.noProblems")}</p>;
  }
  return (
    <ul className="problems" aria-label={t("panels.problems")}>
      {diagnostics.map((d, i) => {
        const r = d.range ?? d.labels.find((l) => l.primary)?.range;
        const Icon = d.severity === "error" ? CircleAlert : d.severity === "warning" ? TriangleAlert : d.severity === "hint" ? Lightbulb : Info;
        return (
          <li key={`${d.code}-${i}`} className={`problem sev-${d.severity}`}>
            <button type="button" className="problem-main" onClick={() => r && reveal({ start: r.start_byte, end: r.end_byte })}>
              <Icon size={14} aria-label={d.severity} />
              <span className="problem-msg">{d.message}</span>
              {r && <span className="muted small">{t("status.position", { line: r.start.line + 1, col: r.start.character + 1 })}</span>}
            </button>
            <button type="button" className="code-chip" onClick={() => void explain(d.code)} title={t("actions.explain")}>
              {d.code}
            </button>
          </li>
        );
      })}
    </ul>
  );
}
