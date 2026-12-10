# QF Studio

Desktop environment for QF-HDL: write a program, simulate it, synthesize it
onto a physical fabric and inspect the evidence that the plan is correct.
*Ambiente desktop do QF-HDL — veja a seção em português abaixo.*

## Architecture

| Layer | Where | Notes |
|---|---|---|
| Engine | `crates/qf-api` | The same toolchain as the `qf` CLI and the MCP/LSP servers. |
| Native bridge | `src-tauri/` | Tauri 2 commands over `qf-api`, run on worker threads. No general file-system permission: files go through native dialogs only. |
| Engine client | `src/engine/` | `EngineClient` interface. `TauriEngine` (desktop) and `ReplayEngine` (browser preview and tests). Every response is validated with runtime schemas (`schemas.ts`). |
| Platform | `src/platform/` | `FileSystemPort`: native dialogs on desktop, file input/download on the web. |
| UI | `src/` | React 19, Zustand, CodeMirror 6, i18next (PT-BR/EN). ESLint forbids importing Tauri outside the two adapters. |

The editor is CodeMirror 6 rather than Monaco: it is a fraction of the size,
needs no web workers (simpler under the strict desktop CSP) and its extension
model fits engine-backed features (diagnostics, hover, completion, code lenses).

### Contract with the engine

`crates/qf-api/tests/studio_contract.rs` records the engine's output for the
bundled examples into `src/engine/fixtures/`. The frontend tests validate those
fixtures against the runtime schemas, and the browser preview replays them. A
change in the engine's output fails the Rust test until the fixtures are
reviewed and regenerated:

```sh
QF_UPDATE_FIXTURES=1 cargo test -p qf-api --test studio_contract
```

Learn mode is defined once in `src/learn/lessons.json`;
`crates/qf-api/tests/studio_lessons.rs` proves that every reference solution
passes and every starter fails.

## Panels

Fabric (drag a qubit to rewrite its `place` rule) · Strategies (every candidate,
Pareto view, why the plan won, what-if on `prefer` order) · Timeline (schedule,
critical path, inserted and conditional operations) · Circuit (logical vs
physical, with the reason for each inserted operation) · State (Bloch spheres,
concurrence, amplitudes — labelled as simulator observation) · Measurement
(Wilson intervals, χ² goodness of fit) · Evidence (verification checks,
assumptions, QFC hash, the equivalent CLI and MCP calls).

Keyboard: `Ctrl+K` palette · `Ctrl+Enter` simulate · `Ctrl+Shift+Enter`
synthesize · `Alt+1…7` panels · `F1` Learn · `F12`/`Ctrl+click` go to
definition.

## Development

```sh
pnpm install
pnpm tauri dev        # desktop app with the native engine
pnpm dev:web          # browser preview (replays the bundled examples)
pnpm test && pnpm lint && pnpm typecheck
cargo test --manifest-path src-tauri/Cargo.toml   # IPC tests on the mock runtime
pnpm tauri build      # installers
```

---

## Em português

O QF Studio é o ambiente desktop do QF-HDL: escreva um programa, simule,
sintetize para um fabric físico e examine as evidências de que o plano está
correto. A interface está em português e inglês (troca no canto superior
direito). O motor é o mesmo da CLI `qf` e dos servidores MCP/LSP, então o
Studio, a linha de comando e os agentes produzem exatamente o mesmo QFC.

O modo **Aprender** (`F1`) traz sete exercícios — par de Bell, posse de
qubits, roteamento, realimentação, adjoint, GHZ genérico e teletransporte —
conferidos pelo próprio motor.
