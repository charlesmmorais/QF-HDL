#!/usr/bin/env python3
"""Differential syntax conformance for QF-HDL.

Compares two independent judgments of the surface grammar (manuscript §11):

* the reference recognizer of Appendix C, executed straight from the
  manuscript (pyparsing 3.3.2, built from the EBNF block), and
* the Rust parser, through `qf check --syntax-only`.

Both must accept or reject every case. Cases come from the manuscript's
QF-HDL blocks, the positive and negative lists embedded in Appendix C, the
fabric profiles, the hand-written corpus in `conformance/corpus`, and
deterministic mutations of the valid cases (seeded, so failures reproduce).

Usage:
    uv run --with-requirements conformance/requirements.txt \\
        python conformance/differential.py --qf target/debug/qf
"""

from __future__ import annotations

import argparse
import ast
import json
import random
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERSION = "qfhdl 0.1;\n"
TOKEN = re.compile(r'//[^\n]*|/\*.*?\*/|"[^"]*"|\d+\.\.|\d+(?:\.\d+)?(?:ns|us|ms|s)?\b|[A-Za-z_]\w*|<->|->|\.\.|&&|\|\||[=!<>]=|\S', re.S)
VOCABULARY = [";", ",", "{", "}", "(", ")", "[", "]", "<", ">", "=", "@", "..", "->", "<->", "&&", "!", "-",
              "qubit", "bit", "let", "measure", "discard", "return", "if", "else", "for", "in", "module",
              "unitary", "adjoint", "fabric", "deploy", "on", "place", "at", "require", "prefer", "minimize",
              "h", "cx", "rz", "pi", "q", "x1", "0", "3", "2us", "true"]


# Lexical classes for class-preserving substitutions (mostly valid programs).
CLASSES = [
    ["h", "x", "y", "z", "s", "t", "cx", "cz", "swap", "reset"],
    ["rx", "ry", "rz"],
    ["==", "!=", "<=", ">=", "<", ">"],
    ["+", "-", "*", "/"],
    ["&&", "||"],
    ["0", "1", "2", "3", "7", "12", "4096"],
    ["1ns", "2us", "3ms", "1s", "0.5us"],
    ["qubit", "bit", "uint", "bool"],
    ["in", "inout"],
    ["on", "off"],
    ["q", "a", "b", "data", "Src", "x_1", "_t"],
]


@dataclass
class Case:
    origin: str
    text: str
    reference: bool | None = None
    rust: bool | None = None
    note: str = ""


def extract(manuscript: str) -> tuple[dict, str, list[str], list[str]]:
    """The Appendix C script (executed), the EBNF and the embedded test lists."""
    scripts = [b for b in re.findall(r"^~~~python\n(.*?)^~~~$", manuscript, re.M | re.S) if "def grammar_from_ebnf" in b]
    if len(scripts) != 1:
        sys.exit("the manuscript must contain exactly one Appendix C recognizer")
    script = scripts[0]
    namespace: dict = {"__name__": "qfhdl_reference"}
    exec(compile(script, "manuscript:appendix-c", "exec"), namespace)  # noqa: S102 — the manuscript is this repository's own text
    ebnf = re.search(r"^~~~ebnf\n(.*?)^~~~$", manuscript, re.M | re.S)[1]
    lists = {}
    for name in ("good", "bad"):
        m = re.search(rf"^\s*{name} = (\[.*?^\s*\])", script, re.M | re.S)
        lists[name] = ast.literal_eval(m[1])
    return namespace, ebnf, lists["good"], lists["bad"]


def mutations(seeds: list[str], count: int, rng: random.Random) -> list[str]:
    out: list[str] = []
    seen = set(seeds)
    tries = 0
    while len(out) < count and tries < count * 20:
        tries += 1
        toks = TOKEN.findall(rng.choice(seeds))
        toks = [t for t in toks if not t.startswith(("//", "/*"))]
        if len(toks) < 4:
            continue
        i = rng.randrange(len(toks))
        op = rng.randrange(6)
        if op >= 4:
            # Replace a token by another of its lexical class.
            spots = [(j, cls) for j, t in enumerate(toks) for cls in CLASSES if t in cls]
            if not spots:
                continue
            j, cls = rng.choice(spots)
            toks[j] = rng.choice([t for t in cls if t != toks[j]])
        elif op == 0:
            del toks[i]
        elif op == 1:
            toks.insert(i, toks[i])
        elif op == 2 and i + 1 < len(toks):
            toks[i], toks[i + 1] = toks[i + 1], toks[i]
        else:
            toks[i] = rng.choice(VOCABULARY)
        text = " ".join(toks)
        if text not in seen:
            seen.add(text)
            out.append(text)
    return out


def reference_accepts(parser, pp, text: str) -> tuple[bool, str]:
    try:
        parser.parse_string(text, parse_all=True)
        return True, ""
    except pp.ParseBaseException as e:
        return False, str(e).splitlines()[0]


def rust_accepts(qf: Path, workdir: Path, text: str) -> tuple[bool, str]:
    src = workdir / "case.qf"
    src.write_text(text, encoding="utf-8", newline="\n")
    p = subprocess.run([str(qf), "check", "--syntax-only", "--json", str(src)], capture_output=True, text=True, encoding="utf-8")
    if p.returncode not in (0, 1):
        raise RuntimeError(f"qf failed ({p.returncode}): {p.stderr.strip()}")
    report = json.loads(p.stdout)
    first = next((d for d in report["diagnostics"] if d["severity"] == "error"), None)
    return report["ok"], f'{first["code"]}: {first["message"]}' if first else ""


def explain(c: Case, known: list[dict], parser, pp) -> str | None:
    """The documented extension that accounts for `c`, if any: the Rust parser
    accepts, and removing the extension's syntax makes the reference accept."""
    if not c.rust or c.reference:
        return None
    for e in known:
        pattern = re.compile(e["pattern"])
        if pattern.search(c.text) and reference_accepts(parser, pp, pattern.sub("", c.text))[0]:
            return e["id"]
    return None


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--qf", type=Path, required=True, help="path to the qf binary")
    ap.add_argument("--manuscript", type=Path, default=ROOT / "docs" / "spec" / "QF-HDL-v0.1-Manuscrito-de-Pesquisa.md")
    ap.add_argument("--mutations", type=int, default=400)
    ap.add_argument("--seed", type=int, default=20260)
    ap.add_argument("--report", type=Path, help="write a JSON report here")
    args = ap.parse_args()

    import pyparsing as pp

    if pp.__version__ != "3.3.2":
        print(f"warning: the reference was validated with pyparsing 3.3.2, found {pp.__version__}", file=sys.stderr)
    namespace, ebnf, good, bad = extract(args.manuscript.read_text(encoding="utf-8"))
    parser = namespace["grammar_from_ebnf"](ebnf)

    cases: list[Case] = []
    for k, code in enumerate(re.findall(r"^~~~qfhdl\n(.*?)^~~~$", args.manuscript.read_text(encoding="utf-8"), re.M | re.S)):
        if code.lstrip().startswith("// experimental:"):
            continue
        cases.append(Case(f"manuscript block {k + 1}", code if code.lstrip().startswith("qfhdl") else VERSION + code))
    cases += [Case(f"appendix C valid {k + 1}", c) for k, c in enumerate(good)]
    cases += [Case(f"appendix C invalid {k + 1}", c) for k, c in enumerate(bad)]
    for path in sorted((ROOT / "profiles").glob("*.qfhdl")) + sorted((ROOT / "conformance" / "corpus").rglob("*.qf")):
        cases.append(Case(str(path.relative_to(ROOT)).replace("\\", "/"), path.read_text(encoding="utf-8")))
    for c in cases:
        c.reference, c.note = reference_accepts(parser, pp, c.text)
    # Mutate only cases the reference accepts: small edits of valid programs
    # probe the boundary of the language, where parsers tend to disagree.
    seeds = [c.text for c in cases if c.reference]
    rng = random.Random(args.seed)
    for k, t in enumerate(mutations(seeds, args.mutations, rng)):
        c = Case(f"mutation {k + 1} (seed {args.seed})", t)
        c.reference, c.note = reference_accepts(parser, pp, t)
        cases.append(c)

    known = json.loads((ROOT / "conformance" / "known-differences.json").read_text(encoding="utf-8"))["extensions"]
    used: set[str] = set()
    disagreements: list[Case] = []
    explained: list[tuple[Case, str]] = []
    with tempfile.TemporaryDirectory() as tmp:
        for c in cases:
            c.rust, rust_note = rust_accepts(args.qf, Path(tmp), c.text)
            if c.reference == c.rust:
                continue
            c.note = f"reference: {c.note or 'accepts'} | rust: {rust_note or 'accepts'}"
            ext = explain(c, known, parser, pp)
            if ext:
                used.add(ext)
                explained.append((c, ext))
            else:
                disagreements.append(c)
    stale = [e["id"] for e in known if e["id"] not in used]

    # Sanity: the embedded expectations of Appendix C must hold for both sides.
    expectation_failures = [c for c in cases if c.origin.startswith("appendix C valid") and not (c.reference and c.rust)]
    expectation_failures += [c for c in cases if c.origin.startswith("appendix C invalid") and (c.reference or c.rust)]

    accepted = sum(1 for c in cases if c.reference)
    mutated = [c for c in cases if c.origin.startswith("mutation")]
    print(f"{len(cases)} cases ({len(mutated)} mutations): {accepted} accepted and {len(cases) - accepted} rejected by the reference")
    print(f"{len(explained)} difference(s) explained by documented extensions; {len(disagreements)} unexplained disagreement(s); "
          f"{len(expectation_failures)} Appendix C expectation failure(s); {len(stale)} stale extension entr(y/ies)")
    for ext in sorted(used):
        print(f"  extension {ext}: {sum(1 for _, e in explained if e == ext)} case(s)")
    for s_ in stale:
        print(f"\nstale known difference `{s_}`: it explains nothing any more; remove it from known-differences.json")
    for c in disagreements + expectation_failures:
        print(f"\n[{c.origin}] reference={'accept' if c.reference else 'reject'} rust={'accept' if c.rust else 'reject'}\n  {c.note}\n  {c.text.strip()[:300]}")
    if args.report:
        args.report.write_text(json.dumps({
            "schema": "qf.conformance.v1",
            "pyparsing": pp.__version__,
            "seed": args.seed,
            "cases": len(cases),
            "explained": [{**c.__dict__, "extension": e} for c, e in explained],
            "disagreements": [c.__dict__ for c in disagreements],
            "stale": stale,
        }, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    return 1 if disagreements or expectation_failures or stale else 0


if __name__ == "__main__":
    sys.exit(main())
