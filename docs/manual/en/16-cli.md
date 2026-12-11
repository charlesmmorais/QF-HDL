# 16. Command-line reference (`qf`)

[Contents](README.md) · Previous: [Implementation limits](15-limits.md) · Next: [Diagnostics](17-diagnostics.md)

`qf` is the QF-HDL command-line tool. Each subcommand reads files, calls the API of the reference implementation and prints text for people or, with `--json`, a versioned JSON result for programs and agents. The help texts below are the current output of `qf`: the test suite compares them with the tool on every run.

## Global options

```console
$ qf --help
The `qf` command-line tool for QF-HDL: check, run, build, verify, explain, oracle, import and export

Usage: qf [OPTIONS] <COMMAND>

Commands:
  check    Parse and check a source file; report every diagnostic
  circuit  Elaborate a module and print its logical circuit
  run      Simulate a module (exact distribution when tractable, plus seeded shots)
  build    Synthesize a deployment, verify the plan independently and write its QFC
  verify   Check a QFC file's integrity; with `--source`, rebuild it and compare
  explain  Explain a diagnostic code (`qf explain E1005`), or list them all
  oracle   Exact minimum CX count for a long-range CX on a line of qubits
  import   Translate an OpenQASM 3 or 2 program into QF-HDL
  export   Export a module (logical) or a deployment plan (physical) to OpenQASM 3
  mcp      Serve the Model Context Protocol over stdio (for AI agents)
  lsp      Serve the Language Server Protocol over stdio (for editors)
  help     Print this message or the help of the given subcommand(s)

Options:
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

```console
$ qf --version
qf [..]
```

`--json` and `--color` apply to every subcommand and may appear before or after the subcommand name. With `--color auto`, colors are used when standard error is a terminal and the `NO_COLOR` environment variable is not set; `--json` never uses colors.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success. |
| 1 | The input was examined and is wrong: error diagnostics, verification not passed, divergent reproduction, impossible translation. |
| 2 | The request could not be carried out: incorrect usage, missing file, ambiguous selection (for example, several modules without `--module`). |

Warnings (`W…`) do not change the exit code.

## JSON output

With `--json`, standard output holds a single JSON document. The `schema` member identifies the format and its version; a consumer should reject schemas it does not know.

| Command | Schema |
|---|---|
| `qf check` | `qf.check.v1` |
| `qf check --syntax-only` | `qf.syntax.v1` |
| `qf circuit` | `qf.circuit.v1` |
| `qf run` | `qf.run.v1` |
| `qf build` | `qf.build.v1` |
| `qf verify` | `qf.integrity.v1`; with `--source`, `qf.reproduce.v1` |
| `qf explain` | `qf.explain.v1` (list without a code: array of entries) |
| `qf oracle` | `qf.oracle.v1` |
| `qf import` | `qf.import.v1` |
| any usage failure | `qf.error.v1`, with `kind` and `message` |

The JSON output of `qf export` does not carry the `schema` member yet: it holds `text` (the OpenQASM program) and `report`.

Example:

<!-- file: tiny.qfhdl -->
```qfhdl
qfhdl 0.1;

module Tiny() -> bit {
    qubit q;
    let m = measure q;
    discard q;
    return m;
}
```

```console
$ qf --json check tiny.qfhdl
{
  "schema": "qf.check.v1",
  "ok": true,
  "errors": 0,
  "warnings": 0,
  "diagnostics": [],
  "callables": [
    {
      "name": "Tiny",
      "kind": "module",
      "generics": [],
      "instances": [
        []
      ],
      "effects": [
        "allocate",
        "measure",
        "discard_or_reset"
      ],
      "ports": []
    }
  ],
  "fabrics": [],
  "deploys": []
}
```

## Subcommands

### `qf check`

Parses and checks a file and reports every diagnostic ([chapter 17](17-diagnostics.md)). With `--syntax-only`, checks the grammar only.

```console
$ qf check --help
Parse and check a source file; report every diagnostic

Usage: qf check [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
      --syntax-only    Check the surface grammar only (no names, types, ownership or fabrics)
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

### `qf circuit`

Elaborates a module and prints its logical circuit, followed by the `effects:` line ([chapter 8](08-linear-ownership-and-effects.md#effects)). Calls are expanded, loops unrolled and arrays split into elements.

```console
$ qf circuit --help
Elaborate a module and print its logical circuit

Usage: qf circuit [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
  -m, --module <MODULE>  Module to use (default: the only module of the file)
      --args <ARGS>      Generic arguments, e.g. `--args 4` or `--args 3,2`
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf run`

Simulates a module in the ideal model, without noise or timing. When tractable, it computes the exact distribution (column `exact`) and draws `--shots` samples with seed `--seed`; the same seed reproduces the same counts. The default seed, 85961500, is the same in the MCP server and in QF Studio: the same program, with the same shots and seed, gives the same counts in all three.

```console
$ qf run --help
Simulate a module (exact distribution when tractable, plus seeded shots)

Usage: qf run [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
  -m, --module <MODULE>  Module to use (default: the only module of the file)
      --args <ARGS>      Generic arguments, e.g. `--args 4` or `--args 3,2`
      --shots <SHOTS>    Number of shots to sample [default: 1024]
      --seed <SEED>      Seed of the sampler (runs are reproducible) [default: 85961500]
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf build`

Synthesizes a deployment, checks the chosen plan with the independent verifier and writes the QFC evidence. Ends with exit code 1 if the verdict is not `verified`. The semantics are described in chapters [10](10-deployments-and-contracts.md) (deployments), [11](11-synthesis-results.md) (results), [12](12-verifier.md) (verifier) and [13](13-qfc-evidence.md) (evidence).

```console
$ qf build --help
Synthesize a deployment, verify the plan independently and write its QFC

Usage: qf build [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
      --deploy <DEPLOY>  Deployment to build: `Module@Fabric` or a module name (default: the only one)
  -o, --output <OUTPUT>  Where to write the QFC (default: next to the source, `.qfc`)
      --no-qfc           Do not write a QFC file
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf verify`

Without `--source`, checks the integrity of a QFC file (schema and hash). With `--source`, rebuilds the plan from the source and requires an identical result, section by section.

```console
$ qf verify --help
Check a QFC file's integrity; with `--source`, rebuild it and compare

Usage: qf verify [OPTIONS] <QFC>

Arguments:
  <QFC>

Options:
      --source <SOURCE>  Source the QFC was built from: regenerate and require a byte-identical result
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf explain`

Explains a diagnostic code or, without an argument, lists the whole catalog. Codes are case-insensitive.

```console
$ qf explain --help
Explain a diagnostic code (`qf explain E1005`), or list them all

Usage: qf explain [OPTIONS] [CODE]

Arguments:
  [CODE]

Options:
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

### `qf oracle`

Computes, by exhaustive search, the minimum number of CX gates needed to realize a CX between two qubits of a line, with or without restoring the final order of the qubits. It is the restricted model of the manuscript's Appendix A.2: CX between neighbors in both directions, no other gates.

```console
$ qf oracle --help
Exact minimum CX count for a long-range CX on a line of qubits

Usage: qf oracle [OPTIONS] --qubits <QUBITS> --control <CONTROL> --target <TARGET>

Options:
      --qubits <QUBITS>    Number of qubits on the line
      --control <CONTROL>
      --target <TARGET>
      --restore            Require the original qubit order at the end
      --json               Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>      When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help               Print help
  -V, --version            Print version
```

```console
$ qf oracle --qubits 3 --control 0 --target 2 --restore
min CX = 4 CX(q0 → q2) on a 3-qubit line, layout restored
  sequence    cx 0,1; cx 1,2; cx 0,1; cx 1,2
  breadth-first search over GF(2) linear reversible maps (exact) (89 states explored)
```

### `qf import`

Translates OpenQASM 3.0 or 2.0 into QF-HDL ([chapter 14](14-openqasm.md#import)).

```console
$ qf import --help
Translate an OpenQASM 3 or 2 program into QF-HDL

Usage: qf import [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
      --module <MODULE>  Name of the generated module (default: from the file name)
  -o, --output <OUTPUT>  Where to write the QF-HDL source (default: standard output)
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf export`

Translates a module (logical export) or the physical plan of a deployment into OpenQASM 3.0 ([chapter 14](14-openqasm.md#logical-export)).

```console
$ qf export --help
Export a module (logical) or a deployment plan (physical) to OpenQASM 3

Usage: qf export [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
  -m, --module <MODULE>   Module to use (default: the only module of the file)
      --args <ARGS>       Generic arguments, e.g. `--args 4` or `--args 3,2`
      --deploy <DEPLOY>   Export the physical plan of this deployment instead of a module
      --physical          Export the physical plan of the only deployment
      --require-verified  Physical export only: refuse a plan the independent verifier could not decide (inconclusive), not only a refuted one
      --reset             Emit `reset` after the declaration (QF-HDL allocates qubits in |0⟩)
  -o, --output <OUTPUT>
      --json              Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>     When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help              Print help
  -V, --version           Print version
```

### `qf mcp`

Serves the Model Context Protocol over standard input and output, for AI agents. It exposes the tools `qfhdl_check`, `qfhdl_circuit`, `qfhdl_run`, `qfhdl_build`, `qfhdl_reproduce`, `qfhdl_explain`, `qfhdl_oracle`, `qfhdl_import_openqasm` and `qfhdl_export_openqasm`, which call the same API as the command line.

```console
$ qf mcp --help
Serve the Model Context Protocol over stdio (for AI agents)

Usage: qf mcp [OPTIONS]

Options:
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

### `qf lsp`

Serves the Language Server Protocol over standard input and output, for editors: diagnostics, hover information, go to definition, document symbols, completion and quick fixes.

```console
$ qf lsp --help
Serve the Language Server Protocol over stdio (for editors)

Usage: qf lsp [OPTIONS]

Options:
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

## See also

- Tutorial, [Lesson 0 — Setup](../../tutorial/en/00-setup.md) for installation.

## Specification

- Manuscript, [§12 Rust engine and compilation architecture](../../spec/QF-HDL-v0.1-Research-Manuscript.md#12-rust-engine-and-compilation-architecture) and [§13 Internal MCP](../../spec/QF-HDL-v0.1-Research-Manuscript.md#13-internal-mcp-making-the-engine-natively-accessible-to-ai).
