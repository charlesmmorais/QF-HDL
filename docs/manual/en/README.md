# QF-HDL 0.1 reference manual

[Português](../pt-BR/README.md)

This manual is the reference for the QF-HDL 0.1 language and its reference implementation: for each construct, it states the syntax, the meaning, the rules, the limits and the diagnostics. Consult it to answer questions such as "what exactly does `inout` do?" or "which error do I get if I forget a `discard`?".

| Document | Purpose |
|---|---|
| [Tutorial](../../tutorial/en/README.md) | Learn, lesson by lesson. |
| This manual | Look up exact rules. |
| Research manuscript | Normative specification, foundations and rationale. |

In case of disagreement the manuscript is normative; a disagreement is a defect of this manual or of the implementation and should be [reported](https://github.com/charlesmmorais/QF-HDL/issues).

## Chapters

**Language**

1. [Lexical structure](01-lexical-structure.md)
2. [Files and the version declaration](02-files-and-version.md)
3. [Types and expressions](03-types-and-expressions.md)
4. [Modules, parameters and calls](04-modules.md)
5. [Unitary blocks and `adjoint`](05-unitaries-and-adjoint.md)
6. [Gates](06-gates.md)
7. [Measurement, discard, `reset` and control](07-measurement-and-control.md)
8. [Linear ownership and effects](08-linear-ownership-and-effects.md)
9. [Fabrics (`fabric`)](09-fabrics.md)

**Synthesis and evidence**

10. [Deployments and Synthesis Contracts](10-deployments-and-contracts.md)
11. [Synthesis results and quality labels](11-synthesis-results.md)
12. [Independent verifier and verdicts](12-verifier.md)
13. [QFC evidence: `qf build`, `qf verify` and reproduction](13-qfc-evidence.md)

**Interoperability and tools**

14. [OpenQASM import and export](14-openqasm.md)
15. [Implementation limits](15-limits.md)
16. [Command-line reference](16-cli.md)

**Appendices**

17. [Diagnostics](17-diagnostics.md)
18. [Glossary](18-glossary.md)

## Conventions

- **Syntax.** Grammar excerpts are literal excerpts of the manuscript's EBNF (§11): the test suite rejects any production that is not there. Lexemes between slashes are regular expressions.
- **Examples.** Every example is a complete file. `console` blocks show `qf` commands followed by their exact output; the test suite runs every command and compares the output, so no example in this manual is out of date with respect to the implementation. `[..]` in an output stands for variable text, such as a version number.
- **Messages.** Tool messages and diagnostic titles are in English in both versions of the manual.
- **Chapter structure.** Syntax, semantics, rules and limits, diagnostics, example, cross-references and, last, the *Specification* section, which holds the links to the manuscript.
- **Versions.** The manual describes version 0.1 of the language and the reference implementation at the same commit. The Portuguese and English versions have the same chapters and the same examples, checked by the test suite. The Portuguese version is written first; this one is its translation.

## Contributing

Change both versions in the same pull request. To update the outputs after an intentional change to the tools, run `QF_DOCS_BLESS=1 cargo test -p qf-cli --test manual` and review the diff; without the variable, the test fails on any difference. See the [contributing guide](../../../CONTRIBUTING.md).

## Specification

- [Manuscrito de pesquisa (Portuguese, normative)](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md)
- [Research manuscript (English translation)](../../spec/QF-HDL-v0.1-Research-Manuscript.md)
