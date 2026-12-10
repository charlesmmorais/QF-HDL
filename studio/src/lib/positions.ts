// The engine reports LSP positions (line, UTF-16 column) and UTF-8 byte
// offsets; CodeMirror uses UTF-16 offsets into the document string.

const encoder = new TextEncoder();

/** UTF-16 offset of an LSP position in `text` (clamped to the line). */
export function offsetOf(text: string, line: number, character: number): number {
  let start = 0;
  for (let l = 0; l < line; l++) {
    const nl = text.indexOf("\n", start);
    if (nl < 0) return text.length;
    start = nl + 1;
  }
  const end = text.indexOf("\n", start);
  const lineEnd = end < 0 ? text.length : end;
  return Math.min(start + character, lineEnd);
}

/** UTF-8 byte offset of a UTF-16 offset. */
export function byteOffset(text: string, utf16: number): number {
  return encoder.encode(text.slice(0, utf16)).length;
}

/** UTF-16 offset of a UTF-8 byte offset. */
export function utf16Offset(text: string, byte: number): number {
  let bytes = 0;
  let i = 0;
  for (const ch of text) {
    if (bytes >= byte) return i;
    bytes += encoder.encode(ch).length;
    i += ch.length;
  }
  return text.length;
}
