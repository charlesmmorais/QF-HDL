# Syntax conformance

This suite checks that the Rust parser accepts exactly the language defined by
the EBNF of manuscript §11, by comparing it with an independent recognizer: the
reference script of Appendix C (pyparsing 3.3.2), **executed directly from the
manuscript**, so the reference cannot drift from the published text.

## Run

```sh
cargo build -p qf-cli
uv run --no-project --with-requirements conformance/requirements.txt \
    python conformance/differential.py --qf target/debug/qf
```

Options: `--mutations N` (default 400), `--seed S` (default 20260), `--report out.json`.

## Cases

| source | what it covers |
|---|---|
| manuscript `~~~qfhdl` blocks | every non-experimental example of the paper |
| Appendix C `good` / `bad` lists | the reference's own expectations (both sides must meet them) |
| `profiles/*.qfhdl` | the shipped fabric profiles |
| `corpus/valid`, `corpus/invalid` | hand-written boundary cases: comments, precedence, generics, time units, `else if`, keywords as names, missing version, … |
| seeded mutations | token deletion, duplication, swap and replacement, plus class-preserving substitutions that keep programs mostly valid, so both sides of the boundary are exercised |

## Outcome

Every case must get the same verdict (accept or reject) from both parsers.

The only allowed difference is a grammar extension listed in
[`known-differences.json`](known-differences.json). An extension explains a
difference only if:
- the Rust parser accepts the case;
- the reference rejects it;
- removing every match of the extension's pattern makes the reference accept it.

An entry that no longer explains any case is reported as stale and must be
removed. The list is currently empty: the only former entry, the fabric `error`
production, entered the manuscript's EBNF in revision 4.

## What this does and does not establish

- **What it establishes:** agreement on the cases tested. It is evidence, not a proof of grammar equivalence.
- **What it excludes:** semantics. Names, types, ownership and fabrics are checked by `qf check` without `--syntax-only`, and are not part of the surface grammar.
