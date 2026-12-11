# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).
Before 1.0, minor versions may contain breaking changes; they are called out explicitly.

## [Unreleased]

### Added

- **Reference manual** (`docs/manual/`), in Portuguese and English: lexical structure, files and version, types and expressions, modules and calls, `unitary` and `adjoint`, gates with their matrices, measurement and control, linear ownership and effects, fabrics, deployments and Synthesis Contracts (with the exact definition of every metric), synthesis results and quality labels, the independent verifier and its verdicts, QFC evidence and reproduction, OpenQASM import with logical and physical export, implementation limits, the `qf` command-line reference, a diagnostics appendix and a glossary. `crates/qf-cli/tests/manual.rs` runs every example and command against the tools, requires identical code blocks in both languages, checks that grammar excerpts come from manuscript §11, that the diagnostics appendix lists the catalog, that the CLI chapter shows the help of every subcommand, and that links and anchors resolve. The tutorial and the manual share one test harness (`crates/qf-cli/tests/support/`), which gains an opt-in `QF_DOCS_BLESS=1` mode to rewrite outputs after intentional changes.
- **Studio: New file** (#23). A *New* button and Ctrl+N open an untitled buffer with a minimal valid program; the first Save asks where to save. New, Open, Examples and OpenQASM import now ask before discarding unsaved changes.
- **Studio: shots and seed** (#23). Two toolbar fields set the number of samples (1 to 1,000,000) and the sampler seed. They are validated and persisted between sessions.
- **Strict physical export** (#24). `qf export --physical --require-verified` (also `require_verified` in the API's `ExportTarget::Physical` and in the MCP export tool) refuses a plan the verifier could not decide, not only a refuted one. The new error `not_verified` lists each undecided check with what would make it decidable, for example declaring the missing durations. Without the flag, behaviour is unchanged: an inconclusive plan is exported marked `NOT VERIFIED`.

### Changed

- **The specification manuscripts moved to `docs/spec/`** (`docs/spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md`, normative, and its English translation `docs/spec/QF-HDL-v0.1-Research-Manuscript.md`), next to the guides and the tutorial. Their content is unchanged. Links to the old root paths on `main` no longer resolve; links that point to the `v0.1.0` tag still do.
- **One default seed.** The desktop Studio sampled with seed 7, while `qf run`, the MCP server and the Studio's browser preview use 85961500. The Studio now uses 85961500 too. A test checks that the Studio's defaults equal the engine's, and that the Studio and `qf run` sample identical counts for the same program, shots and seed, on every bundled example.

### Fixed

- **Out-of-range messages name an inclusive range.** A site or index out of range said `valid sites are 0..3` for a 3-site fabric, Rust's half-open notation, which reads as if site 3 existed. It now says `valid sites are 0 to 2` (also for array indices, E1008).

## [0.1.0] - 2026-12-10

First release. The language specification v0.1 is frozen at manuscript revision 7: later language changes go to v0.2, and v0.1 receives only corrections of factual errors. Revision 7 records the verifier corrections listed first under Changed and Fixed, which two independent analyses of revision 6 found in the code; the EBNF is unchanged and valid programs keep their meaning.

### Added

- **Calls to modules with a result and to generic modules** (manuscript revision 6, §8.2, §11). `let r = M(args);` binds the value a module returns, and `M<3>(q);` or `let r = M<N, 2>(q);` instantiates the callee's generic constants at the call site. Linear ownership extends across the call: an `in` argument is consumed (E1001 on reuse, including the caller's old name when the callee returns the same qubit), a returned qubit is owned by the caller and must be released (E1005, also when a call statement drops it), binding a call that returns nothing is E1014, and generic arity is checked (E1015). The EBNF gains `call_expr`; the Rust parser and the Appendix C recognizer agree on the new cases and on seeded mutations. Tutorial lesson 6 now calls a reusable `Teleport` module, and `examples/teleport-relay.qfhdl` chains two teleportations.
- **Language and specification.** Manuscript revision 4 adds the fabric `error` production to the EBNF and an extended diagnostic catalog. It also makes several rules normative: the contract metrics and tie-break order, the QFC format (`qf.qfc.v1`), stable solution-quality labels, bit-vector comparison, and time as integer picoseconds.
- **Manuscript revision 5** (Portuguese and English) answers an independent review of the whole text. It adds three precedents (Tezak et al.'s photonic QHDL, Twist, Qunity) and records open limits: the type system has no formal inference rules yet, `risk` ignores idle decoherence, exact verification stops at 20 qubits including references, the fabric grammar cannot express neutral-atom geometry, and modules with a result cannot be called (E1018; lifted by revision 6). The grammar and program semantics are unchanged.
- **Tutorial** (`docs/tutorial/`): eleven lessons in English and Portuguese, from the first qubit to architecture design. Every command is executed by `crates/qf-cli/tests/tutorial.rs`, which compares the printed output.
- **English translation of the specification** (`QF-HDL-v0.1-Research-Manuscript.md`). The Portuguese manuscript remains normative, and a test keeps the grammar, programs and recognizer of both versions identical.
- **Toolchain** (`qf-syntax` → `qf-api`): parser with recovery and spans; elaboration with linear ownership and effects; fabric model; Adaptive Synthesis Engine (direct, SWAP, bridge, clean transfer and coupler reconfiguration; exhaustive placement up to 5 040 per policy; lexicographic contracts); independent plan verifier (12 checks); simulator (statevector, density matrix, exact branch enumeration, seeded sampling); QFC sealing with RFC 8785 and SHA-256; OpenQASM 3/2 import and export with loss reports.
- **Surfaces.** The `qf` CLI with versioned JSON output; an MCP server with 9 read-only tools; an LSP server with diagnostics, quick fixes, hover, completion and definition.
- **QF Studio** (desktop, Tauri 2): editor with code lenses and quick fixes; Fabric, Strategies, Timeline, Circuit, State, Measurement and Evidence panels; Learn mode with 7 graded exercises; command palette; English and Brazilian Portuguese; light and dark themes; a browser preview build.
- **Quality.** Differential conformance between the Rust parser and the specification's recognizer; golden Studio–engine contract fixtures; CI on Linux, Windows and macOS with an MSRV check, a `wasm32` check, `cargo-deny` and CodeQL.

### Changed

- **`qubits` has a precise definition**: the peak number of sites holding state at once, where a site holds state from its first to its last use (or from the start / to the end when a qubit is placed there). Both the compiler and the verifier compute it from the physical plan. It is conservative, so some candidates report more sites than before (for example a `swap-restored` route counts the sites it must restore); no selected plan of the examples or lessons changed.
- **JSON:** `metrics.swaps` may be `null` (unknown), and the verification report's `recomputed` object gains `qubits`, `depth` and `risk`. The report schema stays `qf.verify.v1`, since the change only adds fields.
- **Terminology:** the verifier's report and the manuscript describe equivalence as a numerical check by branch enumeration within declared resource limits and an FP64 tolerance of 10⁻⁹, not as exact equivalence.
- **E1018 is narrowed** to classical parameters without a source of values (in a top-level module or a `unitary` block); calls to generic modules and to modules with a result no longer report it. The diagnostic catalog explains the new call rules under E1001, E1005 and E1015.

### Fixed

- **The verifier no longer takes metrics from the compiler.** It inherited `qubits`, `depth`, `risk` and `swaps` from the plan under check and evaluated `require` on them, so a wrong claim could pass as `verified`. It now recomputes every metric a contract can name from the physical plan and the fabric, refutes a plan whose claim differs (new checks `depth`, `occupancy` and `risk`), and evaluates requirements only on recomputed values. `swaps` cannot be attributed from the physical plan, so for the verifier it is unknown and `require swaps` is inconclusive.
- **`risk` is no longer a partial sum.** It counted only operations with a declared `error` rate, so a plan could meet `require risk` without counting its noisiest gate. It is now unknown unless every operation the plan uses has a rate, and `require risk` is then W4002 (inconclusive), as for `latency` (§7.2). Tutorial lesson 10 declares a rate for every operation, so its `risk` values now cover the whole plan.
- **Physical OpenQASM 3 export respects the verdict.** A plan the verifier refuted is no longer exported (`ApiError::Refuted`); an inconclusive one is exported marked `NOT VERIFIED` in the text and in the translation report; a verified one says so in a comment.
- **Elaboration is bounded.** Unrolling loops and inlining calls stops with the new error E1020 after 1,048,576 steps. Before, a short source such as two nested loops over 10⁵ could hang `qf check`, the language server or the MCP server.
- **`qf check` resolves deployment targets.** A `deploy` naming an undeclared module or fabric, a `unitary`, or the wrong number of generic arguments now fails `check` with E4005, as `qf build` already did. Before, `check`, the LSP and the Studio editor accepted such a file without any diagnostic.
- **Elaboration no longer panics** when both branches of an `if` on a measurement result allocate qubits; qubits allocated inside a branch are checked by that branch's scope and excluded from the branch join (E1004).

[Unreleased]: https://github.com/charlesmmorais/QF-HDL/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/charlesmmorais/QF-HDL/releases/tag/v0.1.0
