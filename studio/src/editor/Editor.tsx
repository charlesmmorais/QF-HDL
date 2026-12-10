import { closeBrackets, closeBracketsKeymap, completionKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, indentOnInput, indentUnit } from "@codemirror/language";
import { lintGutter, lintKeymap } from "@codemirror/lint";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { Annotation, EditorState } from "@codemirror/state";
import {
  EditorView,
  crosshairCursor,
  drawSelection,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  rectangularSelection,
} from "@codemirror/view";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

import { useStudio } from "../state/store";
import { diagnosticsTransaction, engineFeatures, highlightEffects, lensEffect, vocabularyEffect, type EditorHost } from "./extensions";
import { qfhdl } from "./language";

/** Marks transactions that mirror a store change, so they are not echoed back. */
const external = Annotation.define<boolean>();

/** The editor's view of the application; it always reads fresh state. */
const host: EditorHost = {
  hover: (source, byte) => useStudio.getState().engine?.hover(source, byte) ?? Promise.resolve(null),
  definition: (source, byte) => useStudio.getState().engine?.definition(source, byte) ?? Promise.resolve(null),
  explain: (code) => void useStudio.getState().explain(code),
  simulate(module) {
    useStudio.getState().selectModule(module);
    void useStudio.getState().simulate();
  },
  synthesize(deploy) {
    useStudio.getState().selectDeploy(deploy);
    void useStudio.getState().synthesize();
  },
};

/** Smallest single change turning `a` into `b` (keeps cursor and history sane). */
export function minimalChange(a: string, b: string) {
  let start = 0;
  const max = Math.min(a.length, b.length);
  while (start < max && a.charCodeAt(start) === b.charCodeAt(start)) start++;
  let endA = a.length;
  let endB = b.length;
  while (endA > start && endB > start && a.charCodeAt(endA - 1) === b.charCodeAt(endB - 1)) {
    endA--;
    endB--;
  }
  return { from: start, to: endA, insert: b.slice(start, endB) };
}

export function Editor({ onCursor }: { onCursor: (line: number, col: number) => void }) {
  const parent = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const cursorRef = useRef(onCursor);
  useEffect(() => {
    cursorRef.current = onCursor;
  }, [onCursor]);
  const { t, i18n } = useTranslation();

  // Create the view once.
  useEffect(() => {
    const view = new EditorView({
      parent: parent.current!,
      state: EditorState.create({
        doc: useStudio.getState().source,
        extensions: [
          lineNumbers(),
          highlightActiveLineGutter(),
          lintGutter(),
          history(),
          drawSelection(),
          indentOnInput(),
          indentUnit.of("    "),
          bracketMatching(),
          closeBrackets(),
          rectangularSelection(),
          crosshairCursor(),
          highlightActiveLine(),
          highlightSelectionMatches(),
          EditorState.tabSize.of(4),
          qfhdl(),
          engineFeatures(host),
          keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap, ...historyKeymap, ...completionKeymap, ...lintKeymap, indentWithTab]),
          EditorView.contentAttributes.of({ "aria-label": "QF-HDL source", spellcheck: "false", autocorrect: "off", autocapitalize: "off" }),
          EditorView.updateListener.of((u) => {
            if (u.docChanged && !u.transactions.some((tr) => tr.annotation(external))) {
              useStudio.getState().setSource(u.state.doc.toString());
            }
            if (u.selectionSet || u.docChanged) {
              const head = u.state.selection.main.head;
              const line = u.state.doc.lineAt(head);
              cursorRef.current(line.number, head - line.from + 1);
            }
          }),
        ],
      }),
    });
    viewRef.current = view;
    return () => view.destroy();
  }, []);

  // External replacements (open file, examples, drag-to-place, rewrites).
  const revision = useStudio((s) => s.revision);
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    const next = useStudio.getState().source;
    if (current !== next) view.dispatch({ changes: minimalChange(current, next), annotations: external.of(true) });
  }, [revision]);

  // Analysis → diagnostics, completion vocabulary, code lenses. Only applied
  // when it describes the text on screen; a newer analysis is on its way otherwise.
  const analysis = useStudio((s) => s.analysis);
  const analyzedSource = useStudio((s) => s.analyzedSource);
  useEffect(() => {
    const view = viewRef.current;
    if (!view || !analysis || analyzedSource !== view.state.doc.toString()) return;
    view.dispatch(diagnosticsTransaction(view.state, analysis, host));
    view.dispatch({ effects: [vocabularyEffect(analysis.completions), lensEffect(view.state, analysis, host)] });
  }, [analysis, analyzedSource, i18n.language]);

  // Spans revealed by other panels.
  const highlight = useStudio((s) => s.highlight);
  useEffect(() => {
    const view = viewRef.current;
    if (view) view.dispatch({ effects: highlightEffects(view.state, highlight) });
  }, [highlight]);

  return <div className="editor" ref={parent} role="region" aria-label={t("app.title")} />;
}
