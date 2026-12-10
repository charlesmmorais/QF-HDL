<div align="center">

<img src="studio/public/logo.svg" alt="" width="88" height="88">

# QF-HDL

**A description language for reconfigurable quantum architectures, with intent-driven, verified synthesis.**

[![CI](https://github.com/charlesmmorais/QF-HDL/actions/workflows/ci.yml/badge.svg)](https://github.com/charlesmmorais/QF-HDL/actions/workflows/ci.yml)
[![CodeQL](https://github.com/charlesmmorais/QF-HDL/actions/workflows/codeql.yml/badge.svg)](https://github.com/charlesmmorais/QF-HDL/actions/workflows/codeql.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](rust-toolchain.toml)

[Português](README.pt-BR.md) · [Getting started](docs/en/getting-started.md) · [Tutorial](docs/tutorial/en/README.md) · [Reference manual](docs/manual/en/README.md) · [Specification](docs/spec/QF-HDL-v0.1-Research-Manuscript.md) ([PT-BR, normative](docs/spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md)) · [Changelog](CHANGELOG.md)

</div>

---

> **Status: research prototype.** QF-HDL v0.1 is a proposed language with an experimental reference implementation.
> It is not a ratified standard, has no stable release yet, and has not been run on quantum hardware.
> Every claim below is backed by the test suite, within the limits stated in the [specification](docs/spec/QF-HDL-v0.1-Research-Manuscript.md) (Appendix A.3).

## Why QF-HDL

Circuit languages ask you to write *how* a program runs: which qubit sits where, and which SWAPs route an interaction.
QF-HDL separates three things:

| Entity | Describes |
|---|---|
| `module` | **What** to compute: linear qubit ownership and explicit effects (unitary, measure, discard, reconfigure…). |
| `fabric` | **Where** it can run: sites, fixed and *switchable* couplers, native gates, durations and error rates. |
| `deploy` | **Which guarantees** are needed: a *Synthesis Contract* of hard constraints (`require`) and ordered objectives (`prefer`). |

The compiler then compares every legal strategy (direct gate, SWAP, bridge, clean transfer, coupler reconfiguration) and picks a plan.
An **independent verifier** re-checks the chosen plan. The result is sealed in a reproducible **QFC** file: RFC 8785 canonical JSON plus SHA-256.

```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;  connect 1 <-> 2;  connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;  duration cx = 100ns;
    duration measure = 800ns;  duration configure = 300ns;
}

deploy Bell on AdaptiveLine {
    place ctrl at 0;
    place target at 3;
    require qubits <= 4;
    require latency <= 2us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}
```

```console
$ qf build examples/bell-adaptive.qfhdl
Bell@AdaptiveLine  optimal (two_qubit_gates = 1; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap+couplers
  placement   a→0  b→3
  metrics     qubits 2 · two-qubit gates 1 · depth 4 · latency 1.25 µs · reconfigurations 1
  strategies
    line 9   coupler         coupler 0<->3 switched on
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (15 independent checks)

$ qf verify examples/bell-adaptive.qfc --source examples/bell-adaptive.qfhdl
reproduced: byte-identical QFC regenerated from the source
```

Here the compiler switched on the long-range coupler instead of routing through SWAPs.
It also says *in what sense* the plan is optimal, rather than claiming global optimality.

## What is in the box

| Component | Description |
|---|---|
| **`qf` CLI** | `check`, `circuit`, `run`, `build`, `verify`, `explain`, `oracle`, `import`, `export`. Every command has a versioned `--json` output. |
| **Simulator** | Statevector, density matrix, exact branch enumeration for mid-circuit measurement and feedback, seeded sampling. |
| **Synthesis + verification** | Exhaustive placement search (up to 5 040 per policy), lexicographic objectives with a deterministic tie-break, an independent verifier that recounts every contract metric it can and checks equivalence numerically (15 checks), and QFC sealing and reproduction. A refuted plan is never exported. |
| **OpenQASM 3** | Import (3 and 2) and export of logical or physical plans, with an explicit report of what could not be translated. |
| **MCP server** | `qf mcp`: 9 read-only tools for AI agents (source in, structured results out; no file or shell access). |
| **LSP server** | `qf lsp`: diagnostics with quick fixes, hover, completion, go to definition. |
| **QF Studio** | Desktop app (Tauri 2) with a Learn mode for students, available in English and Brazilian Portuguese. See [`studio/`](studio/README.md). |
| **Conformance** | A differential test of the Rust parser against the specification's own grammar recognizer. See [`conformance/`](conformance/README.md). |

## Quick start

```sh
# Requires Rust ≥ 1.85; rustup picks the pinned stable toolchain from rust-toolchain.toml
cargo install --path crates/qf-cli --locked

qf check examples/teleport.qfhdl
qf run   examples/ghz.qfhdl --args 3 --shots 1000
qf build examples/bell-adaptive.qfhdl
qf explain E1005
```

QF Studio (Node ≥ 22 and pnpm):

```sh
cd studio
pnpm install
pnpm tauri dev
```

To use QF-HDL from an AI agent, register `qf mcp` as a stdio MCP server, for example `claude mcp add qfhdl -- qf mcp`.

Full walkthrough: **[docs/en/getting-started.md](docs/en/getting-started.md)**.

## Repository layout

```text
crates/
  qf-syntax     lexer, parser, AST, spans, diagnostics
  qf-semantics  elaboration, types, effects, linear ownership
  qf-ir         circuits and linear SSA
  qf-fabric     fabric model
  qf-compile    Adaptive Synthesis Engine (placement, routing, scheduling, contracts)
  qf-sim        simulation backends and statistics
  qf-verify     independent plan verifier
  qf-qfc        JCS (RFC 8785) and QFC sealing
  qf-interop    OpenQASM 3/2 import and export
  qf-api        the single versioned facade used by every surface
  qf-cli, qf-mcp, qf-lsp
studio/         QF Studio (Tauri 2 + React)
examples/       annotated programs     profiles/   reusable fabrics
conformance/    differential grammar tests
docs/           user documentation (en, pt-BR) and implementation strategy
```

The core crates do no I/O and spawn no threads, so they compile to `wasm32-unknown-unknown` and CI keeps it that way.
That leaves the door open for a browser version of the Studio.

## Teaching and research

- **[Tutorial: from zero to verified architecture](docs/tutorial/en/README.md)**, in English and Portuguese. Eleven lessons, from the first qubit to comparing fabrics and reading compilation evidence. Every command in it is run by the test suite, which checks the printed output.
- **[Reference manual](docs/manual/en/README.md)**, in English and Portuguese: syntax, semantics, rules, limits and diagnostics of each construct, the command-line reference and the diagnostics appendix. Its examples, help texts, grammar excerpts and diagnostic list are checked against the tools by the test suite.
- **Learn mode** in QF Studio has seven graded exercises. A test proves that each reference solution passes and that no starter passes.
- **Reproducibility.** Runs are seeded, QFC files reproduce byte for byte, and every JSON result names its schema and tool version.
- **Honest claims.** Plans are labelled `optimal` (with the scope of the proof), `best_found`, `inconclusive`, `proven_infeasible` or `no_plan_found`. Missing data yields *inconclusive* (W4002), never a silent pass.

If you use QF-HDL in academic work, please cite it. GitHub's **"Cite this repository"** button reads [`CITATION.cff`](CITATION.cff).

## Contributing

Contributions in English or Portuguese are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md).
Report security issues privately, as described in [SECURITY.md](SECURITY.md).

## License

[Apache License 2.0](LICENSE).
