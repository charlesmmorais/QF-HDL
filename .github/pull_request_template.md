## What and why

<!-- What does this change, and what problem does it solve? Link the issue: "Closes #…". -->

## How it was verified

<!-- Tests added or updated, commands run, screenshots for Studio changes. -->

## Checklist

- [ ] `cargo fmt --all`, `cargo clippy --workspace --all-targets` and `cargo test --workspace` pass.
- [ ] Studio changes: `pnpm lint`, `pnpm typecheck`, `pnpm test` pass; new UI text exists in **both** `en` and `pt-BR`.
- [ ] Changes to engine output that the Studio consumes: fixtures regenerated with `QF_UPDATE_FIXTURES=1` and reviewed.
- [ ] Language or grammar changes: the manuscript is updated in a marked revision (Portuguese and English), and `conformance/` passes.
- [ ] New diagnostics are in the catalog (`qf explain`) with an explanation.
- [ ] `CHANGELOG.md` updated under *Unreleased* (skip for internal-only changes).
- [ ] Claims in docs or messages are backed by a test or a reference (no unverified "optimal", "verified" or performance claims).
