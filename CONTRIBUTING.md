# Contributing to QF-HDL

*Contribuições em português são igualmente bem-vindas — issues, PRs e revisões podem ser escritos em português ou inglês.*

Thank you for helping. QF-HDL is a research project with an educational audience.
Contributions are judged on correctness, clarity and honesty of claims as much as on features.

## Ways to contribute

- **Report a bug** or **propose a feature** with the issue forms.
- **Question the specification.** Use the *Specification issue* form for ambiguities, gaps or errors in the manuscript.
- **Improve teaching material**: examples, Learn-mode lessons, translations.
- **Send code.** For anything non-trivial, open an issue first so we can agree on the approach.

## Development setup

| Tool | Version |
|---|---|
| Rust | stable, pinned by `rust-toolchain.toml` (MSRV 1.85 for the workspace, 1.94 for the Studio backend) |
| Node.js | ≥ 22 |
| pnpm | the version in `studio/package.json` (`packageManager`) |
| uv | for the conformance suite (Python and `pyparsing` are fetched automatically) |

```sh
cargo test --workspace                      # engine, CLI, MCP, LSP, golden contracts
cd studio && pnpm install && pnpm test      # Studio frontend
cargo test --manifest-path studio/src-tauri/Cargo.toml   # desktop IPC tests
uv run --no-project --with-requirements conformance/requirements.txt \
    python conformance/differential.py --qf target/debug/qf   # after `cargo build -p qf-cli`
```

CI runs all of the above plus `clippy`, `rustfmt`, `cargo doc`, an MSRV check, a `wasm32` check of the core, `cargo-deny` and CodeQL.
A PR merges only when the **CI passed** job is green.

## Engineering rules

- **One engine, many surfaces.** The CLI, MCP, LSP and Studio call `qf-api`, and none of them gets a less rigorous path.
- **The core stays portable.** The core crates (everything except `qf-cli`, `qf-mcp` and `qf-lsp`) do no I/O, read no clock and spawn no threads directly. This is what keeps `wasm32` builds working.
- **No `unsafe`.** The workspace forbids it.
- **Diagnostics are data.** A new error or warning code goes into the catalog in `qf-semantics/src/codes.rs` with an explanation, and gets a test that triggers it.
- **Versioned outputs.** JSON results carry a `qf.*.vN` schema. A breaking change needs a new version, never a silent change.
- **Golden contracts.** If the engine's output for the bundled examples changes, `studio_contract` fails. Review the difference, then regenerate with `QF_UPDATE_FIXTURES=1 cargo test -p qf-api --test studio_contract`.
- **Tutorial.** `docs/tutorial/` is executable: `cargo test -p qf-cli --test tutorial` runs every command of every lesson and compares the printed output. If you change CLI output, update the lessons in both languages (see [`docs/tutorial/README.md`](docs/tutorial/README.md)).
- **Reference manual.** `docs/manual/` is checked by `cargo test -p qf-cli --test manual`: every example and command runs with the documented output, the Portuguese and English chapters keep identical code blocks, grammar excerpts must come from manuscript §11, the diagnostics appendix must list the catalog of `crates/qf-semantics/src/codes.rs`, the CLI chapter must show the help of every subcommand, and links and anchors must resolve. A new diagnostic code or CLI flag therefore needs a manual update in both languages. After an intentional output change, `QF_DOCS_BLESS=1 cargo test -p qf-cli --test manual` rewrites the outputs that differ; review the diff (see [`docs/manual/en/README.md`](docs/manual/en/README.md)).
- **Studio UI text** lives in `studio/src/i18n/`. Every key must exist in both `en` and `pt-BR`, and a test enforces it.
- **Claims need evidence.** Do not label anything "optimal", "verified" or "faster" unless a test or a cited reference supports it, and state the scope.

## Changing the language

The manuscript [`docs/spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md`](docs/spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md) is normative.
[`docs/spec/QF-HDL-v0.1-Research-Manuscript.md`](docs/spec/QF-HDL-v0.1-Research-Manuscript.md) is its English translation and must be updated in the same PR.
The test `crates/qf-syntax/tests/translation.rs` fails if the two versions disagree on any grammar, program or recognizer code (comments and prose may differ).
Grammar or semantic changes go into a numbered revision, marked in the text, together with the implementation.
The conformance suite compares the Rust parser with the recognizer in Appendix C on every PR.
A grammar extension may land first only if it is recorded in `conformance/known-differences.json`, with a reason.

## Commits and pull requests

- Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat(compile): …`, `fix(studio): …`, `docs: …`).
- Keep each PR focused, and fill in the template.
- Update `CHANGELOG.md` under *Unreleased* for user-visible changes.
- By contributing, you agree that your contribution is licensed under the [Apache License 2.0](LICENSE) (section 5 of the license).

## Releases

Maintainers bump the version in `Cargo.toml`, `studio/package.json` and `studio/src-tauri/tauri.conf.json`, move *Unreleased* in the changelog to the new version, and push a tag `vX.Y.Z`.
The release workflow builds the CLI and the Studio installers, attaches checksums and provenance attestations, and leaves the release as a draft for review.
