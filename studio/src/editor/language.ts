// QF-HDL syntax highlighting for CodeMirror. Highlighting is lexical only;
// meaning (diagnostics, hover, completion) always comes from the engine, so
// the editor can never disagree with the compiler.
import { HighlightStyle, LanguageSupport, StreamLanguage, syntaxHighlighting, type StreamParser } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";

const KEYWORDS = new Set([
  "qfhdl", "module", "unitary", "const", "in", "inout", "port", "let", "measure", "adjoint", "if", "else", "for",
  "parallel", "return", "discard", "fabric", "sites", "connect", "native", "switchable", "initially", "on", "off",
  "duration", "error", "deploy", "place", "at", "require", "prefer", "minimize",
]);
const TYPES = new Set(["qubit", "bit", "bool", "uint"]);
const GATES = new Set(["h", "x", "y", "z", "s", "t", "rx", "ry", "rz", "cx", "cz", "swap", "reset"]);
const ATOMS = new Set(["pi", "true", "false"]);
const METRICS = new Set(["qubits", "latency", "two_qubit_gates", "depth", "risk", "preserve_layout", "configure"]);

interface LexState {
  inComment: boolean;
}

const parser: StreamParser<LexState> = {
  name: "qfhdl",
  startState: () => ({ inComment: false }),
  token(stream, state) {
    if (state.inComment) {
      if (stream.skipTo("*/")) {
        stream.match("*/");
        state.inComment = false;
      } else stream.skipToEnd();
      return "blockComment";
    }
    if (stream.eatSpace()) return null;
    if (stream.match("//")) {
      stream.skipToEnd();
      return "lineComment";
    }
    if (stream.match("/*")) {
      state.inComment = true;
      return "blockComment";
    }
    if (stream.match(/^\d+(\.\d+)?(ps|ns|us|µs|ms|s)?\b/)) return "number";
    if (stream.match(/^@[A-Za-z_]\w*/)) return "meta";
    if (stream.match(/^(<->|->|\.\.|==|!=|<=|>=|&&|\|\|)/)) return "operator";
    if (stream.match(/^[A-Za-z_]\w*/)) {
      const w = stream.current();
      if (KEYWORDS.has(w)) return "keyword";
      if (TYPES.has(w)) return "typeName";
      if (GATES.has(w)) return "operatorKeyword";
      if (ATOMS.has(w)) return "atom";
      if (METRICS.has(w)) return "propertyName";
      return /^[A-Z]/.test(w) ? "className" : "variableName";
    }
    if (stream.match(/^[-+*/%<>=!]/)) return "operator";
    if (stream.match(/^[{}()[\];,:]/)) return "punctuation";
    stream.next();
    return null;
  },
  languageData: { commentTokens: { line: "//", block: { open: "/*", close: "*/" } }, closeBrackets: { brackets: ["(", "[", "{"] } },
};

const style = HighlightStyle.define([
  { tag: t.keyword, color: "var(--syn-keyword)", fontWeight: "500" },
  { tag: t.typeName, color: "var(--syn-type)" },
  { tag: t.operatorKeyword, color: "var(--syn-gate)", fontWeight: "600" },
  { tag: t.atom, color: "var(--syn-atom)" },
  { tag: t.number, color: "var(--syn-number)" },
  { tag: t.propertyName, color: "var(--syn-metric)" },
  { tag: t.className, color: "var(--syn-class)", fontWeight: "500" },
  { tag: t.meta, color: "var(--syn-meta)" },
  { tag: [t.lineComment, t.blockComment], color: "var(--syn-comment)", fontStyle: "italic" },
  { tag: t.operator, color: "var(--syn-operator)" },
  { tag: t.punctuation, color: "var(--fg-muted)" },
]);

export function qfhdl(): LanguageSupport {
  return new LanguageSupport(StreamLanguage.define(parser), [syntaxHighlighting(style)]);
}
