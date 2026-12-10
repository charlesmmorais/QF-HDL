# Getting started with QF-HDL

*[Versão em português](../pt-BR/primeiros-passos.md)*

This guide takes you from installation to a verified, reproducible synthesis in about fifteen minutes.
The reference is the [specification manuscript](../spec/QF-HDL-v0.1-Research-Manuscript.md), an English translation of the normative [Portuguese original](../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md).
This guide is self-contained.

## 1. Install

```sh
git clone https://github.com/charlesmmorais/QF-HDL.git
cd QF-HDL
cargo install --path crates/qf-cli --locked   # installs the `qf` command
qf --version
```

Prebuilt binaries and Studio installers are attached to each [GitHub release](https://github.com/charlesmmorais/QF-HDL/releases), with SHA-256 checksums and build-provenance attestations.

## 2. Check a program

Every QF-HDL file starts with `qfhdl 0.1;`. Qubits are **linear resources**: each one must end its life explicitly.
Save this as `leak.qfhdl`:

```qfhdl
qfhdl 0.1;
module Leak() {
    qubit a;
    h a;
}
```

```console
$ qf check leak.qfhdl
error[E1005]: qubit `a` is never released
 --> leak.qfhdl:3:11
  |
3 |     qubit a;
  |           ^ allocated here
5 | }
  | - scope ends while it is still alive
  = help (not verified): add `discard a;` before the end of the scope
```

Every diagnostic has a code. Run `qf explain E1005` for the explanation, or `qf explain` for the whole catalog.
Suggestions say whether they were verified.

## 3. Simulate

```console
$ qf run examples/ghz.qfhdl --args 3 --shots 1000
outcome result[0] result[1] result[2]  1000 shots, seed 85961500
  000      500  ████████████████████                      exact 0.500000
  111      500  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

The **exact** column comes from enumerating every measurement branch, so it is not an estimate.
The shot counts are sampled with a fixed seed: rerunning gives the same counts, and `--seed` changes them.
`--args 3` instantiates the generic module `GHZ<const N: uint>`.

`qf circuit FILE` prints the elaborated circuit: loops unrolled, calls inlined, classical feedback kept as `if`.

Modules compose. A module that declares a result is called with `let`, and a generic module is instantiated at the call site: `let far = Teleport(msg);`, `Spread<3>(q);`.
An `in` argument is consumed by the call, and the returned qubit belongs to the caller, which must release it.
`examples/teleport-relay.qfhdl` chains two teleportations; run it with `qf run examples/teleport-relay.qfhdl --module Relay`.

## 4. Describe the hardware and the contract

A `fabric` declares what the target offers. A `deploy` block states what you need:

```qfhdl
fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;  connect 1 <-> 2;  connect 2 <-> 3;
    switchable 0 <-> 3 initially off;     // a coupler the compiler may switch on
    native { h, x, z, cx, measure, reset };
    duration cx = 100ns;  duration measure = 800ns;  duration configure = 300ns;
    duration h = 50ns;
}

deploy Bell on AdaptiveLine {
    place ctrl at 0;                       // `ctrl` is a label exported with @port(ctrl)
    place target at 3;
    require latency <= 2us;                // hard constraint: every accepted plan satisfies it
    prefer minimize two_qubit_gates;       // objectives, in lexicographic order
    prefer minimize latency;
}
```

Contract metrics: `qubits`, `latency`, `two_qubit_gates`, `depth`, `risk`, `preserve_layout`, `gates`, `swaps`.
If the fabric does not declare a duration, `latency` cannot be computed, and `require latency …` is reported as **inconclusive** (W4002) rather than assumed to hold.

## 5. Synthesize and verify

```console
$ qf build examples/bell-adaptive.qfhdl
Bell@AdaptiveLine  optimal (two_qubit_gates = 1; gate-by-gate synthesis: …)
  metrics     qubits 2 · two-qubit gates 1 · depth 4 · latency 1.25 µs · reconfigurations 1
  strategies
    line 9   coupler         coupler 0<->3 switched on
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (15 independent checks)
```

How to read this:

- **Quality label.** `optimal` always comes with a *scope*: the lower bound that proves it. Other labels are `best_found`, `inconclusive`, `proven_infeasible` and `no_plan_found`. A heuristic that finds nothing is never reported as proof of infeasibility.
- **Verifier.** A separate component re-checks the chosen plan: maps, native gates, connectivity, placement, counts, timing, requirements, and equivalence with the logical program.
- **QFC.** `qf build` writes `bell-adaptive.qfc`, a canonical JSON record of the plan sealed with SHA-256.

Reproduce it anywhere:

```console
$ qf verify examples/bell-adaptive.qfc --source examples/bell-adaptive.qfhdl
reproduced: byte-identical QFC regenerated from the source
```

## 6. OpenQASM 3

```sh
qf export examples/ghz.qfhdl --args 3            # logical circuit
qf export examples/bell-adaptive.qfhdl --physical  # the synthesized physical plan
qf export examples/bell-adaptive.qfhdl --physical --require-verified  # only if the verifier proved it
qf import program.qasm -o program.qfhdl          # OpenQASM 3 or 2 → QF-HDL
```

Translations print an explicit report of anything that has no exact counterpart.
For example, `discard` has no OpenQASM statement.

## 7. QF Studio

```sh
cd studio && pnpm install && pnpm tauri dev
```

The Studio runs the same engine as the CLI. It shows the fabric (drag a qubit to rewrite its `place` rule), every synthesis candidate and why the winner won, the schedule, the logical versus physical circuit, the quantum state, measurement statistics and the evidence.
Press **F1** for Learn mode (7 graded exercises) and **Ctrl+K** for the command palette.
The interface is available in English and Brazilian Portuguese.

## 8. Editors and AI agents

- **Editors.** `qf lsp` is a Language Server: configure your editor to start it for `*.qfhdl` files.
- **AI agents.** `qf mcp` is a Model Context Protocol server over stdio, for example `claude mcp add qfhdl -- qf mcp`. Its nine tools (`qfhdl_check`, `qfhdl_run`, `qfhdl_build`, …) are read-only and take source text, never file paths. The compiler stays the authority: the agent gets the same diagnostics and evidence as you.

## Next steps

- Follow the [tutorial](../tutorial/en/README.md), eleven tested lessons from the first qubit to architecture design.
- Read the annotated [`examples/`](../../examples) (teleportation, reset by feedback, echo) and the reusable fabrics in [`profiles/`](../../profiles).
- The specification covers the type system (§6), Synthesis Contracts (§7.2), the QFC format (§7.3) and the grammar (§11).
