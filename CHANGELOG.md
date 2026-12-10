# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).
Before 1.0, minor versions may contain breaking changes; they are called out explicitly.

## [Unreleased]

### Added

- **Language and specification.** Manuscript revision 4 adds the fabric `error` production to the EBNF and an extended diagnostic catalog. It also makes several rules normative: the contract metrics and tie-break order, the QFC format (`qf.qfc.v1`), stable solution-quality labels, bit-vector comparison, and time as integer picoseconds.
- **Manuscript revision 5** (Portuguese and English) answers an independent review of the whole text. It adds three precedents (Tezak et al.'s photonic QHDL, Twist, Qunity) and records open limits: the type system has no formal inference rules yet, `risk` ignores idle decoherence, exact verification stops at 20 qubits including references, the fabric grammar cannot express neutral-atom geometry, and modules with a result cannot be called (E1018). The grammar and program semantics are unchanged.
- **Tutorial** (`docs/tutorial/`): eleven lessons in English and Portuguese, from the first qubit to architecture design. Every command is executed by `crates/qf-cli/tests/tutorial.rs`, which compares the printed output.
- **English translation of the specification** (`QF-HDL-v0.1-Research-Manuscript.md`). The Portuguese manuscript remains normative, and a test keeps the grammar, programs and recognizer of both versions identical.
- **Toolchain** (`qf-syntax` → `qf-api`): parser with recovery and spans; elaboration with linear ownership and effects; fabric model; Adaptive Synthesis Engine (direct, SWAP, bridge, clean transfer and coupler reconfiguration; exhaustive placement up to 5 040 per policy; lexicographic contracts); independent plan verifier (12 checks); simulator (statevector, density matrix, exact branch enumeration, seeded sampling); QFC sealing with RFC 8785 and SHA-256; OpenQASM 3/2 import and export with loss reports.
- **Surfaces.** The `qf` CLI with versioned JSON output; an MCP server with 9 read-only tools; an LSP server with diagnostics, quick fixes, hover, completion and definition.
- **QF Studio** (desktop, Tauri 2): editor with code lenses and quick fixes; Fabric, Strategies, Timeline, Circuit, State, Measurement and Evidence panels; Learn mode with 7 graded exercises; command palette; English and Brazilian Portuguese; light and dark themes; a browser preview build.
- **Quality.** Differential conformance between the Rust parser and the specification's recognizer; golden Studio–engine contract fixtures; CI on Linux, Windows and macOS with an MSRV check, a `wasm32` check, `cargo-deny` and CodeQL.

[Unreleased]: https://github.com/charlesmmorais/QF-HDL/commits/main
