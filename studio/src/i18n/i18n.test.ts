import { describe, expect, it } from "vitest";

import { en } from "./en";
import { ptBR } from "./pt-BR";

function leaves(o: object, prefix = ""): Map<string, string> {
  const out = new Map<string, string>();
  for (const [k, v] of Object.entries(o)) {
    if (typeof v === "string") out.set(prefix + k, v);
    else for (const [kk, vv] of leaves(v as object, `${prefix}${k}.`)) out.set(kk, vv);
  }
  return out;
}

describe("translations", () => {
  const a = leaves(en);
  const b = leaves(ptBR);
  it("have the same keys", () => expect([...b.keys()].sort()).toEqual([...a.keys()].sort()));
  it("use the same interpolation variables", () => {
    for (const [k, v] of a) {
      const vars = (s: string) => [...s.matchAll(/\{\{(\w+)\}\}/g)].map((m) => m[1]).sort();
      expect(vars(b.get(k)!), k).toEqual(vars(v));
    }
  });
  it("keep code spans identical", () => {
    for (const [k, v] of a) {
      const code = (s: string) => [...s.matchAll(/`([^`]+)`/g)].map((m) => m[1]).filter((c) => /^[\w.<>=@ ;()]+$/.test(c!) && !/\s[a-z]{4,}\s/.test(c!)).sort();
      // Code names (identifiers, keywords) must survive translation.
      for (const c of code(v)) expect(b.get(k), `${k}: ${c}`).toContain(c);
    }
  });
});
