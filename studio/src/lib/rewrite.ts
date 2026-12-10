// Source rewrites driven by direct manipulation in the Studio (dragging a
// qubit, reordering objectives). They edit the text, never hidden state, so
// every result stays reproducible from the source alone.

export interface TextEdit {
  from: number;
  to: number;
  insert: string;
}

/** UTF-16 span `[from, to)` of a `deploy … { … }` block. */
export interface Block {
  from: number;
  to: number;
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Inner range of the block (between its braces), or null if malformed. */
function inner(source: string, block: Block): { open: number; close: number } | null {
  const text = source.slice(block.from, block.to);
  const open = text.indexOf("{");
  const close = text.lastIndexOf("}");
  return open < 0 || close <= open ? null : { open: block.from + open, close: block.from + close };
}

function indentOf(source: string, from: number, to: number): string {
  const m = /\n([ \t]+)\S/.exec(source.slice(from, to));
  return m?.[1] ?? "    ";
}

/**
 * Edit that makes `place <port> at <site>;` hold in the deployment, replacing
 * an existing rule for the same port or appending a new one.
 */
export function placeEdit(source: string, block: Block, port: string, site: number): TextEdit | null {
  const range = inner(source, block);
  if (!range) return null;
  const body = source.slice(range.open, range.close);
  const re = new RegExp(`place\\s+${escape(port)}\\s+at\\s+\\d+\\s*;`);
  const m = re.exec(body);
  const rule = `place ${port} at ${site};`;
  if (m) return { from: range.open + m.index, to: range.open + m.index + m[0].length, insert: rule };
  const indent = indentOf(source, range.open, range.close);
  // After the last existing `place`, else at the top of the block.
  const last = [...body.matchAll(/place\s+[^;]*;/g)].at(-1);
  const at = last ? range.open + last.index + last[0].length : range.open + 1;
  return { from: at, to: at, insert: `\n${indent}${rule}` };
}

/** `prefer minimize <metric>;` rules of the block, in order. */
export function prefers(source: string, block: Block): { metric: string; from: number; to: number }[] {
  const range = inner(source, block);
  if (!range) return [];
  const body = source.slice(range.open, range.close);
  return [...body.matchAll(/prefer\s+minimize\s+(\w+)\s*;/g)].map((m) => ({
    metric: m[1]!,
    from: range.open + m.index,
    to: range.open + m.index + m[0].length,
  }));
}

/** Edits that rewrite the `prefer` rules in `order`, keeping their positions. */
export function reorderPrefers(source: string, block: Block, order: string[]): TextEdit[] {
  const current = prefers(source, block);
  if (current.length !== order.length) return [];
  return current
    .map((p, i) => ({ from: p.from, to: p.to, insert: `prefer minimize ${order[i]};` }))
    .filter((e, i) => current[i]!.metric !== order[i]);
}

/** Apply non-overlapping edits (any order) to a string. */
export function applyEdits(source: string, edits: TextEdit[]): string {
  return [...edits].sort((a, b) => b.from - a.from).reduce((s, e) => s.slice(0, e.from) + e.insert + s.slice(e.to), source);
}
