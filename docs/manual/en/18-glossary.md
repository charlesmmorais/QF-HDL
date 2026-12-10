# 18. Glossary

[Contents](README.md) · Previous: [Diagnostics](17-diagnostics.md)

Terms used in this manual, with the Portuguese equivalent used by the normative manuscript and by the Portuguese version. Identifiers and reserved words are not translated.

| Term | In Portuguese | Definition | Chapter |
|---|---|---|---|
| Adjoint | Adjunto | The inverse of a unitary operation, U†; obtained with `adjoint`. | [5](05-unitaries-and-adjoint.md) |
| Ancilla | Ancilla | An auxiliary qubit allocated for an intermediate computation; it must be released explicitly. | [8](08-linear-ownership-and-effects.md) |
| Broadcasting | Difusão | Element-by-element application of a gate when the operands are arrays. | [6](06-gates.md) |
| Callable | Callable | A module or `unitary` block: what can be called. | [2](02-files-and-version.md) |
| Capability | Capacidade | An operation a fabric realizes directly: a core gate, `measure` or `reset`. | [9](09-fabrics.md) |
| Compile-time constant | Constante de elaboração | A value computed during elaboration, independent of measurements. | [3](03-types-and-expressions.md) |
| Deployment | Implantação | The binding of a module to a fabric (`deploy`), with its Synthesis Contract. | [10](10-deployments-and-contracts.md) |
| Diagnostic | Diagnóstico | An error (`E…`) or warning (`W…`) with a stable code, position, rule and, when possible, a suggestion. | [17](17-diagnostics.md) |
| Effect | Efeito | The class of action of a statement: U, A, M, D, C, Q, R or O. | [8](08-linear-ownership-and-effects.md#effects) |
| Elaboration | Elaboração | The static expansion of the program: generic instantiation, call expansion, loop unrolling and rule checking. | [4](04-modules.md) |
| Elaboration limit | Limite de elaboração | Maximum number of elaboration steps (2²⁰); exceeding it is E1020. | [15](15-limits.md) |
| Fabric | Malha | A model of the target hardware: sites, edges, capabilities, durations and errors. | [9](09-fabrics.md) |
| Hard constraint | Restrição obrigatória | A `require` condition that every accepted plan satisfies; evaluated in three-valued logic. | [10](10-deployments-and-contracts.md) |
| Independent verifier | Verificador independente | The component that checks the plan chosen by the synthesizer again, without trusting it. | [12](12-verifier.md) |
| Linear ownership | Propriedade linear | The rule under which each qubit has exactly one owner, is not copied and is not abandoned. | [8](08-linear-ownership-and-effects.md) |
| Metric | Métrica | A quantity of a plan named by a contract, such as `qubits`, `latency` or `risk`. | [10](10-deployments-and-contracts.md#metrics) |
| Module | Módulo | A unit of computation that allocates, measures, controls and returns results. | [4](04-modules.md) |
| Pareto set | Conjunto de Pareto | Non-dominated candidates: none is better than another on every metric. | [11](11-synthesis-results.md) |
| Plan | Plano | A physical circuit over the sites of a fabric, with maps, schedule and metrics. | [11](11-synthesis-results.md) |
| Port label | Rótulo de porta | A stable identity of a qubit, exported with `@port`, used by `place`. | [4](04-modules.md) |
| QFC evidence | Evidência QFC | A canonical, hashed JSON document that records a compilation and its verdict. | [13](13-qfc-evidence.md) |
| Quality label | Rótulo de qualidade | `optimal`, `best_found`, `inconclusive`, `proven_infeasible` or `no_plan_found`. | [11](11-synthesis-results.md#quality-labels) |
| Reproduction | Reprodução | Recompiling the source, which must produce a byte-identical QFC (`qf verify --source`). | [13](13-qfc-evidence.md) |
| Routing policy | Política de roteamento | Strategy used for interactions between non-neighboring sites: `swap`, `swap-restored`, `bridge` or `clean-transfer`. | [11](11-synthesis-results.md#placements-and-policies) |
| Run-time value | Valor de execução | A classical value that depends on a measurement result; integers and booleans only. | [3](03-types-and-expressions.md) |
| Site | Sítio | A physical position of a fabric that can hold a qubit. | [9](09-fabrics.md) |
| Switchable coupler | Acoplador comutável | An edge of a fabric that can be turned on or off during execution (`switchable`). | [9](09-fabrics.md) |
| Synthesis Contract | Contrato de Síntese | The hard constraints, optimization objectives and placement directives of a deployment. | [10](10-deployments-and-contracts.md) |
| Top-level module | Módulo de nível superior | A module elaborated directly by `qf run`, `qf circuit`, `qf export` or by a deployment. | [4](04-modules.md) |
| Translation report | Relatório de tradução | The list of `info` and `loss` entries produced by `qf import` and `qf export`. | [14](14-openqasm.md) |
| Verdict | Veredito | The independent verifier's result: `verified`, `failed` or `inconclusive`. | [12](12-verifier.md#verdicts) |

## Specification

- Manuscript, [Appendix B — Technical glossary and editorial conventions](../../spec/QF-HDL-v0.1-Research-Manuscript.md#appendix-b--technical-glossary-and-editorial-conventions).
