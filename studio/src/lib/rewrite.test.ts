import { describe, expect, it } from "vitest";

import { applyEdits, placeEdit, prefers, reorderPrefers } from "./rewrite";

const src = `module M() {}

deploy M on F {
    place ctrl at 0;
    prefer minimize latency;
    prefer minimize two_qubit_gates;
}
`;
const block = { from: src.indexOf("deploy"), to: src.length - 1 };

describe("rewrite", () => {
  it("replaces an existing place rule", () => {
    const e = placeEdit(src, block, "ctrl", 2)!;
    expect(applyEdits(src, [e])).toContain("place ctrl at 2;");
    expect(applyEdits(src, [e])).not.toContain("place ctrl at 0;");
  });
  it("adds a rule after the last place, with the block's indentation", () => {
    const out = applyEdits(src, [placeEdit(src, block, "data[1]", 3)!]);
    expect(out).toContain("    place ctrl at 0;\n    place data[1] at 3;\n");
  });
  it("does not confuse ports sharing a prefix", () => {
    const s = src.replace("place ctrl at 0;", "place ctrl2 at 0;");
    const b = { from: s.indexOf("deploy"), to: s.length - 1 };
    const out = applyEdits(s, [placeEdit(s, b, "ctrl", 1)!]);
    expect(out).toContain("place ctrl2 at 0;");
    expect(out).toContain("place ctrl at 1;");
  });
  it("reorders objectives in place", () => {
    expect(prefers(src, block).map((p) => p.metric)).toEqual(["latency", "two_qubit_gates"]);
    const out = applyEdits(src, reorderPrefers(src, block, ["two_qubit_gates", "latency"]));
    expect(out.indexOf("minimize two_qubit_gates")).toBeLessThan(out.indexOf("minimize latency"));
    expect(reorderPrefers(src, block, ["latency", "two_qubit_gates"])).toEqual([]);
  });
});
