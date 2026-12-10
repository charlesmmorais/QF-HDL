import { describe, expect, it } from "vitest";

import { byteOffset, offsetOf, utf16Offset } from "./positions";

describe("positions", () => {
  const text = "ab\nπ𝄞x\n";
  it("maps LSP positions to UTF-16 offsets", () => {
    expect(offsetOf(text, 1, 0)).toBe(3);
    expect(offsetOf(text, 1, 3)).toBe(6); // π (1 unit) + 𝄞 (2 units)
    expect(offsetOf(text, 1, 99)).toBe(7);
    expect(offsetOf(text, 9, 0)).toBe(text.length);
  });
  it("round-trips byte offsets", () => {
    expect(byteOffset(text, 6)).toBe(9); // "ab\n" 3 + π 2 + 𝄞 4
    expect(utf16Offset(text, 9)).toBe(6);
    expect(utf16Offset(text, 1000)).toBe(text.length);
  });
});
