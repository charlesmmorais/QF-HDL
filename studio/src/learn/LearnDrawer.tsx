import { BookOpen, CircleCheck, CircleX, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { useStudio } from "../state/store";
import { Rich } from "../ui/common";
import { LESSONS, grade, type Grade } from "./grade";

const PROGRESS_KEY = "qf.studio.learn";

function loadProgress(): Set<string> {
  try {
    return new Set(JSON.parse(localStorage.getItem(PROGRESS_KEY) ?? "[]") as string[]);
  } catch {
    return new Set();
  }
}

export function LearnDrawer() {
  const { t } = useTranslation();
  const open = useStudio((s) => s.learnOpen);
  const setLearn = useStudio((s) => s.setLearn);
  const engine = useStudio((s) => s.engine);
  const native = useStudio((s) => s.engineInfo?.kind === "native");
  const [index, setIndex] = useState(0);
  const [result, setResult] = useState<Grade | null>(null);
  const [checking, setChecking] = useState(false);
  const [done, setDone] = useState(loadProgress);

  if (!open) return null;
  const lesson = LESSONS[index]!;
  const key = (k: string) => t(`lessons.${lesson.id}.${k}`);

  const load = () => {
    const s = useStudio.getState();
    s.setSource(lesson.start, { external: true, name: `${lesson.id}.qfhdl`, path: undefined, dirty: false });
    s.selectModule(lesson.module);
    setResult(null);
  };
  const check = async () => {
    if (!engine) return;
    setChecking(true);
    try {
      const r = await grade(engine, lesson, useStudio.getState().source);
      setResult(r);
      if (r.ok) {
        const next = new Set(done).add(lesson.id);
        setDone(next);
        localStorage.setItem(PROGRESS_KEY, JSON.stringify([...next]));
      }
    } catch (e) {
      setResult({ ok: false, reason: e instanceof Error ? e.message : String(e) });
    } finally {
      setChecking(false);
    }
  };
  const go = (i: number) => {
    setIndex(i);
    setResult(null);
  };

  return (
    <aside className="drawer" aria-label={t("learn.title")}>
      <header className="drawer-head">
        <BookOpen size={18} aria-hidden />
        <h2>{t("learn.title")}</h2>
        <button type="button" className="icon-btn" onClick={() => setLearn(false)} aria-label={t("actions.close")}>
          <X size={16} />
        </button>
      </header>
      <p className="muted small">{t("learn.intro")}</p>
      <ol className="lesson-steps">
        {LESSONS.map((l, i) => (
          <li key={l.id}>
            <button type="button" className={`${i === index ? "active" : ""} ${done.has(l.id) ? "done" : ""}`} onClick={() => go(i)} aria-current={i === index ? "step" : undefined}>
              {done.has(l.id) ? <CircleCheck size={14} /> : <span className="step-n">{i + 1}</span>}
              {t(`lessons.${l.id}.title`)}
            </button>
          </li>
        ))}
      </ol>
      <article className="lesson">
        <span className="muted small">
          {t("learn.step", { n: index + 1, total: LESSONS.length })} · {t("learn.manuscript", { section: lesson.section })}
        </span>
        <h3>{key("title")}</h3>
        <p>
          <Rich text={key("body")} />
        </p>
        <div className="goal">
          <strong>{t("learn.goal")}</strong>
          <p>
            <Rich text={key("goal")} />
          </p>
        </div>
        <div className="row">
          <button type="button" className="btn btn-ghost" onClick={load}>
            {t("learn.load")}
          </button>
          <button type="button" className="btn btn-primary" onClick={() => void check()} disabled={checking || !native}>
            {checking ? t("learn.checking") : t("learn.check")}
          </button>
        </div>
        {!native && <p className="muted small">{t("learn.needsNative")}</p>}
        {result && (
          <div className={`banner ${result.ok ? "banner-ok" : "banner-err"}`} role="status">
            {result.ok ? <CircleCheck size={16} /> : <CircleX size={16} />}
            <div>
              <strong>{result.ok ? t("learn.passed") : t("learn.failed")}</strong>
              {!result.ok && (
                <p className="small">
                  <Rich text={key("hintWrong")} /> <span className="muted">({result.reason})</span>
                </p>
              )}
            </div>
          </div>
        )}
        <div className="row spread">
          <button type="button" className="btn btn-ghost btn-sm" disabled={index === 0} onClick={() => go(index - 1)}>
            {t("learn.prev")}
          </button>
          <button type="button" className="btn btn-ghost btn-sm" disabled={index === LESSONS.length - 1} onClick={() => go(index + 1)}>
            {t("learn.next")}
          </button>
        </div>
      </article>
    </aside>
  );
}
