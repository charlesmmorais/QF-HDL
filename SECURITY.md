# Security policy / Política de segurança

## Supported versions

QF-HDL has no stable release yet. Security fixes go to the `main` branch and to the latest release.

## Reporting a vulnerability

**Do not open a public issue.** Report privately through GitHub:
**[Security → Report a vulnerability](https://github.com/charlesmmorais/QF-HDL/security/advisories/new)**.

*Não abra issue pública; use o link acima para relatar em privado. Pode escrever em português.*

Please include the affected component and version, a minimal reproduction, and the impact you expect.
You will get an acknowledgement within 7 days.
We will agree on a disclosure timeline with you, normally publishing an advisory once a fix is released, and we credit reporters who wish to be named.

## Threat model and scope

| Surface | Expectation |
|---|---|
| `qf` CLI | Reads only the files named on the command line; writes only the requested output (for example the QFC next to the source, or `-o`). |
| `qf mcp` | Local stdio only. The tools receive **source text, not paths**, never touch the file system or a shell, and run under resource limits (simulation memory checked before allocation, shots, enumerated branches). A way to escape these limits is in scope. |
| `qf lsp` | Local stdio; analyses documents sent by the editor. |
| QF Studio | Strict content security policy; no general file-system permission. Files are opened and saved only through native dialogs. |
| QFC files | Integrity (domain-separated SHA-256 over RFC 8785 bytes) detects accidental or naive tampering. It is **not** a signature: it does not authenticate who produced the file. |

Out of scope: denial of service by deliberately huge programs that run within the documented limits, and results of the *ideal* simulator being physically unrealistic (that is a documented modelling assumption).

Supply chain: CI runs `cargo-deny` (RustSec advisories, licenses, sources), `pnpm audit` and CodeQL. Release artifacts ship with SHA-256 checksums and GitHub build-provenance attestations; check one with `gh attestation verify <file> --repo charlesmmorais/QF-HDL`.
