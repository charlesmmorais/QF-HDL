# Lesson 0 — Setup

[Contents](README.md) · Next: [The first qubit](01-first-qubit.md)

## Install the `qf` tool

QF-HDL is distributed as Rust source code.
You need [Rust](https://www.rust-lang.org/tools/install) 1.85 or later and Git.

```sh
git clone https://github.com/charlesmmorais/QF-HDL.git
cd QF-HDL
cargo install --path crates/qf-cli
```

`cargo install` builds the `qf` executable and installs it on your `PATH`.
The first build takes a few minutes.

> **Without installing:** inside the repository, `cargo run -q -p qf-cli -- <arguments>` runs the same tool.
> This tutorial always writes `qf`.

## Check the installation

Open a terminal in the tutorial's programs folder:

```sh
cd docs/tutorial/programs
```

Ask for the version and check the first program:

```console
$ qf --version
qf 0.1.0
$ qf check coin.qfhdl
ok: 0 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

`qf check` reads the program, checks the grammar, the names, the types and the qubit ownership rules, and reports what it found: here, one callable module, no fabric and no deployment.
Those last two concepts appear in lessons 7 and 8.

## An editor that understands QF-HDL (optional)

The project includes **QF Studio**, a desktop application with an editor, views of the circuit, the fabric and the plan, and a Learn mode with graded exercises.
See [`studio/README.md`](../../../studio/README.md) to build and open it.
There is also a language server (`qf lsp`) for LSP-compatible editors.
Neither is needed for this tutorial: a plain text editor is enough.

## Summary

- `qf --version` shows the installed version.
- `qf check FILE` checks a program without running it.
