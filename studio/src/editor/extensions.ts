// Editor features backed by the engine: diagnostics with quick fixes, hover,
// completion, go-to-definition, code lenses and source highlighting.
import { autocompletion, type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { setDiagnostics, type Action, type Diagnostic as CmDiagnostic } from "@codemirror/lint";
import { EditorState, StateEffect, StateField, type Extension, type Range as CmRange } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, hoverTooltip, keymap, type DecorationSet } from "@codemirror/view";

import type { Analysis, Completion, Diagnostic, Range } from "../engine/schemas";
import i18n from "../i18n";
import { byteOffset, offsetOf, utf16Offset } from "../lib/positions";

/** Callbacks from the editor into the application. */
export interface EditorHost {
  hover(source: string, byte: number): Promise<{ range: Range; text: string } | null>;
  definition(source: string, byte: number): Promise<Range | null>;
  explain(code: string): void;
  simulate(module: string): void;
  synthesize(deploy: string): void;
}

const posOf = (doc: string, r: Range) => ({ from: offsetOf(doc, r.start.line, r.start.character), to: offsetOf(doc, r.end.line, r.end.character) });

// ── diagnostics ──────────────────────────────────────────────────────────────

function toCm(doc: string, d: Diagnostic, host: EditorHost): CmDiagnostic {
  const r = d.range ?? d.labels.find((l) => l.primary)?.range;
  const { from, to } = r ? posOf(doc, r) : { from: 0, to: 0 };
  const actions: Action[] = (d.suggestions ?? []).map((s) => ({
    name: s.verified ? `✓ ${s.message}` : s.message,
    apply(view) {
      const text = view.state.doc.toString();
      view.dispatch({ changes: s.edits.map((e) => ({ ...posOf(text, e.range), insert: e.text })) });
    },
  }));
  actions.push({ name: `${i18n.t("actions.explain")} ${d.code}`, apply: () => host.explain(d.code) });
  const notes = d.notes?.length ? `\n${d.notes.map((n) => `• ${n}`).join("\n")}` : "";
  return {
    from,
    to: Math.max(to, from),
    severity: d.severity === "hint" ? "hint" : d.severity,
    source: d.code,
    message: `${d.message}${notes}`,
    actions,
  };
}

export function diagnosticsTransaction(state: EditorState, analysis: Analysis, host: EditorHost) {
  const doc = state.doc.toString();
  return setDiagnostics(state, analysis.check.diagnostics.map((d) => toCm(doc, d, host)));
}

// ── completion ───────────────────────────────────────────────────────────────

const setVocabulary = StateEffect.define<Completion[]>();
const vocabulary = StateField.define<Completion[]>({
  create: () => [],
  update: (v, tr) => tr.effects.find((e) => e.is(setVocabulary))?.value ?? v,
});
export const vocabularyEffect = (c: Completion[]) => setVocabulary.of(c);

const KIND_TYPE: Record<Completion["kind"], string> = {
  keyword: "keyword",
  gate: "function",
  capability: "property",
  metric: "property",
  callable: "class",
  fabric: "namespace",
};

function complete(ctx: CompletionContext): CompletionResult | null {
  const word = ctx.matchBefore(/[A-Za-z_]\w*/);
  if (!word || (word.from === word.to && !ctx.explicit)) return null;
  const options = ctx.state.field(vocabulary).map((c) => ({ label: c.label, type: KIND_TYPE[c.kind], detail: c.detail }));
  return { from: word.from, options, validFor: /^\w*$/ };
}

// ── code lenses ──────────────────────────────────────────────────────────────

interface Lens {
  kind: "module" | "deploy";
  name: string;
  at: number;
}

class LensWidget extends WidgetType {
  constructor(
    readonly lens: Lens,
    readonly host: EditorHost,
    readonly lang: string,
  ) {
    super();
  }
  override eq(o: LensWidget) {
    return o.lens.kind === this.lens.kind && o.lens.name === this.lens.name && o.lang === this.lang;
  }
  toDOM() {
    const wrap = document.createElement("div");
    wrap.className = "cm-lens";
    const b = document.createElement("button");
    b.type = "button";
    b.className = `cm-lens-button cm-lens-${this.lens.kind}`;
    b.textContent = i18n.t(this.lens.kind === "module" ? "editor.run" : "editor.build");
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = () => (this.lens.kind === "module" ? this.host.simulate(this.lens.name) : this.host.synthesize(this.lens.name));
    wrap.append(b);
    return wrap;
  }
  override ignoreEvent() {
    return false;
  }
}

const setLenses = StateEffect.define<{ lenses: Lens[]; host: EditorHost }>();
const lensField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    deco = deco.map(tr.changes);
    for (const e of tr.effects) {
      if (!e.is(setLenses)) continue;
      const lang = i18n.language;
      const ranges: CmRange<Decoration>[] = e.value.lenses.map((l) =>
        Decoration.widget({ widget: new LensWidget(l, e.value.host, lang), block: true, side: -1 }).range(tr.state.doc.lineAt(l.at).from),
      );
      deco = Decoration.set(ranges, true);
    }
    return deco;
  },
  provide: (f) => EditorView.decorations.from(f),
});

export function lensEffect(state: EditorState, analysis: Analysis, host: EditorHost) {
  const doc = state.doc.toString();
  const lenses: Lens[] = [];
  for (const s of analysis.outline) {
    const at = posOf(doc, s.range).from;
    if (s.kind === "module") lenses.push({ kind: "module", name: s.name, at });
  }
  for (const d of analysis.check.deploys) lenses.push({ kind: "deploy", name: d.id, at: posOf(doc, d.range).from });
  return setLenses.of({ lenses: lenses.filter((l) => l.at <= doc.length), host });
}

// ── highlight (spans revealed from other panels) ─────────────────────────────

const setHighlight = StateEffect.define<{ from: number; to: number } | null>();
const highlightMark = Decoration.mark({ class: "cm-qf-highlight" });
const highlightField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    deco = deco.map(tr.changes);
    for (const e of tr.effects) {
      if (e.is(setHighlight)) deco = e.value && e.value.to > e.value.from ? Decoration.set([highlightMark.range(e.value.from, e.value.to)]) : Decoration.none;
    }
    return deco;
  },
  provide: (f) => EditorView.decorations.from(f),
});

/** Effects that highlight UTF-8 byte span `[start, end)` and scroll to it. */
export function highlightEffects(state: EditorState, span: { start: number; end: number } | null) {
  if (!span) return [setHighlight.of(null)];
  const doc = state.doc.toString();
  const from = utf16Offset(doc, span.start);
  const to = utf16Offset(doc, span.end);
  return [setHighlight.of({ from, to }), EditorView.scrollIntoView(from, { y: "center" })];
}

// ── hover and definition ─────────────────────────────────────────────────────

function hover(host: EditorHost) {
  return hoverTooltip(async (view, pos) => {
    const doc = view.state.doc.toString();
    const h = await host.hover(doc, byteOffset(doc, pos));
    if (!h) return null;
    const { from, to } = posOf(doc, h.range);
    return {
      pos: from,
      end: to,
      above: true,
      create() {
        const dom = document.createElement("div");
        dom.className = "cm-qf-hover";
        for (const line of h.text.split("\n")) {
          const p = document.createElement(line.startsWith("```") ? "hr" : "div");
          if (!line.startsWith("```")) p.textContent = line;
          dom.append(p);
        }
        return { dom };
      },
    };
  });
}

async function goToDefinition(view: EditorView, host: EditorHost, pos: number) {
  const doc = view.state.doc.toString();
  const r = await host.definition(doc, byteOffset(doc, pos));
  if (!r) return false;
  const { from, to } = posOf(doc, r);
  view.dispatch({ selection: { anchor: from, head: to }, effects: EditorView.scrollIntoView(from, { y: "center" }) });
  view.focus();
  return true;
}

export function engineFeatures(host: EditorHost): Extension {
  return [
    vocabulary,
    lensField,
    highlightField,
    autocompletion({ override: [complete], activateOnTyping: true }),
    hover(host),
    keymap.of([{ key: "F12", run: (v) => (void goToDefinition(v, host, v.state.selection.main.head), true) }]),
    EditorView.domEventHandlers({
      mousedown(e, view) {
        if (!(e.ctrlKey || e.metaKey)) return false;
        const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
        if (pos == null) return false;
        void goToDefinition(view, host, pos);
        e.preventDefault();
        return true;
      },
    }),
  ];
}
