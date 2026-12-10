import { X } from "lucide-react";
import { useEffect, useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { useStudio } from "../state/store";
import { CopyButton, Rich } from "./common";

/** Modal dialog on the native <dialog> element (focus trap and Esc built in). */
export function Modal({ title, onClose, children, wide }: { title: string; onClose: () => void; children: ReactNode; wide?: boolean }) {
  const ref = useRef<HTMLDialogElement>(null);
  const { t } = useTranslation();
  useEffect(() => {
    const d = ref.current;
    if (d && !d.open) d.showModal();
  }, []);
  return (
    <dialog ref={ref} className={`modal ${wide ? "wide" : ""}`} onClose={onClose} onClick={(e) => e.target === ref.current && onClose()} aria-label={title}>
      <header>
        <h2>{title}</h2>
        <button type="button" className="icon-btn" onClick={onClose} aria-label={t("actions.close")}>
          <X size={16} />
        </button>
      </header>
      <div className="modal-body">{children}</div>
    </dialog>
  );
}

export function ExplanationDialog() {
  const e = useStudio((s) => s.explanation);
  const close = useStudio((s) => s.closeExplanation);
  if (!e) return null;
  return (
    <Modal title={`${e.code} — ${e.title}`} onClose={close}>
      <p className="muted small">{e.origin}</p>
      {e.explanation.split("\n\n").map((para, i) => (
        <p key={i}>
          <Rich text={para} />
        </p>
      ))}
    </Modal>
  );
}

/** Asks before an action replaces a buffer with unsaved changes. */
export function DiscardDialog() {
  const { t } = useTranslation();
  const pending = useStudio((s) => s.pendingDiscard);
  const fileName = useStudio((s) => s.fileName);
  const confirm = useStudio((s) => s.confirmDiscard);
  const cancel = useStudio((s) => s.cancelDiscard);
  if (!pending) return null;
  return (
    <Modal title={t("discard.title")} onClose={cancel}>
      <p>{t("discard.body", { file: fileName })}</p>
      <div className="row">
        <button type="button" className="btn btn-ghost btn-sm" onClick={cancel} autoFocus>
          {t("discard.cancel")}
        </button>
        <button type="button" className="btn btn-primary btn-sm" onClick={confirm}>
          {t("discard.confirm")}
        </button>
      </div>
    </Modal>
  );
}

export function ExportDialog() {
  const { t } = useTranslation();
  const x = useStudio((s) => s.exported);
  const close = useStudio((s) => s.closeExported);
  const files = useStudio((s) => s.files);
  const fileName = useStudio((s) => s.fileName);
  if (!x) return null;
  return (
    <Modal title={t("actions.exportQasm")} onClose={close} wide>
      {x.report.entries.length > 0 && (
        <ul className="bullets small">
          {x.report.entries.map((e, i) => (
            <li key={i} className={e.level === "loss" ? "warn" : "muted"}>
              {e.line !== undefined && `L${e.line}: `}
              {e.message}
            </li>
          ))}
        </ul>
      )}
      <pre className="code-view">{x.text}</pre>
      <div className="row">
        <CopyButton text={x.text} />
        <button type="button" className="btn btn-primary btn-sm" onClick={() => void files?.save(x.text, { suggestedName: fileName.replace(/\.\w+$/, "") + ".qasm" })}>
          {t("actions.save")}
        </button>
      </div>
    </Modal>
  );
}
