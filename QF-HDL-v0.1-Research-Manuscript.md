# QF-HDL
## A description language for reconfigurable quantum architectures
### Foundations, state of the art, language design and intent-driven compilation

**Q-Fabric Project — Technical research manuscript, version 0.1 — editorial and technical revision 7**  
**Date and revision:** December 10, 2026 — revision 7 of the v0.1 specification under development. Compatible with the revision 6 examples, with no change to the EBNF; makes the `risk` metric strict, defines `qubits`, requires the verifier to recompute every metric, bounds elaboration (E1020) and makes physical export depend on the verifier's verdict (§6.2, §7.2, §7.4, §11). An experimental reference implementation exists; there is no stable release yet.  
**Status:** scientific proposal and preliminary specification, accompanied by an experimental reference implementation in Rust (no stable release); it is neither a ratified standard nor a physical device.

> **About this translation.** This is the English translation of the Portuguese manuscript [`QF-HDL-v0.1-Manuscrito-de-Pesquisa.md`](QF-HDL-v0.1-Manuscrito-de-Pesquisa.md), which remains the **normative** text: if the two differ, the Portuguese version prevails. Grammar, QF-HDL programs and the Appendix C recognizer are kept byte-identical to the original (only comments are translated), and a test enforces it. Section numbers, diagnostic codes and reference keys are the same in both versions.

> The complexity of deciding how to execute a quantum program should reside mainly in the compiler and in the architecture model, not in the code the user has to write. Describing what one wants to build, where it can be implemented and which guarantees are needed should be simpler than describing every routing decision by hand.

## Abstract

We propose QF-HDL (Quantum Fabric Hardware Description Language), a textual language for describing virtual reconfigurable quantum architectures and their programs, with a compilation and simulation engine planned in Rust. Unlike an exclusively circuit-level notation, the proposal adopts three entities: **fabric** (capabilities and resources), **module** (computational semantics) and **deployment** (Synthesis Contract: hard constraints and optimization objectives). Linear types and explicit effects distinguish unitary evolution, measurement, discard, reconfiguration and communication. The compiler may choose direct gates, SWAP, bridge gates, reconfiguration, movement or teleportation when the target and the policy allow it. Extensible profiles represent qubit technologies, error correction and physical constraints. An integrated Model Context Protocol (MCP) server is planned so that artificial intelligence (AI) agents can query, write and validate code through the same application programming interface (API) used by the command-line interface (CLI). The contribution of this integration is a research hypothesis to be evaluated through benchmarks, verification and usability experiments; absolute novelty is not claimed.

**Keywords:** hardware description language; quantum compilation; field-programmable qubit arrays (FPQA); linear ownership; quantum error correction; entanglement; teleportation; Rust; Model Context Protocol.

**Revision 3 record.** The independent technical review received on December 9, 2026 led to corrections of routing minima, comparative criteria, measurement, encapsulation, EBNF and documentation. We adopted ASE and state-aware analysis as proposals; we kept SWAP examples for teaching, relational time as a separate laboratory and exact lexicographic ordering in the core. The percentage tolerance remains experimental. The Python parser and the mathematical checks were executed locally; the bibliography and benchmarking protocols remain subject to review and pre-registration. There is no comparative performance data for the engine.

**Revision 4 record.** The reference implementation (compiler, simulator, verifier, CLI, MCP and LSP servers and the QF Studio environment) exposed gaps that revision 3 left open. This revision resolves them in the text itself, without silently changing the meaning of valid programs: (i) the EBNF gains the `error` production of `fabric`, used by the risk metric (§7.2, §11); (ii) the diagnostic catalog now enumerates the codes of lexical analysis, elaboration and the contract (§6.2); (iii) bit-vector comparison, the reservation of gate names, the `parallel` diagnostic, the treatment of missing durations and the representation of time as integer picoseconds become normative (§11); (iv) the QFC format is fixed — schema, hash domain and reproduction check (§7.3); (v) solution-quality labels and the scope of optimality receive stable names (§12.4); (vi) the status of the ASE (§7.4), the workspace (§12.1) and the MCP (§13) is recorded. Appendix A.3 lists what the implementation checks automatically, and Appendix C.1 describes the differential test between the Rust parser and this specification's recognizer. There is still no comparative performance data, no pre-registered benchmark and no execution on hardware.

**Revision 5 record.** An independent technical and scientific review, received on December 10, 2026, assessed the whole manuscript. Revision 5 takes in what it raised that the text did not yet record, without changing the EBNF or the meaning of programs: (i) three bibliographic precedents — the photonic QHDL of Tezak et al. (§2.2) and the type systems of Twist and Qunity (§2.5); (ii) the still-open formal scope of the type system (§6.2); (iii) the absence of idle error from the `risk` metric, and a proposed extension (§7.2); (iv) the numeric limits of the independent verifier and the verification plan for hypothesis H2 (§7.4); (v) the fact that the `fabric` grammar cannot express the geometric constraints of neutral-atom arrays (§2.12); (vi) the current impossibility of calling a module with a result, such as `Teleport`, from another module (E1018, §8.2). The review also confirmed points already covered (comparison with OLSQ-DPQA and Enola in §2.12, SABRE, Qiskit and TKET baselines in H2, the definition of `risk` in §7.2), which do not change. Nothing in this revision is a new experimental result.

**Revision 6 record.** The same review identified the absence of calls to modules with a result or with generic parameters (E1018, recorded in revision 5) as the main modularity gap: the teleportation module of §8.2 could not be called from another module. Revision 6 closes it: the `let` production accepts a call (`let r = Teleport(q);`) and calls accept generic arguments (`Ghz<3>(q);`), with linear-ownership rules for the result (§8.2, §11). E1018 is narrowed to classical parameters without a source of values (§6.2). Programs valid under revision 5 keep their meaning. Revision 6 also corrects three sentences from earlier revisions that no longer matched the reference implementation (§5, §8.2, §11).

**Revision 7 record.** Two independent technical analyses of revision 6, received on December 10, 2026, also inspected the code of the reference implementation. We confirmed four defects there and fixed them, without changing the EBNF or the meaning of programs: (i) the independent verifier inherited the metrics `qubits`, `depth`, `risk` and `swaps` from the compiler and evaluated requirements on them; it now recomputes all of them from the physical plan and the fabric, compares them with the plan's claim, and treats `swaps` as unknown, since it cannot be attributed without the routing logic (§7.4); (ii) `risk` was summed only over the capabilities with a declared rate, so a plan could satisfy `require risk` without counting its noisiest gate; it is now unknown if the rate of any operation used is missing, as was already the case for `latency` (§7.2); (iii) elaboration, which unrolls loops and inlines calls, had no work limit; it now stops with E1020 (§6.2, §11); (iv) OpenQASM 3 export of the physical plan did not consult the verifier's verdict; it now refuses a refuted plan and records the verdict in the exported text (§7.4). The `qubits` metric receives a precise definition (§7.2), and equivalence is now described as a numerical check by branch enumeration, within declared resource limits and tolerance, rather than as exact equivalence (§7.4). Nothing in this revision is a new experimental result.

**Evidence conventions.** Published: result reported in a primary source. Proposed: design of this manuscript. Hypothesis: question whose answer depends on experimentation. Implemented (since revision 4; additions through revision 7): behavior of the reference implementation, covered by the automated tests of Appendix A.3 within the limits stated there; it is not a formal proof. Verified locally: the calculations of Appendix A and the syntactic analysis of Appendix C, within the stated limits. Appendix B collects the adopted terminology. The targeted review, up to December 9, 2026, uses articles, identified preprints and official documentation; some sources were accessed only through their abstracts. It is neither an exhaustive systematic review nor a reproduction of the physical experiments.

---

# Part I — Foundations and state of the art

## 1. An architecture, not just a circuit

The classical FPGA (*field-programmable gate array*) contains fixed resources whose function and connectivity can be configured. The quantum analogy is useful, but not literal. A classical look-up table (LUT) realizes a Boolean function; a quantum block performs a transformation on a joint state. A classical signal can feed multiple destinations (*fan-out*); an unknown quantum state cannot be arbitrarily cloned.

Q-Fabric is a **virtual** FPGA: a classical environment for designing and simulating quantum architectures. It does not create physical qubits, does not provide any inherent quantum advantage and does not remove the exponential complexity of general simulation.

| Entity | Meaning |
|---|---|
| Program qubit | Abstract reference to a quantum subsystem; not necessarily encoded. |
| Encoded logical qubit | Information protected by an error-correcting code. |
| Site | Physical or virtual resource where quantum information can reside. |
| QLB (*quantum logic block*) | Quantum logic block grouping processing resources; it does not necessarily hold an independent state. |
| Coupler | Resource that enables native interactions between sites. |
| Classical channel | Carries bits, measurements and control, with latency. |
| Quantum channel | Transfers quantum information or distributes entanglement according to a declared model. |
| Configuration | Topology, allocation and program metadata; it does not automatically contain the state of qubits still in use. |

A pure qubit is α|0⟩ + β|1⟩, with |α|²+|β|²=1. The pure state of an n-qubit system is represented by a vector in ℂ^(2^n); mixed states generally require a density matrix. For entangled states there is, in general, no independent vector per qubit. Q-Fabric must store the joint state in a mathematically adequate representation, not as a collection of isolated objects with two amplitudes each.

**Research question:** how can we offer a language that is easy to learn and able to deploy hybrid programs on heterogeneous, reconfigurable and connected architectures, without hiding relevant performance and physical limitations?

## 2. Intellectual genealogy: critical analysis of prior work

### 2.1 QFPGA — Chen et al. (2013) [R01]

**Problem:** combining capabilities of distinct quantum architectures in a programmable organization.  
**Logic:** the model combines quantum bus (*qubus*) resources and measurement-based computation; quantum logic blocks (QLB) and quantum routing channels (QRC) compose local and global operations.  
**Lesson:** the fabric is a design object independent of the circuit, and its interactions are not classical LUTs.  
**Limit:** the abstract presents the architecture and a performance analysis; it does not demonstrate a modern description flow based on verifiable synthesis contracts.  
**Decision:** represent blocks, channels and allowed transitions as explicit resources; do not transpose the semantics of classical fan-out.

### 2.2 QHDL — Netzer and Markidis (2023) [R02]

**Problem:** integrating quantum computing with digital hardware and data-stream processing (*streaming*).  
**Logic:** a structural organization similar to VHDL, with entities, ports and components. The compiler elaborates the structural description; QSIM takes part in co-simulation with GHDL. Synchronized interfaces link the classical simulation to the quantum one. The work demonstrates Bell. The initial implementation reports no gate-specific delays.  
**Lesson:** preserve hierarchy and separate classical and quantum interfaces.  
**Decision:** offer compact syntax for operations on linear values and derive intermediate connections automatically. Since QHDL already names an existing language, we provisionally adopt QF-HDL; this is not a fork, and grammar compatibility is not promised.  
**Earlier use of the name (revision 5).** The name predates Netzer and Markidis: Tezak et al. [R60] called QHDL (*quantum hardware description language*) a structural subset of VHDL for quantum photonic circuits, whose descriptions are turned into equations of motion of input-output components in the Gough–James (S, L, H) formalism. The domain is different (continuous-time optical networks, not programs over qubits), but the precedent supports the choice of a distinct name.

### 2.3 Integrated QHDL — Netzer, Hegde, Peng and Markidis (2026) [R03]

**Problem:** low-latency classical and quantum feedback.  
**Logic:** evolution of the language with a compiler, debugger and co-simulation; synchronous interfaces and classical modules at the register-transfer level (RTL). The reported cases include Bell, dynamic delay, the quantum Fourier transform (QFT) and teleportation.  
**Lesson:** hybrid integration, mid-circuit measurement and teleportation have direct precedents; they are not isolated innovations of ours.  
**Opportunity:** investigate a declarative deployment separated from the circuit, automatically exploring topologies, strategies and costs, with evidence of validity.  
**Review limitation:** abstract and metadata consulted; the full text of the 2026 article was not accessible in this search.

### 2.4 OpenQASM 3 — Cross et al. (2022) [R04]

**Problem:** describing circuits and experiments with real-time classical control, duration and calibration.  
**Logic:** an imperative language with classical/quantum types, control flow, measurements, gate modifiers, timing constraints and calibration. The official repository consulted identifies specification 3.1.  
**Lesson:** do not reinvent a portable circuit format.  
**Decision:** import/export documented subsets of OpenQASM; keep in QF-HDL the description of the fabric and its resources, as well as the synthesis contracts. An incompatible export must fail, never silently drop effects.

### 2.5 Quipper (2013), Q# and Silq (2020) [R05–R07]

Quipper separates circuit generation from execution. Q# provides operations and inversion and control modifiers when supported. Silq addresses the difficulty of removing quantum temporaries through safe *uncomputation* (reversal of auxiliary computations) and typing rules.

**Decision:** parameterizable modules, inversion of unitary operations, explicit life cycle of auxiliary qubits (*ancillas*). The first version provides explicit uncomputation or recognized transformations; it does not promise Silq's general inference. Releasing a qubit is not like freeing an ordinary variable: it may affect the joint state.

**Revision 5 — purity and separability.** Twist [R61] introduces a type system for purity — an expression's evaluation does not depend on measurement outcomes of qubits it does not own — and uses it to reason soundly about entanglement, combining static analysis with run-time verification. Qunity [R62] unifies classical and quantum constructs in one syntax whose denotational semantics guarantees quantum validity, and compiles to OpenQASM. Both address, at the type level, the question that state-aware analysis (§7.4) answers with conservative facts: whether an auxiliary qubit returned to |0⟩ with no residual entanglement. QF-HDL does not claim that result as its own; using them as a reference to formalize the Zero and independence facts is future work.

### 2.6 QWIRE, QSSA and VOQC/SQIR [R08–R10]

QWIRE offers a circuit core integrated into a classical host. QSSA exploits static single assignment (SSA) form to reason about uses of quantum resources and optimizations. VOQC proves circuit transformations in Coq over the SQIR intermediate representation (IR).

**Lesson:** a small, semantically defined core enables more robust testing and verification than a large DSL without a formal foundation.  
**Decision:** QF-IR will have linear SSA, effects and independent verification. Initially, local rules and exhaustive verification on small instances; integration with proof assistants is an extension. Neither SSA nor Rust, by themselves, demonstrate the correctness of a compiler.

### 2.7 QIR and Calyx [R11–R12]

QIR (*Quantum Intermediate Representation*), based on LLVM, integrates languages and targets. Calyx combines structural hardware description and control flow, useful for optimizing classical accelerators.

**Decision:** keep distinct IR layers and avoid depending on LLVM/MLIR in the first compiler. QIR will be later interoperability, by profile. Structure and control will be combined during planning, not conflated in user code.

### 2.8 Constrained compilation and SABRE [R13–R14]

The review by Chong, Franklin and Martonosi identifies the tension between hiding hardware details and exposing those that affect performance. Constraint-driven compilers already use constraint *solvers* to map, insert routing and schedule operations. SABRE uses a SWAP heuristic to reduce connectivity overhead.

**Decision:** automatic mapping by default, optional fixed placement, exact search on small instances and a scalable heuristic on larger ones. The contribution is not to invent constraint optimization, but to test whether combining simplicity, integration of alternatives and explanation improves the engineering workflow.

### 2.9 Reconfigurable atoms and Atomique [R15–R17]

Bluvstein et al. demonstrate processing in arrays of neutral atoms divided into zones. Atomique addresses mapping, movement and scheduling; MQT QMAP documents compilers that take zones and movement into account.

**Lesson:** dynamic topology is richer than a static graph. Moving an atom, enabling a coupler, applying SWAP or teleporting information are distinct actions.  
**Decision:** versioned topology, declared transitions, cost and constraints. Forbid connections not declared by the profile and cost-free movement, except in an explicitly defined ideal profile.

### 2.10 NetQASM, Qoala and distributed computing [R18–R21]

NetQASM defines a hybrid instruction set architecture (ISA) for quantum network nodes. Qoala addresses the execution and scheduling of applications; network proposals consider entangled pairs with limited lifetime. Main et al. demonstrated distributed computation over an optical link (Nature, 2025).

**Lesson:** pair generation, waiting, availability, loss and classical communication must take part in scheduling.  
**Decision:** model pairs as consumable resources and classical channels as dependencies. Teleportation syntax will be a protocol reduced to primitives, neither a transfer without preconditions nor a copy.

### 2.11 Page–Wootters and relational dynamics [R22–R23]

Page and Wootters investigate evolution relative to internal clocks. Höhn, Smith and Lock demonstrated the equivalence of three approaches to relational dynamics under appropriate assumptions.

**Decision:** a separate laboratory for conditional states and internal time references. The theory does not eliminate the clock of the physical computer running the simulator, nor does it prove that the whole Universe is timeless.

### 2.12 FPQA/DPQA, OLSQ and Enola [R48–R50]

Tan and Cong present OLSQ for layout synthesis with exact and approximate approaches. Tan, Bluvstein, Lukin and Cong formulate synthesis on *dynamically field-programmable qubit arrays* (DPQA) as a satisfiability modulo theories (SMT) problem. Discretization and physical constraints delimit the validity of the search. Enola decomposes compilation into scheduling, placement and routing; it uses edge coloring to bound the number of interaction stages under conditions defined by the authors.

**Lesson:** topology choice and scheduling must be evaluated together; efficient approximations and exact search play complementary roles. **Decision:** adopt exact search as an oracle on small instances, compare heuristics under identical budgets and record the difference in scope between the virtual model and neutral-atom architectures. FPQA/DPQA has explicit precedents in these works; we do not attribute the absolute origin of the term without specific historical research.

**Revision 5 — limit of expressiveness.** In neutral-atom arrays the dominant constraints are geometric and dynamic: rows and columns of acousto-optic deflectors (AOD) cannot cross, transport heats atoms and may lose them depending on distance and acceleration, and Rydberg interactions happen in zones, often globally. The v0.1 `fabric` grammar describes a graph of sites, switchable couplers, capabilities, durations and error rates; it has no positions, zones or movement transitions, and the engine does not synthesize movement (§7.4). A profile extension with positions, zones and permitted moves is proposed, not specified. Until then, comparisons with DPQA compilers (H2) are restricted to instances whose constraints the fabric can express, and that restriction must be reported.

### 2.13 IRs, languages and production compilers [R51–R55]

Guppy offers quantum programming with type checking and measurement-dependent control; HUGR represents operations in hierarchical graphs. Qiskit's Target object declares instructions, connectivity and properties such as duration and error. TKET provides an additional reference for compilation and mapping. Bloqade/Kirin and their atom-movement tools are another reference for architecture-dependent compilation.

**Lesson:** a qubit-safe language, a hierarchical IR, hardware profiles and movement-based compilation have independent precedents. **Decision:** claim no novelty for these pieces. The QF-HDL hypothesis is the verifiable integration of declarative contracts, multiple strategies, analysis of state properties and explanation. Experimental comparisons must pin versions and state the exportable subsets, without attributing untested capabilities to competitors.

**Limit:** targeted review of abstracts, metadata and official documentation; these compilers were not executed in this review.

## 3. Technological frontiers of qubits (2025–2026)

The number of qubits alone does not define maturity. Fidelity, duration, connectivity, coherence, loss, readout, error correction and stability must all be considered. Results from different modalities are not automatically comparable.

| Study | Selected scientific result | Requirement for the language |
|---|---|---|
| Willow [R24], Nature 2025 | Below-threshold surface-code memories, including a distance-5 memory with a real-time decoder and another of distance 7. | Syndrome cycles, decoder, topology and logical error. |
| Adaptive control [R25], Nature 2026 | Reinforcement learning (RL) used to control quantum error correction (QEC); improvement reported under induced drift. | Versioned, bounded and verifiable calibration policy. |
| Neutral atoms [R26], Nature 2026 | Up to 448 reconfigurable atoms implementing fundamental elements of a fault-tolerant architecture. | Zones, movement, loss and resource reservations. |
| Ions [R27], Nature 2026 | 98-physical-qubit processor based on QCCD (*quantum charge-coupled device*), with all-to-all connectivity. | Broad logical connectivity does not mean unrestricted parallelism. |
| Single ion [R28], Nature Physics 2026 | Error correction within a single ion in the protocol studied, reducing error and extending lifetime. | Codes not restricted to groups of binary qubits. |
| Spin in silicon [R29–R30], 2026 | Digital control and high single-qubit gate fidelities in small arrays; simultaneous control is a challenge. | Shared lines, *crosstalk*, scheduling constraints. |
| Photonics [R31–R32], Nature 2025 | Integration of components, fusion and links; certain fidelities are conditional on detection. | Probabilistic events, *heralding*, loss, and success probability distinct from fidelity. |
| Bosonic [R33], Nature Communications 2026 | Proposal of loss-semitransparent logical control; not equivalent to a demonstration of fault-tolerant universality. | Modes, truncation and biased noise; distinct backends. |
| Qudits [R34], Nature 2025 | Qudit error correction beyond *break-even* in the published experiment. | Future type of generic dimension. |
| qLDPC (*quantum low-density parity-check*) [R35], Nature Physics 2026 | Two low-overhead codes on a 32-qubit processor with non-local interactions. | Stabilizer graph, codes, schedule and connection cost. |
| Topological [R36], Nature 2025 | Interferometric parity measurement; does not by itself prove a protected universal topological qubit. | Research profile, without promising demonstrated topological protection. |
| Color code [R37], preprint October 2026 | Report of below-threshold suppression in color codes and Clifford operations. | Code comparison; preliminary evidence identified as such. |

The review of modalities published in July 2026 [R38] helps to place these families in context. Each article provides specific evidence; generic performance values are not attributed to an entire modality.

### 3.1 Four dimensions of evolution

- **Information:** qubit, future qudit of dimension d, bosonic mode.
- **Protection:** algorithm qubit versus encoded logical qubit.
- **Transport:** fixed site, mobile site, access to pairs, classical communication.
- **Control:** native gates, interference, measurements, *feedback* and calibration.

We propose the abstract qubit type as a linear capability, and profiles with distinct capabilities. Future types: `logical<Code>`, `qudit<D>`, `mode<Basis,Cutoff>`, `pair`, `syndrome` and `frame`. The initial implementation will be scoped to simulating ideal binary qubits; it will not simulate all these physical phenomena. Ideal or hypothetical virtual profiles will be labeled as such.

---

# Part II — Language design

## 4. The proposed contribution: verifiable intent-based programming

| Layer | Question | Example |
|---|---|---|
| Module | What to build? | Bell correlation. |
| Fabric | Where to execute? | Sites and interactions. |
| Deployment and Synthesis Contract | Which constraints and objectives to consider? | At most 3 sites; minimize two-qubit gates. |
| Plan | How to execute? | Allocation, SWAP, gates and scheduling. |
| Evidence | Why is the configuration valid? | Final permutation, checks, limits and estimates. |

**Central hypothesis:** composing linear types, synthesis contracts, mutable topology, strategy selection and verifiable explanation can offer greater simplicity and portability without hurting performance, compared with adequate *baselines*. The components have precedents. The priority is to measure the integration, not to claim to be first.

Principles: progressive syntax; respect for physical laws above convenience; linear types; explicit effects; compilation independent of AI; verification at every layer; portability through declared *capabilities*; traceability of costs and evidence; interoperability.

## 5. Learning QF-HDL

The following examples use the v0.1 syntax. **Revision 6:** assembled into one file, they pass the reference implementation's full check (`qf check`, with no errors or warnings, as `crates/qf-cli/tests/manuscript.rs` checks); Appendix C.1 tests only the parsing of each fragment.

### 5.1 First circuit

~~~qfhdl
qfhdl 0.1;
module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}
~~~

The `qubit` declaration allocates a qubit in state |0⟩. The Hadamard gate (H) prepares a superposition; the controlled-NOT gate (CX or CNOT) produces, in this circuit, the Bell state (|00⟩+|11⟩)/√2. Measurement returns 00 or 11 with p=0.5 in ideal execution. Measurement always preserves the quantum capability, now conditioned on the outcome; explicit discard ends it. The order of the outputs is [a,b]. The public labels ctrl and target are optional and independent of the local names.

### 5.2 The fabric and the deployment

~~~qfhdl
fabric TinyLine {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, measure, reset };
}
deploy Bell on TinyLine {
    require qubits <= 3;
    prefer minimize two_qubit_gates;
}
~~~

The compiler may allocate a and b on adjacent sites; it must not insert an unnecessary SWAP. To investigate routing, fix the initial positions:

~~~qfhdl
deploy Bell on TinyLine {
    place ctrl at 0;
    place target at 2;
    require qubits <= 3;
    prefer minimize two_qubit_gates;
}
~~~

One strategy is to apply SWAP(0,1), CX(1,2) and adjust the correspondence between physical/virtual sites and logical outputs. The intermediate site must be available, or its state must be accounted for in the mapping. If the final layout must be restored, another SWAP may be added. Each SWAP decomposes into three CX gates with alternating directions when both directions are supported. This is a strategy, not a lower bound; section 7.1 presents alternatives. The language does not require the user to write these gates once intent and target have been expressed.

### 5.3 Dynamic control

~~~qfhdl
module ResetByFeedback() -> bit {
    qubit q;
    h q;
    let m = measure q;
    if m == 1 { x q; }
    let result = measure q;
    discard q;
    return result;
}
~~~

The mid-circuit measurement produces a classical bit and keeps the reference to q, now in a state conditioned on the outcome. The plan waits for this outcome before the conditional gate. Ideally, the final result is zero. On a realistic target, latency and noise must be taken into account.

### 5.4 Hierarchy and reversibility

~~~qfhdl
unitary Prepare(inout qubit q) {
    h q;
    rz(pi/4) q;
}
module Echo() -> bit {
    qubit q;
    Prepare(q);
    adjoint Prepare(q);
    let result = measure q;
    discard q;
    return result;
}
~~~

The compiler derives the inverse of a unitary operation by reversing the order and applying the adjoint (conjugate transpose) of each gate. Measurement, loss and reset are not invertible in general. The ideal result of Echo is zero.

### 5.5 Parameterization

~~~qfhdl
module GHZ<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}
~~~

A generic deployment can pin one element of a published resource without exposing the local names:

~~~qfhdl
deploy GHZ<3> on TinyLine {
    place data[2] at 2;
    require qubits <= 3;
}
~~~

N ≥ 1; half-open range, statically elaborated. All the CX gates in the loop share q[0], so they are not automatically simultaneous. Future tree-shaped syntheses may reduce depth on a favorable topology. The `parallel { h a; h b; }` block requires distinct resources — overlap is error E1006 (revision 4) — and support for simultaneity in the profile.

## 6. Semantics and type system

### 6.1 State

Σ = (ρ, Γq, Γc, M, G, R, τ, E).

ρ: joint density matrix or an equivalent representation; Γq: quantum capabilities; Γc: classical values; M: mapping; G: active topology; R: reservations; τ: modeled time; E: events. The *statevector* is an efficient representation when the state is pure; for measurements, reset and noise, the backend must represent the non-unitary dynamics correctly, for example through trajectories or a density matrix.

- Unitary: ρ' = UρU†, U†U=I.
- Measurement: p_b = Tr(P_bρ); when p_b > 0, ρ_b=P_bρP_b/p_b.
- Local reset: ρ' = |0⟩⟨0| ⊗ Tr_q(ρ), reordering the factors. An individual vector that is part of an entangled state is not arbitrarily reset.
- Completely positive, trace-preserving (CPTP) channel: ρ' = Σ_k K_kρK_k†, Σ_k K_k†K_k=I.
- Discard: partial trace or explicitly represented destruction.
- Reallocation: update of M by an allowed operation. Renaming identifiers does not transfer physical state.

### 6.2 Linear ownership

Typing judgment: Γc; Δ ⊢ stmt ⇒ Δ' ! ε. The classical part admits copies; Δ accounts for quantum capabilities. Each operation transforms the linear set; mutually exclusive execution branches must return compatible resources.

**Revision 5 — formal scope.** This section fixes the judgment, the effects and the diagnostic catalog, but it does not give the inference rule of each statement or a small-step operational semantics of QF-IR; therefore no soundness theorem (progress and preservation) is stated. The reference implementation applies the rules described in prose and its tests cover the cases in Appendix A.3, which does not replace the formalization, a prerequisite for submission to a programming-languages venue.

| Effect | Meaning |
|---|---|
| U | Unitary evolution |
| A | Allocation/preparation |
| M | Measurement |
| D | Discard/reset |
| C | Classical control and communication/wait |
| Q | Pair distribution or quantum transfer |
| R | Reconfiguration |
| O | Simulator-only observation |

The long identifiers used in the API are U=unitary, A=allocate, M=measure, D=discard_or_reset, C=classical_control_or_wait, Q=quantum_communication, R=reconfigure, O=simulator_observe.

A `unitary` block does not admit effects M, D, C, Q, R or O. In the initial core it does not admit internal allocation (A) either; in a future extension, an ancilla allocation/release pair may be allowed if verification shows that the ancilla returns to its initial state, uncorrelated with the other qubits. Proposed SSA:

~~~text
%q0, %q1 = q.alloc 2
%q2 = q.h %q0
%q3, %q4 = q.cx %q2, %q1
%b0, %q5 = q.measure_z %q3
%b1, %q6 = q.measure_z %q4
q.discard %q5
q.discard %q6
return %b0, %b1
~~~

The verifier must prevent duplicating owning references (*handles*), use after ownership transfer, improper *aliasing* of operands (for example, a CX with the same qubit as control and target), unaccounted loss of ancillas and direct reading of amplitudes on physical hardware.

| Diagnostic | Cause |
|---|---|
| E1001 | Two incompatible uses of the same linear reference to a qubit. |
| E1002 | CX with identical control and target. |
| E1003 | Adjoint of a non-unitary operation. |
| E1004 | Different resources in the branches without a valid closing. |
| E2001 | Interaction without a viable realization in the profile. |
| E2002 | Enabling a coupler that does not exist. |
| E3001 | Amplitude inspection requested on a physical device. |
| E3002 | Type not supported by the backend. |
| E4001 | Hard constraint provably violated by the candidate. |
| W4002 | Hard constraint not verifiable (missing data or pending proof); inconclusive status, does not authorize verified execution. |
| E4003 | Nonexistent placement label, invalid index or incompatible reservation. |

**Revision 4 — added codes.** The table above keeps the original numbering. The reference implementation also uses the codes below; the full catalog, with explanations, is data rather than free text (`qf explain <code>`, MCP tool `qfhdl_explain`). Errors (E) prevent synthesis and simulation; warnings (W) do not, but are recorded in the evidence.

| Diagnostic | Cause (revision 4) |
|---|---|
| E0001 | Syntax error; the message names the expected symbol. |
| E0002 | Unterminated `/*` comment. |
| E0003 | Invalid numeric literal: suffix other than `ns`, `us`, `ms`, `s`, or value out of range. |
| E0004 | Character outside the lexical grammar (identifiers are ASCII; other text only in comments). |
| E0005 | Version declaration missing, repeated or not at the start. |
| E1005 | A qubit reaches the end of its scope alive, without `discard` or `return` (ancilla leak). |
| E1006 | Statements of `parallel` act on qubits that are not disjoint. |
| E1007 | Recursive call (elaboration expands calls; recursion does not terminate). |
| E1008 | Elaborated index outside the declared size. |
| E1009 | Name not declared in scope. |
| E1010 | Expression that should be an elaboration-time constant (size, index, loop bound, gate parameter). |
| E1011 | `return` not in the last position or incompatible with the declared type. |
| E1012 | Module with a result type but no `return`. |
| E1013 | Name declared twice in the same scope. |
| E1014 | Incompatible types in an expression or operand. |
| E1015 | Wrong number of operands or parameters for the gate or call. |
| E1016 | Language version other than 0.1. |
| E1017 | `@port` label repeated within the same module. |
| E1018 | Classical parameter without a source of values: in a top-level module (use a generic `const` parameter instead) or in a `unitary` block. Since revision 6, calls to generic modules and to modules with a result are part of the core. |
| E1019 | Effect not allowed in `unitary` (the rule above, now with its own code). |
| E1020 | Elaboration limit exceeded: unrolling loops and inlining calls takes more than 1,048,576 steps (statements, iterations and emitted operations). |
| E2003 | Invalid fabric: site out of range, self-loop, duplicate edge, non-positive number of sites, invalid duration or error probability. |
| W2004 | Repeated native capability. |
| W2005 | `duration` or `error` assigned to a non-native capability. |
| W2006 | Fabric with switchable couplers and durations but no `duration configure`: plans that reconfigure cannot be timed. |
| E4004 | Unknown metric in `require` or `prefer`. |
| E4005 | `deploy` target (module or fabric) does not exist. |
| E4006 | No candidate in the explored space satisfies the hard constraints; the message states the explored space and does not claim infeasibility when the search was not exhaustive. |

A leak (E1005) is an error, not an implicit discard, because abandoning an entangled qubit changes the joint state of the others; the suggested fix (an explicit `discard`) is marked as verified.

Errors carry position, excerpt, rule and suggestions. Suggestions must state whether they were verified.

### 6.3 Equivalence

For unitary transformations, U_out ≈ exp(iφ) U_in after accounting for the relevant input and output permutations; do not ignore phases that become relative in a controlled context. With measurements, compare the quantum instrument (transformations conditioned on the classical outcomes) and its joint distributions, not just one output for one input. With noise, separate equivalence of the ideal program from physical equivalence of channels: two equal ideal realizations may produce very different errors.

## 7. Synthesis and reconfigurable topology

### 7.1 Dynamic fabric

~~~qfhdl
fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    // illustrative values; not measured calibration
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration configure = 300ns;
}
~~~

G=(V,E) with resources, capabilities, active state and allowed transitions. An edge does not imply entanglement. Configuration does not create a nonexistent resource and must incorporate duration, exclusivity and error channels when the profile provides them.

The compiler may choose a direct gate, SWAP, *bridge gate* [R56], switchable coupler, allowed movement or a communication protocol. The specific strategy of the previous revision — forward SWAP + CX + return SWAP — is valid but not optimal. Appendix A.2 contains the exhaustive verification of the CX minimum in the restricted model: sites on a line, CX in both directions between neighbors, no other gates or resources, unitary equivalence for any state of the sites and, when allowed, a recorded output permutation.

| Scenario | SWAP without restoring / restored | Minimum CX without restoring / restored |
|---|---|---|
| TinyLine (0,2) | 4 / 7 | 4 / 4 |
| AdaptiveLine (0,3), coupler off | 7 / 13 | 7 / 8 |

A four-CX bridge realizes CX(0,2) while preserving the intermediate site for any state: CX(0,1), CX(1,2), CX(0,1), CX(1,2). For four sites, the search over GL(4,2) (20,160 invertible linear maps) returns an eight-CX solution with the layout restored. This is not a proof of optimality over other gate sets, measurements or resources.

**Preparing known states is not generic unitary synthesis.** When auxiliary resources provably initialized to zero and free of correlation are available, preparing Bell on 0 and 2 requires a three-CX construction, and preparing Bell on 0 and 3 can use five CX gates in three layers (H on site 1; CX(1,2); CX(1,0) and CX(2,3); CX(0,1) and CX(3,2)). The auxiliaries return to zero. The construction is valid under the joint-state preparation contract and the availability of these resources, without intermediate observations. It does not replace an arbitrary remote CX, nor does it claim general optimality for this preparation.

| AdaptiveLine: strategy | CX | Illustrative partial cost |
|---|---:|---|
| SWAP, free final map | 7 | 700 ns sequential |
| SWAP, restored map | 13 | 1,300 ns sequential |
| Generic bridge, restored map | 8 | 800 ns sequential |
| Bell with clean auxiliaries | 5 | 500 ns sequential or 300 ns in three layers |
| Direct coupler | 1 | 300 ns of configuration + 100 ns CX |

The times in the table cover only CX and configuration; they are neither total latency nor measurements, and parallelization requires support from the profile and absence of conflicts. H, allocation, measurement, discard and other costs must be accounted for in the plan. The last case may or may not win depending on the objective, available information, physical conditions and parallelism. Benchmarks compare procedures with the same equivalence and the same initial/final conditions. If the contract requires a restored map, an execution with a free map is not compared as equivalent without proving the correspondence of outputs and events.

### 7.2 Synthesis Contract

In QF-HDL, a **Synthesis Contract** is the declarative specification that establishes the hard constraints and optimization objectives the compiler must consider when implementing a module on a target architecture. It is a concept defined in this proposal, inspired by the specification of guarantees and by constraint-driven compilation, and not a universally standardized term in quantum computing. It differs from conventional *Design by Contract*, which centers on preconditions, postconditions and invariants of software components. The `deploy` block associates the module with the fabric and expresses its Synthesis Contract, including, when needed, placement directives (`place`). A label declared with `@port(name)` exports a stable identity of the allocation for deployment; it neither clones the qubit nor makes it public during execution. `place` fixes the initial site at the moment of allocation and only accepts exported labels, with a constant index for arrays. Local names may change without breaking the deployment. Labels must be unique per module; indices, sites and overlapping reservations are checked after elaboration. It does not implicitly fix the final site; when required, the contract must declare `require preserve_layout;` (a Boolean metric that compares the initial and final maps of the relevant identities before discard). The contract delimits the space of admissible solutions and guides the choice among them, without prescribing every routing operation.

~~~qfhdl
deploy Bell on AdaptiveLine {
    place ctrl at 0;
    place target at 3;
    require qubits <= 4;
    require latency <= 2us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}
~~~

The requirements expressed by `require` establish *hard constraints* that every accepted plan must satisfy. The preferences expressed by `prefer minimize` define optimization objectives, evaluated in lexicographic order: the first objective prevails; the following ones break ties. If information is missing to check a hard constraint, the compiler must emit a diagnostic and mark the result as inconclusive, without presuming compliance or authorizing it as a verified plan for that synthesis contract. In the example, meeting the 2 µs limit also depends on preparation and closing costs and on whether the measurements can be performed in parallel; the compiler cannot presume these data. The `qubits` metric is the peak number of occupied sites, auxiliary resources included; `latency` is the total predicted duration of the critical path, including preparation, operations, communication and measurement when applicable. `two_qubit_gates` counts native two-qubit gates after decomposition. A feasible heuristic solution does not prove global optimality, and the absence of a heuristic solution does not prove infeasibility. For small cases, exact search will be used as a reference; later, the Pareto front may be explored. Exact lexicographic ordering remains in the core. As an experimental extension, an explicit tolerance may admit candidates up to ε above the proven optimum of the primary metric before minimizing the next one. For latency, with optimum L* and percentage ε, the band would be L ≤ (1+ε)L*. Without a proof of optimality, the reference must be identified as the best value found, and no band relative to the global optimum is promised; do not use non-transitive pairwise comparison. No tolerance relaxes `require`. The tolerance syntax stays outside the core until validated.

The cost function may include number of gates, depth, peak resources, latency and risk. Under the assumption of independent failures, Σ_i -log(1-e_i) is an indirect (*proxy*) risk metric, equal to the negative logarithm of the probability of no failure under that model; it does not automatically correspond to the observed fidelity and does not, by itself, account for correlations between errors.

**Revision 4 — normative metrics.** The contract metrics are `qubits`, `latency`, `two_qubit_gates`, `depth` (layers of quantum operations with unit durations), `risk`, `preserve_layout`, `gates` (all native gates) and `swaps` (SWAPs inserted by routing); any other metric in `require` or `prefer` is error E4004. `risk` is Σ −ln(1 − eᵢ) over every operation of the plan, where eᵢ is the error probability declared with `error` in the fabric for the operation's capability; operations in both branches of an `if` are counted, conservatively; if any capability used has no declared rate, `risk` is unknown (revision 7) and `require risk …` yields W4002, as for `latency`. If any `duration` is missing, scheduling uses unit steps and `latency` is unknown: `require latency …` yields W4002 (inconclusive) and `prefer minimize latency` orders unknown values last. After the contract's own objectives, ties are broken by `two_qubit_gates`, `latency`, `depth`, `qubits` and `risk`, in this order; if a tie remains, the lowest candidate identifier wins, so the result is deterministic and reproducible. Candidates identical in every objective are reported as equivalent.

**Revision 7 — verifiable metrics.** (a) `qubits` is the largest number of sites holding state at the same time, auxiliaries included. A site holds state from its first use (or from the start, if the initial map places a qubit on it) to its last use (or to the end, if it ends holding a qubit and that use is not a `discard`); switching a coupler is not a use, and sites touched inside an `if` are used at the position of the `if`. The measure is conservative: a site counts between two uses even if it holds |0⟩ in that interval, like the intermediate sites of a SWAP with map restoration. (b) Up to revision 6, `risk` summed only the operations with a declared rate and listed the others in the assumptions; a plan could satisfy `require risk` without counting its noisiest gate. The rule above replaces that one. (c) `swaps` counts the SWAPs inserted by routing, before native decomposition and local simplification; the compiler knows it, but it cannot be recounted from the physical plan (§7.4).

**Revision 5 — idling (proposed).** `risk` sums only operations with a declared `error`: a qubit waiting idle adds no risk, however long the wait. A plan with fewer gates and longer waits can therefore look less risky than it is; `risk` and `latency` must be read together, and neither is a fidelity estimate. For a future revision we propose declaring a per-site decoherence model in the fabric (for example T₁ and T₂, or a rate per unit of time) and adding, for each idle interval τ of the schedule, the term −ln(1 − p(τ)), with p(τ) given by the declared model (for example p(τ) = 1 − e^(−τ/T) in a simple exponential model). No syntax has been adopted and the implementation does not compute this term.

### 7.3 Transactional reconfiguration and bitstream

Prepare, check reservations, commit at the allowed point, record the event and update the topology version. In case of physical failure, the ability to restore the quantum state (*rollback*) must not be presumed; *checkpoints* are internal resources of the simulator. The QFC configuration file includes hashes of the source code, the IR and the profile, version, plans and schedules, initial/final maps, capabilities, estimates, verification level, pseudo-random *seed* and resource limits. Use readable JSON for presentation and JCS (RFC 8785 [R57]) for canonical UTF-8 bytes before SHA-256; define schema version, hash domain, unit normalization, semantic order of arrays and a hash field excluded from its own computation. Reject duplicate keys, NaN, infinity and values outside the interoperable numeric domain; use decimal strings with a schema for high-precision integers. The source hash covers the exact UTF-8 bytes. Binary format optional. It is not a bitstream that turns a classical FPGA into a quantum computer.

**Revision 4 — normative QFC format (`qf.qfc.v1`).** The document is a JSON object with the sections `tool`, `source` (name, SHA-256 of the exact UTF-8 bytes and size), `deploy`, `fabric` (definition and hash), `ir`, `options`, `units`, `plan`, `quality`, `lower_bounds`, `exploration`, `objectives`, `verification`, `schema` and `hash`. Times are integers in picoseconds. The `hash` member records the algorithm (`sha-256`), canonicalization (`rfc8785`), domain, excluded members and value; the value is the SHA-256 of the ASCII bytes `qf.qfc.v1`, followed by a 0x00 byte and the JCS bytes of the document without the `hash` member. Domain separation prevents the same hash from validating another kind of document. Reading rejects duplicate keys and unknown schemas before any comparison. **Reproduction:** given the QFC and the source, rebuild the plan and compare the sections in canonical form (not as text), reporting each differing section; a QFC is only emitted when the verifier's verdict is not a refutation. The QFC records the evidence of a compilation; it does not replace hardware calibration or characterization.

### 7.4 Adaptive Synthesis Engine and state-aware analysis

**Proposal.** The Adaptive Synthesis Engine (ASE) integrates strategy selection, planning and verification, without depending on an LLM. Its *State-Aware Quantum Synthesis* component analyzes conservative properties: Zero (pure state |0⟩ and therefore separated from the rest), One, known basis values, Unknown and proven independence facts. Lack of proof means Unknown. Entangled states cannot be copied or replaced by local values. Facts can be inferred from allocation, ideal reset, gates with verified rules and outcome-conditioned measurement; control-flow joins retain only facts common to all feasible paths. Noise, opaque operations and unknown effects invalidate facts when necessary; on real hardware, operational reset does not guarantee perfect purity.

To move an arbitrary identity to a provably clean auxiliary site, CX(src,dst) followed by CX(dst,src) performs the transfer and returns src to zero, even if src is entangled with an external reference. This is not equivalent to SWAP on arbitrary inputs of the destination. Verification must carry the precondition and preserve correlations; if the destination is Unknown, discard the alternative or require additional proof.

Pipeline: (1) elaborate module and contract; (2) obtain certified facts and resources; (3) enumerate legal alternatives (direct, SWAP, bridge, movement, reconfiguration, teleportation); (4) schedule and evaluate costs with an identified model; (5) filter hard constraints; (6) rank valid solutions; (7) verify equivalence, maps, availability and precondition witnesses; (8) emit evidence and diagnostics. Heuristics cannot promote unverified candidates to VerifiedPlan.

The initial core is limited to simple proofs about the zero state and ideal circuits. Richer analysis, networking and noise-dependent optimizations are later research. The name ASE designates the proposed architecture, not a claim of being first. **Status in revision 4:** the reference implementation realizes a subset — direct, SWAP, SWAP with map restoration, bridge, clean transfer through sites provably at zero, and coupler reconfiguration strategies; physical movement and teleportation are not synthesized yet. Initial placements are enumerated exhaustively up to 5,040 per policy (beyond that, exploration is declared non-exhaustive), and each candidate is scheduled and evaluated; the chosen plan is re-checked by an independent verifier (maps, nativity, connectivity, placement, counts, timing, scheduling, requirements evaluated on recomputed metrics, and a numerical equivalence check by enumeration of every branch over the Choi state, within the declared resource limits and tolerance). Only the chosen plan is verified; the other candidates are evaluated, not verified.

**Revision 5 — verifier limits.** The numerical equivalence check simulates a register holding every site of the plan (or every logical qubit, whichever is larger) plus one reference per input qubit. The default limits are 20 qubits in that register and 4,096 measurement branches; beyond them the equivalence verdict is `inconclusive`, never `verified`. In practice a 10-site fabric with 10 input qubits already reaches the limit, so medium MQT Bench [R41] instances fall outside verification by enumeration, and the memory cost grows exponentially with the register. For H2 we propose: (i) verifying small instances by enumeration, as today; (ii) using MQT QCEC [R42] as an external checker on larger ones, with a label of its own that names the method; (iii) studying compositional verification over routed segments. Results beyond the limit are reported as unverified, without dropping them from the evaluation set.

**Revision 7 — verifier independence and export.** (a) From the physical plan and the fabric, and without reusing the compiler's routing, scheduling or metric code, the verifier recomputes every metric a contract can name except `swaps` — `qubits`, `latency`, `two_qubit_gates`, `depth`, `risk`, `preserve_layout` and `gates` —, compares each one with the plan's claim (a mismatch is `failed`) and evaluates requirements only on the recomputed values. `swaps` is unknown to the verifier, because routing SWAPs cannot be told apart from program SWAPs and do not always survive native decomposition and simplification; `require swaps …` therefore results in `inconclusive`. (b) Equivalence is a numerical check in double-precision floating point (FP64): for each branch, probabilities and conditional Choi states must agree within an absolute tolerance of 10⁻⁹. It is not a symbolic proof; beyond the resource limits, the result is `inconclusive`. (c) OpenQASM 3 export of a physical plan depends on the verifier's verdict: a `failed` plan is not exported; an `inconclusive` plan is exported marked as unverified, in the text and in the translation report; a `verified` plan carries the verdict in a comment. Exporting the logical circuit involves neither a plan nor the verifier.

## 8. Entanglement, teleportation and networks

### 8.1 Entanglement as a resource

An entangled state cannot be written as a convex combination of product states with respect to the partition considered. CX does not always entangle, and a topology edge is not a quantum correlation. Measuring the Bell state only in the Z basis does not prove entanglement: an equiprobable classical mixture of |00⟩ and |11⟩ has the same distribution. Measurements in the X and Y bases and entanglement witnesses can distinguish these cases, under explicit assumptions and with adequate treatment of statistical uncertainty. The CHSH (Clauser–Horne–Shimony–Holt) inequality is a possible experimental extension.

The language provides ways to create entangling circuits, reserve pairs produced by protocols and analyze states. It does not promise to decide general entanglement through syntactic analysis.

### 8.2 Teleportation step by step

The proposal by Bennett et al. [R39] transfers a state using a shared pair and two classical bits. Below is the intra-module realization of the protocol in the v0.1 syntax, accepted by the reference implementation (revision 6), with a locally prepared pair; it does not demonstrate remote distribution of entanglement:

~~~qfhdl
module Teleport(in qubit src) -> qubit {
    qubit a, b;
    h a; cx a, b;
    cx src, a; h src;
    let mz = measure src;
    let mx = measure a;
    if mx == 1 { x b; }
    if mz == 1 { z b; }
    discard src;
    discard a;
    return b;
}
~~~

Since revision 6, a module with a result is called like any other module, and `let` binds its result. Each call consumes its `in` argument and hands the caller a qubit it now owns:

~~~qfhdl
// Two hops: each call consumes its argument and returns a fresh qubit.
module Relay(in qubit msg) -> qubit {
    let hop = Teleport(msg);
    let far = Teleport(hop);
    return far;
}
~~~

Using `msg` or `hop` after the call is E1001, and leaving `far` unreleased would be E1005. Calls are expanded during elaboration, so `Relay` compiles to two copies of the protocol. In `Teleport`, the return transfers the only output capability; the input reference and the local end of the entangled pair are consumed. The strong test requires preserving the entanglement of src with an external system, not just transporting |0⟩ or |1⟩.

**Revision 5 — composition.** In the reference implementation, `Teleport` is verified as a top-level module but cannot be called from another module: the core has no syntax to bind the result of a call or to instantiate generics, and the call is rejected with E1018 (§6.2). Closing this gap, with linear binding of the result and consumption of the `in` argument, was the priority of the next language revision; revision 6 closes it (§11).

### 8.3 Future declarative protocol

~~~qfhdl
// experimental: research syntax, not core 0.1
module RemoteTransfer(in qubit src) -> TransferResult {
    let pair = reserve bell_pair(from: Alice, to: Bob);
    return teleport(move src, using: move pair);
}
deploy RemoteTransfer on DistributedFabric {
    require classical_channel;
    require entanglement_service;
    prefer minimize expected_latency;
}
~~~

The `pair` type represents a linear reference to the two *endpoints* characterized by the creation service, with validity and quality. The reservation may fail or expire. The proposed `TransferResult` type represents success or failure and the resources still available. The reservation must be confirmed before consuming the input state; *timeout* expiration will be handled explicitly. In case of failure after measuring the input, the original state cannot simply be returned. The correction depends on sending two classical bits. Before that, the receiver does not deterministically recover the message; there is no instantaneous communication or cloning.

In the simplified model of independent and identically distributed (i.i.d.) attempts with probability p per attempt, the mean number of attempts is 1/p. The realistic profile considers queues, reservations, loss, coherence, multiplexing and timeout. Costs must separate success rate, conditional fidelity and duration.

**Hypothesis:** planning pairs, classical channels, local gates and topology in the same deployment may reduce waiting in some families. NetQASM and Qoala offer precedents; compare limitations and performance, do not claim isolated originality.

**Test:** six states ±X/±Y/±Z; four measurement branches; entangled reference; classical interruption; loss and fidelity; use after consumption must fail.

## 9. Error correction and physical profiles

A logical qubit spreads information over a protected subspace without cloning an arbitrary state. Syndrome measurements and corrections are part of the plan.

~~~qfhdl
// experimental: future extension
protected module Memory<const D: uint>() {
    logical<Surface<D>> q;
    protect q for 100 cycles;
    let s = syndrome q;
    decode s using mwpm;
    return logical_measure q;
}
~~~

The implementation must declare the code, the distance when defined, stabilizers, ancillas, physical operations, scheduling and decoder. Do not model QEC as an arbitrary reduction of the error rate. A bosonic profile requires a simulation dimension or an explicit truncation criterion, and a photonic profile requires loss events. Unsupported backends reject types instead of silently converting them.

## 10. Relational time: an independent experimental laboratory

This line of work remains separate from the core, with no dependency for milestones S0–S8; it is not the main synthesis hypothesis.

History state |Ψ⟩ = (1/√T) Σ_t |t⟩_C ⊗ U^t|ψ0⟩_S. Conditioning on clock state t recovers U^t|ψ0⟩ if the probability is non-zero. For a finite cycle with U^T|ψ0⟩=|ψ0⟩, the joint action of shifting the clock and applying U can leave the state invariant. This does not demonstrate a solution for any global Hamiltonian.

~~~qfhdl
// experimental: simulator-only extension
experiment InternalClock {
    clock c: qubit;
    system s: qubit;
    history Bell on [c, s];
    inspect conditional(s | c == 0);
    inspect conditional(s | c == 1);
}
~~~

The `inspect` statement is a mathematical analysis, not a measurement instantly available on hardware. Experiments must distinguish ideal, finite and noisy clocks, conditional fidelity and constraint residue. The simulator's classical clock still exists.

---

# Part III — Compiler engineering and AI integration

## 11. Preliminary grammar

The EBNF (*Extended Backus–Naur Form*) describes the proposed core, without protocol, QEC and clock extensions. In this revision a Python syntax recognizer reads the grammar directly and validates the core examples (Appendix C). It is not the Rust compiler and does not validate symbols, types, arity, linearity, units or feasibility. Complete files require a single version declaration at the start; teaching fragments may be combined when their declarations and dependencies are compatible. Each alternative deployment must be treated as an independent case.

~~~ebnf
file        = version , { decl } ;
version     = "qfhdl" , decimal , ";" ;
decl        = module | unitary | fabric | deploy ;
module      = "module" , id , [ generic ] , "(" , [ params ] , ")" ,
              [ "->" , type ] , block ;
unitary     = "unitary" , id , "(" , [ params ] , ")" , block ;
generic     = "<" , const_param , { "," , const_param } , ">" ;
const_param = "const" , id , ":" , "uint" ;
generic_arg = integer | id ;
generic_args = "<" , generic_arg , { "," , generic_arg } , ">" ;
params      = param , { "," , param } ;
param       = [ "in" | "inout" ] , type , id ;
type        = ("qubit" | "bit" | "uint" | "bool") ,
              [ "[" , expr , "]" ] ;
block       = "{" , { stmt } , "}" ;
stmt        = qdecl | let | gate | call | cond | loop | par | ret | discard ;
qdecl       = "qubit" , var , { "," , var } , ";" ;
var         = id , [ "[" , expr , "]" ] , [ "@" , "port" , "(" , id , ")" ] ;
let         = "let" , id , "=" , ("measure" , operand | call_expr | expr) , ";" ;
gate        = gate_name , [ "(" , expr , { "," , expr } , ")" ] ,
              operand , { "," , operand } , ";" ;
call        = [ "adjoint" ] , call_expr , ";" ;
call_expr   = id , [ generic_args ] , "(" , [ operands ] , ")" ;
cond        = "if" , expr , block , [ "else" , block ] ;
loop        = "for" , id , "in" , expr , ".." , expr , block ;
par         = "parallel" , block ;
ret         = "return" , operand , ";" ;
discard     = "discard" , operand , ";" ;
operands    = operand , { "," , operand } ;
operand     = indexed_id | "[" , operands , "]" ;
indexed_id  = id , [ "[" , expr , "]" ] ;
gate_name   = "h" | "x" | "y" | "z" | "s" | "t" | "rx" | "ry" |
              "rz" | "cx" | "cz" | "swap" | "reset" ;
fabric      = "fabric" , id , "{" , { fabric_item } , "}" ;
fabric_item = "sites" , integer , ";"
            | "connect" , integer , "<->" , integer , ";"
            | "native" , "{" , names , "}" , ";"
            | "switchable" , integer , "<->" , integer ,
              "initially" , ("on" | "off") , ";"
            | "duration" , name , "=" , time_lit , ";"
            | "error" , name , "=" , number , ";" ;
names       = name , { "," , name } ;
deploy      = "deploy" , id , [ generic_args ] , "on" , id , "{" , { rule } , "}" ;
rule        = "place" , indexed_id , "at" , integer , ";"
            | "require" , expr , ";"
            | "prefer" , "minimize" , id , ";" ;
expr        = disjunction ;
disjunction = conjunction , { "||" , conjunction } ;
conjunction = comparison , { "&&" , comparison } ;
comparison  = additive , [ ("==" | "!=" | "<=" | ">=" | "<" | ">") , additive ] ;
additive    = product , { ("+" | "-") , product } ;
product     = unary , { ("*" | "/") , unary } ;
unary       = ("-" | "!") , unary | primary ;
primary     = time_lit | number | "pi" | "true" | "false" |
              indexed_id | "(" , expr , ")" ;
time_lit    = number , time_unit ;
id          = /[A-Za-z_][A-Za-z0-9_]*/ ;
name        = /[A-Za-z_][A-Za-z0-9_]*/ ;
integer     = /[0-9]+/ ;
decimal     = /[0-9]+\.[0-9]+/ ;
number      = /[0-9]+(?:\.[0-9]+)?/ ;
time_unit   = /(?:ns|us|ms|s)(?![A-Za-z0-9_])/ ;
~~~

Lexemes between slashes are regular expressions; ASCII identifiers are case-sensitive and exclude the grammar's reserved words. `name` also allows reserved capability names; whitespace, line breaks and C/C++ comments (// or /* */) are ignored. `1..N` is a range, not a decimal. Comparison operators do not chain; precedence, from highest to lowest: parentheses/primaries, unary, multiplication/division, addition/subtraction, comparison, &&, ||; the logical operators short-circuit. Semantic analysis defines types and dimensions, time units and gate arity (the syntactic list does not authorize gates absent from the known set). The textual version must be 0.1 in the core; this is a semantic check. Generic parameters are uint constants; deployment arguments must resolve to non-negative integer constants within bounds, and array indices must be statically elaborable. The profile defines the available capabilities.

`let` creates an immutable binding; mutable classical assignment and user-defined parameterized gates are outside the initial core. A return admits an identifier or an ordered list of operands; the result type must be compatible. Measurement produces a classical result without consuming the qubit reference, including when used with arrays. Discard is explicit; there is no `return measure` in the core (revisions 3 and 4). Returning a qubit transfers ownership; remaining ancillas must be closed explicitly. `in` transfers ownership to the called module and `inout` provides exclusive access with return. `for` requires bounds resolved during elaboration. `place` uses exported labels, never private local names. The grammar and the recognizer started as reference prototypes for S0. **Revision 6:** precedence, diagnostics and semantic rules are consolidated in the normative decisions below (revisions 4 and 6) and in the §6.2 catalog, and the Rust parser is continuously compared with the recognizer (Appendix C.1); the typing rules are not yet formalized (§6.2).

**Revision 4 — normative decisions.** (a) **Fabric:** `error name = p;` declares the error probability of capability `name`, with 0 ≤ p < 1 (otherwise E2003); it only feeds the `risk` metric (§7.2) and does not change the ideal simulation. (b) **Time:** time literals are converted exactly to integer picoseconds (`us` denotes µs); a value that is not an integer number of picoseconds is E0003. This keeps the QFC free of binary floating point. (c) **Gate names are reserved:** `h`, `x`, `cx` etc. cannot name variables; the grammar tells a gate from a call by the reserved set, and diagnostic E0001 points out the reserved name. (d) **Bit vectors:** a reference `m` to `bit[N]` in an expression is read as a *little-endian* unsigned integer — element 0 is the least significant bit — so `if m == 2` tests `m[1] = 1 ∧ m[0] = 0`; for a single bit, use `m[i]`. (e) **`parallel`:** the statements in the block must act on disjoint qubits (E1006). (f) **Calls:** calls are expanded during elaboration; recursion is E1007, and calling a generic module or a module with a result was E1018 while there was no instantiation syntax (superseded by revision 6, below). (g) **Version:** the `qfhdl 0.1;` declaration is unique and initial (E0005); any other number is E1016. In revision 4, the Rust parser is continuously compared with the recognizer of Appendix C (Appendix C.1).

**Revision 6 — calls with results and generic instantiation.** (a) **Binding a result:** `let r = M(args);` calls a module that declares a result type and binds the returned value. It is the only call form allowed in `let`, without `adjoint`, since `unitary` blocks return nothing; binding a call that returns nothing is E1014. (b) **Ownership of the result:** a `qubit` result is a new reference owned by the enclosing scope. It must be released with `discard` or transferred with `return` (otherwise E1005), even when the callee returns the very qubit it received through `in`; in that case the caller's earlier name is consumed and using it is E1001. A call to a module with a `qubit` result used as a statement drops the result and is E1005; a `bit` result is an immutable classical binding and may be ignored. (c) **Generic instantiation:** `M<3>(q);` and `let r = M<N, 2>(q);` instantiate the generic constants of `M` in declaration order. Arguments are integer literals or constant names in the caller's scope; their number is checked (E1015) and there is no inference from argument sizes. Parameter sizes and the result type are evaluated with the instantiated constants. (d) **Syntax:** after `let x =`, an identifier followed by `(`, or by generic arguments and `(`, starts a call; anything else is an expression. The choice is unambiguous because expressions contain no calls and comparisons do not chain, so `let c = n < 3;` remains a comparison. (e) **E1018** now covers only classical parameters without a source of values: those of a top-level module and those of `unitary` blocks.

**Revision 7 — elaboration limit.** Elaboration unrolls `for` loops and inlines calls, so its cost is not bounded by the size of the text: two nested loops with ranges of 10⁵ describe 10¹⁰ steps. It therefore stops with E1020 after 1,048,576 steps — elaborated statements, loop iterations and emitted operations —, a limit far above every example and lesson. The limit protects the checker, the language server and the MCP server, which receive third-party code. Together with the limit of 4,096 elements per array (E1010) and the prohibition of recursion (E1007), it guarantees that elaboration terminates.

## 12. Rust engine and compilation architecture

~~~mermaid
flowchart TD
 A[QF-HDL source] --> B[AST and elaborator]
 B --> C[Linear semantic QF-IR]
 C --> D[Verified optimization]
 F[Fabric and profile] --> E[Deployment synthesis]
 D --> E
 E --> G[Scheduled plan]
 G --> V[Independent verifier]
 V --> H[Simulator]
 V --> I[Export]
 V --> J[Costs and evidence]
~~~

Each stage must produce a versioned representation. The CLI, the planned graphical interface (Studio), the Language Server Protocol (LSP) server and the MCP will use the same API. There is no less rigorous compilation path for AI.

### 12.1 Rust workspace structure

~~~text
q-fabric/
  crates/
    qf-syntax/       lexer, parser, AST and spans
    qf-semantics/    types, effects, symbols, linearity
    qf-ir/           SSA and verifier
    qf-fabric/       profiles, topology and transitions
    qf-compile/      lowering, passes, ASE, routing, scheduling
    qf-sim/          statevector and backends
    qf-protocol/     network resources and protocols
    qf-verify/       equivalence and evidence
    qf-interop/      OpenQASM and QIR by profile
    qf-experiment/   reproducible scientific execution
    qf-mcp/          embedded MCP server
    qf-cli/          check, build, run, explain
  profiles/
  examples/
  benchmarks/
  tests/
  docs/
~~~

**Status in revision 4.** The workspace of the reference implementation contains `qf-syntax`, `qf-semantics`, `qf-ir`, `qf-fabric`, `qf-compile`, `qf-sim`, `qf-verify`, `qf-qfc` (JCS and QFC sealing), `qf-interop` (OpenQASM 3), `qf-api` (single versioned facade), `qf-cli`, `qf-mcp` and `qf-lsp`, plus QF Studio (desktop application over the same API). `qf-protocol` and `qf-experiment` do not exist yet. The core crates do not depend on the network, the file system or a user interface, and also compile to WebAssembly, a precondition for a future web version.

Use exhaustively matched enumerated types (enums), *newtypes* for identifiers, bounds-checked index arithmetic, typed errors and no `unsafe` blocks in the initial core code. Candidate dependencies: num-complex, serde, rayon, rmcp. Pin versions and licenses when implementing. Choose a small parser after evaluating diagnostics and maintenance.

~~~rust
pub trait Backend {
    fn capabilities(&self) -> Capabilities;
    fn execute(
        &mut self,
        plan: &VerifiedPlan,
        budget: &RunBudget,
        seed: u64,
    ) -> Result<RunResult, EngineError>;
}
~~~

The `VerifiedPlan` type will have a constructor restricted to the verifier. This barrier helps enforce invariants without constituting a proof of the whole system. Owning references to qubits in Rust must not implement the `Copy` or `Clone` traits; this does not prevent legitimate internal copies of the simulator's classical data, such as snapshots. Ownership will still have to be checked during parsing, *lowering* to the IR and execution.

### 12.2 Backends and real efficiency

| Backend | Advantage | Limit |
|---|---|---|
| CPU *statevector* | Reference for pure states and a universal gate set; measurements can be simulated by conditioned trajectories. | O(2^n) memory; fixed-arity gates usually O(2^n) per application. |
| Density matrix | Exact mixed channels for small instances. | O(4^n). |
| Quantum trajectories | Noisy channels by sampling. | Statistical error. |
| Stabilizers | High scale for appropriate Clifford/QEC. | Not universal without extension. |
| Tensor networks | Benefit on favorable structures. | Contraction may have exponential cost. |
| GPU | Parallelism and vector access. | VRAM and transfer; does not remove complexity. |
| Conventional FPGA | Potential acceleration of specific computations. | Does not implement physical qubits. |

With 16-byte FP64 complex numbers, 24, 26, 28 and 30 qubits require 256 MiB, 1 GiB, 4 GiB and 16 GiB respectively for the statevector alone. A 14-qubit density matrix already requires 4 GiB. On a reference configuration, such as a laptop with an NVIDIA RTX 3050 GPU with a nominal 6 GB of VRAM (a commercial unit, distinct from GiB), 28 qubits take 4 GiB for the state vector alone, with no guarantee of execution. The first version prioritizes the CPU and memory limits; later GPU support requires its own benchmarks and infrastructure.

### 12.3 Planning

Build a directed acyclic graph (DAG) with dependencies and reservations. For each acyclic execution region, scheduling must respect qubits, couplers, zones, classical channels, latencies and shared resources. Control flow between regions must preserve conditions and effects. First implementation: breadth-first search (BFS) for paths, and deterministic mapping and *list scheduling*; later, local search, constraint solvers and topology optimization. Gates on distinct subsystems may ideally commute, but hardware may share lines or exhibit crosstalk.

### 12.4 Compilation evidence

Each plan identifies the inserted changes, final mapping, satisfied constraints, model parameters, verification level and solution quality: proven optimality, feasible solution (possibly found by a heuristic), inconclusive result — including by timeout — or proven infeasibility. Never call a solution not found by a heuristic a proof of infeasibility. The report distinguishes estimate from measurement and does not attribute hardware fidelity to an ideal simulator.

**Revision 4 — stable labels.** The API and the QFC use: `optimal` (with metric, value and the proof's **scope**, for example the lower bound of one native two-qubit gate per logical CX/CZ in gate-by-gate synthesis — optimal within the declared scope, not globally optimal), `best_found` (best value found, indicating whether exploration was exhaustive), `inconclusive` (undecided constraints, W4002), `proven_infeasible` (with reasons) and `no_plan_found` (E4006, explicitly not a proof). The verifier's verdict is separate from quality: `verified`, `failed` or `inconclusive`.

## 13. Internal MCP: making the engine natively accessible to AI

The Model Context Protocol (MCP) and its official Rust SDK, `rmcp` [R40], provide a basis for tools, resources and prompts. Revision 2026-07-28 of the protocol was published as stable; the launch announcement recorded beta support in the Rust SDK [R58]. Pin the concrete SDK version and check its maturity and interoperability before implementing; do not infer the current state of the SDK from the historical announcement. Pin a compatible version and negotiate capabilities; do not assume interoperability with every client.

~~~mermaid
flowchart LR
  A[Agent or IDE] --> B[Integrated MCP]
  B --> C[Typed API]
  C --> D[Compiler and verifier]
  C --> E[Simulator]
~~~

The MCP is optional and is not invoked by gate semantics. The engine must compile without AI, and the agent only uses authorized tools that go through normal validation. Do not replace results with conjectural answers.

| Proposed MCP tool | Inputs | Output |
|---|---|---|
| qf_spec | version and topic | norms, examples and capabilities |
| qf_check | source, profile | diagnostics, source location ranges (*spans*) and effects |
| qf_compile | source, profile, synthesis contracts, seed | plan, estimates and validity |
| qf_explain | plan and operation | origin, decision, cost |
| qf_simulate | plan, shots, seed, budget | histogram, metadata and result status |
| qf_verify | two artifacts, mode, tolerance | equivalence/counterexample/inconclusive |
| qf_compare | profiles, budget, plan | comparison under an identified model |
| qf_protocol | name and endpoint types | template and preconditions |
| qf_suggest_patch | diagnostic and revision | proposed diff without modification |
| qf_apply_patch | expected revision, approved diff | revision or conflict |

The MCP starts at S4; `qf_compile` and its result schemas are experimental until S5, with no promise of backward compatibility before freezing. Version schemas and capabilities independently of the transport version. First MCP release: `qf_spec`, `qf_check`, `qf_compile`, `qf_simulate` and `qf_explain`, with limited local execution and no modification of source files. The future `qf_apply_patch` tool must require authorization, revision control and validation; arbitrary execution of shell commands will not be made available.

**Status in revision 4.** The MCP server of the reference implementation is local (stdio, newline-delimited JSON-RPC) and was written on top of the API itself, without the `rmcp` SDK, to keep the surface and dependencies small while the SDK stabilizes. It negotiates protocol revisions 2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05; revision 2026-07-28 is not announced yet. It exposes nine read-only tools — `qfhdl_check`, `qfhdl_circuit`, `qfhdl_run`, `qfhdl_build`, `qfhdl_reproduce`, `qfhdl_explain`, `qfhdl_oracle`, `qfhdl_import_openqasm` and `qfhdl_export_openqasm` — and the `qfhdl://diagnostics` resource. The tools receive source code as text, never paths, which rules out directory traversal and disk writes by construction; results carry versioned structured data and a textual copy, and tool errors are flagged as such. The patch tools of the table remain future work. The same result is obtained through the CLI (`qf`), and the QFC produced by any surface has the same hash.

Conceptual resources: qf://spec/0.1, qf://profile/ideal-line3, qf://plan/<hash>, qf://diagnostics/<id>, qf://examples/bell. Optional teaching prompts: explain a circuit, fix a linearity error, design a target, compare deployments.

Example of a desired response, not an execution result:

~~~json
{
  "schema": "qf.check.v1",
  "status": "ok",
  "profile": "ideal-line3",
  "diagnostics": [],
  "effects": ["allocate", "unitary", "measure", "discard_or_reset"],
  "physical_timing": false,
  "verified": ["type_check", "linear_ownership"],
  "not_verified": ["hardware_fidelity", "global_optimality"]
}
~~~

Authoring flow: consult the specification → generate source → check → resolve diagnostics → compile → simulate → verify → document. The agent receives explanations and structured data. The compiler is the authority on semantics, and the agent is an authoring assistant, not a source of truth.

**Security:** local stdio by default; optional HTTP with authentication and authorization, origin protection, limits and transport review. Validate data schemas, identifiers, project directories (roots) and paths; prevent *path traversal* and access outside the authorized area through symbolic links. Do not execute arbitrary shell commands, do not interpret source as instructions to the agent, do not reveal private data. Limit qubits, RAM, shots, time and expansion. Cancel jobs; record version, seed and hashes without secrets. MCP unavailability must not prevent use of the CLI.

---

# Part IV — Scientific program

## 14. Hypotheses and comparative evaluation

| Hypothesis | Experiment | Falsifiable criterion |
|---|---|---|
| H1 — simplicity | Equivalent tasks with Bell, GHZ, QFT, feedback and teleportation in QF-HDL, OpenQASM, and QHDL/Q# when feasible. | Reduction in editing effort and failure rate; protocol below. |
| H2 — adaptive synthesis | ASE versus SWAP, bridge, small exact search, SABRE, Qiskit/TKET and DPQA compilers when compatible; ablation of state analysis. | Lower latency or modeled cost with comparable equivalence, initial/final resources and budget; without violating constraints. |
| H3 — co-design | Fixed algorithm and various topologies under the same budget. | Better Pareto configurations, measuring compilation effort. |
| H4 — QEC profiles | Surface/color/qLDPC with reference tools and the same noise. | Consistency of estimates and schedules; measure logical error. |
| H5 — MCP | Equivalent tasks with and without MCP tools, same model and budget. | Higher proportion of valid programs according to an independent verifier; attempts and time secondary. |
| H6 — relational time | History states of dimensions 2, 4, 8; compare theoretical conditional states. | Correct fidelity and residue in the model, with documented impact of noise. |

All hypotheses are proposals. Counting lines without libraries and profile could manipulate the result. Separate lines of the algorithm, configuration, manual decisions, corrections, learning time, execution time, memory and circuit cost. Studies with people require a protocol and consent; start with automated evaluation.

Metrics: depth, two-qubit gates, peak qubits/ancillas/pairs, duration, waiting, success probability, conditional fidelity, memory use, logical error per cycle/operation, compilation cost, usability and valid-code rate.

### 14.0 Proposed experimental protocol for pre-registration

The thresholds below are initial design criteria, not results. Register the protocol in AEGIS before data collection, after an independent pilot used only to estimate variance and sample size; freeze benchmarks, versions, unit of analysis, seeds and compilation budget. Do not exclude timeouts or inconclusive diagnostics. Separate algorithmically equivalent cases from state preparation and arbitrary unitaries; give the baselines the same information about ancillas and availability. For each task, compare the cost distribution and the proportion of valid plans, paired by instance, with confidence intervals. Report failures and verifier overhead.

- H1: primary metric, number of editing tokens until the first valid program, including deployment and specific libraries; initial target of a 15% median reduction and no significant drop in validity. Account for time and errors by category.
- H2: primary metric, total modeled latency in separate sets (static, reconfigurable and distribution); initial target of a 10% median reduction in the sets where the model has complete costs, with verified equivalence. Report success rate over all instances, CX gates, depth, risk and compilation time. Evaluate didactic SWAP, bridge, SABRE, Qiskit and TKET in identified versions; for DPQA, OLSQ-DPQA/Enola/Bloqade according to capability compatibility. Do not attribute gains to cases the comparator does not support; present them separately. Also compare ASE without and with state analysis, isolating its contribution.
- H5: primary metric, proportion of valid tasks within a fixed budget of tokens, calls and time; target difference of 10 percentage points. Initially 20 repetitions per task and condition, with seeds when supported, randomized order, and frozen model, version, temperature and tools. A model without a deterministic seed requires recording independent repetitions. Measure time and attempts secondarily; use paired confidence intervals or resampling by task, including failures.
- The thresholds and number of repetitions must be confirmed by the pre-registration before measuring the evaluation sets. A result below a threshold is not a success; lack of significance does not prove equivalence. No comparative benchmarks were executed in this revision.

### 14.1 Minimal test suite

MQT Bench [R41] provides algorithms and abstraction levels; MQT QCEC [R42] has complementary equivalence approaches; Stim [R43] offers stabilizer simulation and detector formats. Interoperability needs tests; it is not assumed.

| Case | Ideal result |
|---|---|
| HH, XX | Identity. |
| H on zero | P(0)=P(1)=0.5. |
| Bell | P(00)=P(11)=0.5; X correlation as well. |
| GHZ | 0^n, 1^n equiprobable; coherence separately. |
| Teleportation | Fidelity 1 and entangled reference preserved. |
| line3 routing | Equivalence after the final map. |
| Reset in Bell | One qubit at zero, the other in I/2. |
| Ideal feedback | Result zero. |
| Ancilla | Clean and uncorrelated, or explicit diagnostic/discard. |
| Topology | Missing actions diagnosed. |
| MCP | CLI and MCP agree; limits applied. |
| Cyclic relational | Correct conditionals and invariance over the chosen cycle. |

Use appropriate numerical tolerances and statistical intervals. The results of independent repetitions (*shots*) must not be judged by exact equality between observed frequency and theoretical probability; statistical criteria defined in advance must be used. To compare performance, record hardware, version, seed, threads, noise models, latencies and parameters.

### 14.2 AEGIS Discovery

AEGIS Discovery is the project's laboratory for registering and reproducing experiments, designed to preserve protocols, artifacts and evidence. Each experiment will have an ID, hypothesis, version, model, seed, environment, raw data, code, protocol, metric, interpretation, limitation and a status PROPOSED/IMPLEMENTED/EXECUTED/VALIDATED/REPRODUCED/REJECTED. The REPRODUCED status will only be assigned after an independent execution under the terms of the defined protocol. Do not omit negative results.

## 15. Development roadmap: progressive complexity

| Milestone | Scope | Acceptance criterion |
|---|---|---|
| S0 | Core, examples, semantics and IR | EBNF recognizer and positive/negative cases; proof of semantic consistency still pending. |
| S1 | Rust core: state vector, gates, measurement and reset | Vector tests, Bell and reset. |
| S2 | Compiler frontend and linearity | Suite of valid and invalid cases and bounded fuzzing. |
| S3 | Ideal fabric, line and grid | Small exhaustive equivalence, SWAP, bridge, mapping and zero facts. |
| S4 | Integrated MCP and CLI | Parity, versioned experimental schemas, limits. |
| S5 | ASE, scheduling, objectives and QFC/JCS | Synthesis contracts with unverifiable constraints are not accepted as verified. |
| S6 | Teleportation and protocols | Six states, reference, consumption, failure. |
| S7 | Optimization and OpenQASM | Benchmarks and verified compatibility. |
| S8 | QEC and modalities | Independent reference. |
| S9 | Relational laboratory and ASE extensions | Independent research; reproduction before innovation. |

The first publishable implementation should favor a small, verifiable and well-tested core, without initially pursuing the breadth of an HDL such as SystemVerilog. Do not implement all types and backends before securing ideal physics, linearity and validation. A large language model (LLM) must not be a requirement for compiling.

### 15.1 Editorial structure for evolution into a book

Volume I: foundations of computational quantum mechanics; circuits and states; architecture models; learning QF-HDL; Bell, GHZ, teleportation; exercises.

Volume II: language design; lexical and syntactic analysis; linear types and effects; IR; compilation passes; equivalence; Rust compilation; conformance tests.

Volume III: reconfigurable fabrics; mapping; scheduling; QEC; networks; profiles; MCP; experimentation and scientific methods.

Each future chapter must contain a problem, derivation, minimal example, Rust implementation, reproducible test, exercises and original reading. Use a fixed language version for the examples. Do not publish as a functional software book until the examples run against the compiler.

## 16. Historical complement: Inovação Tecnológica as a discovery trail

Articles from the Brazilian science-news portal *Inovação Tecnológica* were searched to identify historical and recent ideas. These articles are secondary sources useful for discovery; they do not replace primary articles. Titles are given in the original Portuguese, followed by a translation.

| Selected article | Scientific reading and implication |
|---|---|
| [Mais um passo rumo ao computador quântico (2003)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=010150031104&id=010150031104) — "One more step toward the quantum computer" | Historical milestone of solid-state quantum gates. Motivation: start with minimal primitives; do not repeat the broad claim of superiority for any computation. |
| [Brasileiro cria novo design radical de computador quântico (2017)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=brasileiro-cria-novo-design-radical-computador-quantico&id=010150170908) — "Brazilian creates a radical new quantum computer design" | Tosi et al. [R44] propose a silicon architecture with robust long-range couplings. Inspiration: edges with varied physical capabilities, not only geometric adjacency. |
| [Computação quântica sem erros é demonstrada na prática (2022)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=computacao-quantica-sem-erros-demonstrada-pratica&id=010150220526) — "Error-free quantum computing is demonstrated in practice" | Entry point to QEC. The title does not allow concluding a total absence of errors; evaluate code, operation, distance and residual error. This headline was not used as primary evidence. |
| [Computador quântico pode chegar a 100.000 qubits atômicos (2026)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=qubits-atomicos&id=010150260116) — "Quantum computer may reach 100,000 atomic qubits" | The primary literature [R45–R46] distinguishes 6,100 highly coherent atoms, a demonstration with more than 1,000 atoms and a potential of more than 100,000 traps. This is not a demonstration of 100,000 logical qubits or of universal computation at that scale. It inspires sparse fabrics with dynamic occupancy and zone-based planning. |
| [Computadores quânticos saltam para dimensões mais elevadas (2026)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=computadores-quanticos-dimensoes-elevadas&id=010150260505) — "Quantum computers jump to higher dimensions" | The primary article [R47] addresses a controlled-phase gate for photonic qudits, including a *heralded* protocol. Inspiration: a parametric type and probabilistic channels, without presuming physical universality. |
| [Tempo intrínseco sem relógio (2026)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=tempo-intrinseco-sem-relogio&id=010130261208) — "Intrinsic time without a clock" | Original motivation of the project; the fundamental reference [R23] is from 2021. It inspires the relational-dynamics laboratory, separate from the conventional scheduler. |

## Conclusion

The most defensible path is to create a language that is small on the surface and deep in its semantics, able to explain what the compiler decided. The scientific differentiator to investigate is not creating more gates, but integrating resources, synthesis contracts, reconfiguration and state-aware analysis into a verifiable adaptive engine, including quantum communication and next-generation types. MCP can make this engineering accessible to agents, provided that AI does not replace validation.

The scientific contribution will depend on the ability to measure, reproduce and, when the evidence so indicates, refute the hypotheses formulated.

---

# Appendix A — Local mathematical verification

A Python script with no external dependencies was run to check three properties: Bell normalization; equality of the operator CX(0,2) with SWAP(0,1) → CX(1,2) → SWAP(0,1) over all eight basis states; the cyclic history state with T=2 and U=X, invariant under X_C⊗X_S, with conditional states |0⟩ and |1⟩ of probability 1/2.

**Original observed result:** PASS: Bell + norm; routing equivalence on 8 basis states; cyclic relational history (2 clock outcomes). Tolerance 10^-12. This does not validate the language, Rust, hardware or performance hypotheses. The script executed:

~~~python
import math, cmath
def apply(state,n,q,m):
    out=state[:]
    for i in range(1<<n):
        if i&(1<<q): continue
        j=i|(1<<q)
        out[i]=m[0][0]*state[i]+m[0][1]*state[j]
        out[j]=m[1][0]*state[i]+m[1][1]*state[j]
    return out
def cx(s,c,t):
    out=[0j]*len(s)
    for i,a in enumerate(s): out[i^((1<<t) if i&(1<<c) else 0)]=a
    return out
def swap(s,a,b):
    return cx(cx(cx(s,a,b),b,a),a,b)
def close(a,b): return max(abs(x-y) for x,y in zip(a,b))<1e-12
H=[[1/math.sqrt(2),1/math.sqrt(2)],[1/math.sqrt(2),-1/math.sqrt(2)]]
s=apply([1+0j]+[0j]*7,3,0,H)
direct=cx(s,0,2)
routed=swap(cx(swap(s,0,1),1,2),0,1)
assert close(direct,routed)
assert abs(sum(abs(x)**2 for x in direct)-1)<1e-12
# Verify routing on all 8 computational basis inputs, not just the Bell input.
for k in range(8):
    s=[complex(i==k) for i in range(8)]
    assert close(cx(s,0,2),swap(cx(swap(s,0,1),1,2),0,1))
# Cyclic history state of clock dimension 2 with system operation X.
# |Psi>=(|00>+|11>)/sqrt(2); (X_C tensor X_S)|Psi>=|Psi>.
s=[1/math.sqrt(2),0,0,1/math.sqrt(2)]
assert close(s,s[::-1])
for t in range(2):
    cond=[s[t],s[t+2]]
    p=sum(abs(x)**2 for x in cond)
    assert abs(p-.5)<1e-12
    assert close([a/math.sqrt(p) for a in cond],[complex(i==t) for i in range(2)])
print("PASS: Bell + norm; routing equivalence on 8 basis states; cyclic relational history (2 clock outcomes).")
~~~

## A.1 Additional checks of revision 1

Two new properties were tested with a second script free of external libraries: the equivalence of routing on a four-site line for the 16 computational basis states, with and without restoring the mapping; and the ideal teleportation of six pure reference states (±X, ±Y and ±Z), plus an input entangled with an external qubit, considering the four measurement outcomes in each case. The 28 teleportation branches were checked individually, including the probability 1/4. The numerical tolerance was 10^-12.

**Observed results:** PASS in both tests. These results verify the reference mathematical circuits, not a compiler or real hardware.

~~~python
# Additional check: 4-site routing and teleportation.
# Vector convention: bit k corresponds to qubit k (little-endian).
import math
def gate(s,q,m):
    out=s[:]
    for i in range(len(s)):
        if i & (1<<q): continue
        j=i|(1<<q)
        out[i]=m[0][0]*s[i]+m[0][1]*s[j]
        out[j]=m[1][0]*s[i]+m[1][1]*s[j]
    return out
def cx(s,c,t):
    out=[0j]*len(s)
    for i,a in enumerate(s):
        out[i^((1<<t) if i&(1<<c) else 0)]=a
    return out
def swap(s,a,b):
    return cx(cx(cx(s,a,b),b,a),a,b)
def close(a,b): return max(abs(x-y) for x,y in zip(a,b))<1e-12
H=[[1/math.sqrt(2),1/math.sqrt(2)],[1/math.sqrt(2),-1/math.sqrt(2)]]
X=[[0,1],[1,0]]
Z=[[1,0],[0,-1]]
for k in range(16):
    s=[complex(i==k) for i in range(16)]
    forward=cx(swap(swap(s,0,1),1,2),2,3)
    expected=cx(s,0,3)
    assert close(forward,swap(swap(expected,0,1),1,2))
    assert close(swap(swap(forward,1,2),0,1),expected)
print("PASS: line4 routing, 16 basis inputs, with and without restored layout")
def teleport_branches(src,reference=False):
    n=4 if reference else 3
    # src=q0, sender resource=q1, receiver=q2, optional reference=q3.
    s=[0j]*(1<<n)
    for i,a in enumerate(src):
        s[(i&1)|((i>>1)<<3)]=a
    s=cx(gate(s,1,H),1,2)
    s=gate(cx(s,0,1),0,H)
    for mz in range(2):
        for mx in range(2):
            branch=[a if (i&1)==mz and ((i>>1)&1)==mx else 0j for i,a in enumerate(s)]
            prob=sum(abs(a)**2 for a in branch)
            assert abs(prob-.25)<1e-12
            branch=[a/math.sqrt(prob) for a in branch]
            if mx: branch=gate(branch,2,X)
            if mz: branch=gate(branch,2,Z)
            out=[branch[mz|(mx<<1)|((i&1)<<2)|((i>>1)<<3)] for i in range(len(src))]
            assert close(src,out) # global phase also matches this convention
v=1/math.sqrt(2)
for src in ([1,0],[0,1],[v,v],[v,-v],[v,1j*v],[v,-1j*v]):
    teleport_branches(src)
teleport_branches([v,0,0,v],True)
print("PASS: teleportation, 6 pure inputs + entangled reference, all 4 branches each")
~~~

## A.2 Revision 3 — exhaustive search and state-aware synthesis

The BFS below explores invertible binary linear maps (GF(2)), starting from the identity, through bidirectional CX gates between neighbors. Each edge costs one gate, so the first arrival at a target transformation is optimal in this finite space. For a free final map, the target set contains permutations of the rows of the remote-CX map; the compiler must record the corresponding map. The constructions are tested on basis states, which implies linear equality on superpositions and with external references within the ideal model. The Bell construction is validated on the preparation subspace, not as a generic unitary. The script also checks state transfer to a clean destination with two CX gates.

**Observed result:** three-site line: 4 CX with or without restoration; four-site line: 8 CX with restoration, 7 without; Bell: 3 CX on the three-site line and 5 CX in three layers on the four-site line; clean-destination transfer: PASS. The test accepts only the ideal CX model and the specified preconditions; it does not validate physical costs.

~~~python
from collections import deque
from itertools import permutations
from math import sqrt
def shortest(n, free):
    start = tuple(1 << i for i in range(n))
    target = list(start)
    target[-1] ^= target[0]
    target = tuple(target)
    targets = {target}
    if free:
        targets = {tuple(target[i] for i in p)
                   for p in permutations(range(n))}
    gates = [(i, j) for i in range(n) for j in (i-1, i+1)
             if 0 <= j < n]
    paths = {start: ()}
    queue = deque([start])
    while queue:
        state = queue.popleft()
        if state in targets:
            return paths[state], state
        for c, t in gates:
            v = list(state)
            v[t] ^= v[c]
            v = tuple(v)
            if v not in paths:
                paths[v] = paths[state] + ((c,t),)
                queue.append(v)
    raise AssertionError("unreachable")
def cx_bits(x, c, t):
    return x ^ (((x >> c) & 1) << t)
def circuit(x, gates):
    for c,t in gates:
        x = cx_bits(x,c,t)
    return x
for n, want_fixed, want_free in [(3,4,4),(4,8,7)]:
    fixed, _ = shortest(n, False)
    free, rows = shortest(n, True)
    assert (len(fixed), len(free)) == (want_fixed,want_free)
    for x in range(1 << n):
        assert circuit(x, fixed) == cx_bits(x,0,n-1)
        expected = sum(((x & v).bit_count() % 2) << j
                       for j,v in enumerate(rows))
        assert circuit(x, free) == expected
    print(f"line{n}: fixed={len(fixed)}, free={len(free)}, path={fixed}")
# States prepared from all zero after one H at the specified site.
# CX permutations map the two nonzero basis amplitudes exactly.
for n, h, layers, end in [
    (3,0,[[(0,1)],[(1,2)],[(0,1)]],0b101),
    (4,1,[[(1,2)],[(1,0),(2,3)],[(0,1),(3,2)]],0b1001)
]:
    for layer in layers:
        sites = [v for gate in layer for v in gate]
        assert len(sites) == len(set(sites))
        assert all(abs(c-t)==1 for c,t in layer)
    gates = [g for layer in layers for g in layer]
    assert circuit(0,gates)==0
    assert circuit(1<<h,gates)==end
    assert abs(2*(1/sqrt(2))**2-1)<1e-12
    print(f"Bell line{n}: {len(gates)} CX, {len(layers)} layers")
# Transfer an unknown source to a clean target. For arbitrary
# external reference, equality extends by linearity on this subspace.
for b in (0,1):
    for ref in (0,1):
        inp = b | (ref<<2)
        out = circuit(inp, [(0,1),(1,0)])
        assert out == (b<<1) | (ref<<2)
print("PASS: 2-CX clean-target transfer incl. external reference")
~~~

## A.3 Revision 4 — automated checks of the reference implementation

The checks below are run by the implementation's test suite (`cargo test --workspace`, the Studio tests and the differential test of Appendix C.1). They attest the behavior of the code in the covered cases; they are not a formal proof, a benchmark or a hardware measurement.

| Check | What is verified |
|---|---|
| Standard gate matrices | The 36 gates of OpenQASM 3's `stdgates.inc` against reference matrices, exactly or up to global phase, as declared. |
| JCS | RFC 8785 test vectors, including numbers and UTF-16 ordering of keys. |
| QFC | Deterministic sealing (identical bytes across runs), rejection of duplicate keys, tamper detection and reproduction from the source. |
| Bell on `AdaptiveLine` (§7.2) | Plan with the 0↔3 coupler switched on, one two-qubit gate (optimal within the gate-by-gate scope), latency of 1.25 µs ≤ 2 µs and 15/15 checks of the independent verifier. |
| Teleportation and feedback | Exact distributions by branch enumeration; marginals checked against analytical values (for example, sin²(0.35)). |
| Statistics | Sampled frequencies compared with exact probabilities through a Wilson interval and a χ² goodness-of-fit test, never by equality. |
| OpenQASM 3 | Import and export with a loss report; a round trip preserves the exact distribution of the examples. |
| Studio Learn mode | For all seven exercises, the reference solution passes and the starter does not. |
| Studio–engine contract | Engine output recorded and validated against the interface's runtime schemas. |
| Calls with results (revision 6) | `Teleport` called from another module: two hops reproduce sin²(0.35) exactly, and the caller's plan passes the independent verifier. Reusing the consumed argument (E1001), leaving the result unreleased or dropping it (E1005) and wrong generic arity (E1015) are rejected. |
| Verifier independence (revision 7) | Plans with tampered `qubits`, `depth` or `risk` are refuted by the matching check, and requirements are evaluated on recomputed metrics. `risk` without the rate of an operation used is unknown and the verdict is `inconclusive`; `require swaps` stays undecided in the verifier; a refuted plan is not exported; loops and calls beyond the elaboration limit stop with E1020. |
| §5 and §8.2 examples (revision 6) | The blocks of each section, assembled in order into one file, pass the full `qf check` with no errors or warnings, in both the Portuguese and the English manuscript. |

# Appendix B — Technical glossary and editorial conventions

The original Portuguese text prefers Brazilian terminology when it is established and unambiguous, and keeps English terms established in industry when they ease communication with documentation, tools and international literature. Identifiers, reserved words and tool names are not translated. This translation keeps the glossary so that readers can map the terms of both versions.

| Term (English / Portuguese original) | Equivalent or explanation |
|---|---|
| Coupler (*acoplador*) | Resource that enables interaction between qubits. |
| Ancilla | Auxiliary qubit, used in intermediate computations or syndrome extraction. |
| Backend | Execution or code-generation layer specific to a target. |
| Adaptive Synthesis Engine (ASE) | Proposed engine that compares and validates legal synthesis strategies. |
| Bridge gate | Construction of a non-adjacent interaction using local gates while preserving the map. |
| Baseline | Predefined comparative reference. |
| Benchmark | Comparative test with explicit methodology and metrics. |
| Bitstream | Configuration format; QFC is its virtual analogue, not a physical FPGA file. |
| Checkpoint | Restore point of the simulator's classical state. |
| Synthesis Contract (*Contrato de Síntese*) | QF-HDL concept that groups hard constraints, optimization objectives and, when applicable, placement directives on the target. |
| Crosstalk | Cross-interference between resources or control lines. |
| Deploy / deployment (*implantação*) | Selection and configuration of the target according to the program's requirements. |
| Gate (*porta quântica*) | Elementary operation, usually unitary in the case of an ideal circuit gate. |
| Hard constraint (*restrição obrigatória*) | Must be satisfied for acceptance. |
| Heralding | Classical signaling of the successful occurrence of a probabilistic quantum event. |
| Lowering | Translation of one representation into another of lower abstraction level. |
| JCS | JSON Canonicalization Scheme, RFC 8785. |
| Reference implementation (*implementação de referência*) | Experimental implementation that accompanies the specification and whose behavior is verified by tests; it is not a stable release and does not define the language on its own. |
| Mapping (*mapeamento*) | Association between qubit identities and target sites. |
| Ownership (*propriedade*) | Exclusive and traceable control of a reference to a resource. |
| Parser / lexer (*analisador sintático / léxico*) | Syntactic analyzer / lexical analyzer. |
| QEC | Quantum error correction. |
| QFT | Quantum Fourier transform. |
| Routing (*roteamento*) | Insertion or selection of operations that realize interactions under connectivity constraints. |
| Scheduling (*escalonamento*) | Temporal ordering of operations and resource allocation. |
| Seed (*semente*) | Seed of the pseudo-random generator for reproducible experiments. |
| Shots | Repetitions of a circuit or experiment for statistical collection. |
| Soft constraint | Desirable constraint whose violation may be admitted according to the optimization model; in QF-HDL, preferences are ordered objectives, not hard constraints. |
| State-Aware Quantum Synthesis | Synthesis conditioned on demonstrated facts about the state; not the reading of arbitrary amplitudes. |
| Statevector (*vetor de estado*) | Pure state vector in a specified basis. |
| Differential testing (*teste diferencial*) | Comparison of two independent implementations on the same inputs; every disagreement is a failure or a documented exception. |
| Uncomputation | Reversal of auxiliary computations to remove intermediate information without changing the intended result. |
| Fabric (*malha*) | Virtual architecture: sites, couplers, capabilities, durations and error rates. |
| Site (*sítio*) | Physical or virtual place where quantum information can reside. |

# Appendix C — Syntax recognizer and conformance tests

The script below reads the EBNF of section 11 directly and builds a recognizer from parser combinators (Python with pyparsing 3.3.2). Save the block as `check_grammar.py`, install the dependency in an isolated environment and run `python check_grammar.py QF-HDL-v0.1-Manuscrito-de-Pesquisa.md` (the script works equally on this English translation, whose grammar and programs are identical). Core blocks are analyzed separately, with a version prefix when necessary. Extensions identified by // experimental: are deliberately excluded. It includes additional positive cases and negative cases. It does not check symbols, types, semantics, arity, ownership or feasibility; the surface grammar is not a compiler.

**Observed result:** PASS — 11 core fragments, 4 additional positive cases, 9 negative cases rejected; 3 experimental extensions excluded (revision 4: one negative case added for the `error` production; revision 6: one positive and two negative cases for calls with results and generic arguments). The additional positive inputs are syntactic cases, not semantically verified programs.

~~~python
# Reference syntax recognizer; requires pyparsing (tested 3.3.2).
# Reads EBNF and source examples directly from the manuscript.
import re, sys
from pathlib import Path
import pyparsing as pp
def grammar_from_ebnf(source):
    # Grammar notation: quoted literals, /regex/, comma sequence,
    # | choice, [] optional, {} repetition and () grouping.
    tokens = re.findall(r'"[^"]*"|/[^/]+/|[A-Za-z_][A-Za-z_0-9]*|[=;,|()\[\]{}]', source)
    rules = {}
    i = 0
    while i < len(tokens):
        name, eq = tokens[i:i+2]
        assert eq == "=" and name not in rules
        i += 2
        j = i
        while tokens[i] != ";":
            i += 1
        rules[name] = tokens[j:i]
        i += 1
    forms = {name: pp.Forward() for name in rules}
    keywords = {t[1:-1] for t in tokens if t.startswith('"')
                and re.fullmatch(r'[A-Za-z_][A-Za-z_0-9]*', t[1:-1])}
    # Identifiers cannot be reserved words; name permits capability keywords.
    reserved = "(?!(?:" + "|".join(sorted(keywords)) + r")\b)"
    closing = {"(": ")", "[": "]", "{": "}"}
    def build(parts, rule):
        pos = 0
        def take():
            nonlocal pos
            t = parts[pos]
            pos += 1
            return t
        def atom():
            t = take()
            if t in closing:
                value = choice()
                assert take() == closing[t]
                return {"(": lambda x:x, "[": pp.Optional,
                        "{": pp.ZeroOrMore}[t](value)
            if t.startswith('"'):
                v = t[1:-1]
                return pp.Keyword(v) if v in keywords else pp.Literal(v)
            if t.startswith("/"):
                return pp.Regex((reserved if rule == "id" else "") + t[1:-1])
            return forms[t]
        def seq():
            values = [atom()]
            while pos < len(parts) and parts[pos] == ",":
                take()
                values.append(atom())
            return pp.And(values)
        def choice():
            values = [seq()]
            while pos < len(parts) and parts[pos] == "|":
                take()
                values.append(seq())
            return pp.MatchFirst(values)
        out = choice()
        assert pos == len(parts), (rule, parts[pos:])
        return out
    for name, parts in rules.items():
        forms[name] <<= build(parts, name)
    return forms["file"].ignore(pp.cpp_style_comment)
def run(path):
    text = Path(path).read_text(encoding="utf-8")
    grammar = re.search(r"^~~~ebnf\n(.*?)^~~~$", text, re.M|re.S)[1]
    parser = grammar_from_ebnf(grammar)
    ok = experimental = 0
    for code in re.findall(r"^~~~qfhdl\n(.*?)^~~~$", text, re.M|re.S):
        if code.lstrip().startswith("// experimental:"):
            experimental += 1
            continue
        if not code.lstrip().startswith("qfhdl"):
            code = "qfhdl 0.1;\n" + code
        parser.parse_string(code, parse_all=True)
        ok += 1
    good = [
        "qfhdl 0.1; module M<const N:uint,const K:uint>() {qubit q[N] @port(data); rz(-pi/4) q[0]; if true && !false || 1!=2 {x q[0];}}",
        "qfhdl 0.1; deploy GHZ<5> on F {place data[2] at 5; require latency <= 2us;}",
        "qfhdl 0.1; module M() {qubit q[3]; for i in 1..3 {h q[i];}}",
        "qfhdl 0.1; module M() {qubit q; let r = Teleport(q); let m = GHZ<3>(); Spread<N, 2>(r); let c = n < 3;}",
    ]
    bad = [
        "qfhdl 0.1; module M(){qubit q; return measure q;}",
        "qfhdl 0.1; module M(){qubit q; h q}",
        "qfhdl 0.1; deploy M on F {place data[] at 1;}",
        "qfhdl 0.1; module M(){qubit measure;}",
        "qfhdl 0.1; module M(){if 1 && {}}",
        "qfhdl 0.1; module M(){qubit q; h q; } junk",
        "qfhdl 0.1; fabric F { error cx = 1us; }",
        "qfhdl 0.1; module M(){let r = adjoint U(q);}",
        "qfhdl 0.1; module M(){G<>(q);}",
    ]
    for code in good:
        parser.parse_string(code, parse_all=True)
    for code in bad:
        try:
            parser.parse_string(code, parse_all=True)
        except pp.ParseBaseException:
            continue
        raise AssertionError("accepted invalid syntax: " + code)
    print(f"PASS: {ok} core fragments; {len(good)} additional valid; "
          f"{len(bad)} invalid rejected; {experimental} experimental excluded")
if __name__ == "__main__":
    run(sys.argv[1])
~~~

## C.1 Revision 4 — differential test against the Rust parser

The implementation's `conformance/` directory runs the recognizer above, extracted from this manuscript, and the Rust parser (`qf check --syntax-only`) on the same cases: the manuscript's `qfhdl` blocks, the cases of this appendix, a corpus of valid and invalid cases, and deterministic mutations of these cases (fixed seeds). Any disagreement makes the test fail, unless it is covered by a recorded exception with a matching pattern and a justification; an exception that is no longer needed is flagged as stale. Up to revision 3, the only exception was the `error` production of `fabric`, accepted by the implementation and absent from the EBNF; with revision 4 it enters the grammar and the exception is removed.

# References and reading trail

R01. CHEN, J.; WANG, L.; CHARBON, E.; WANG, B. Programmable architecture for quantum computing. Physical Review A, 88, 022311, 2013. https://doi.org/10.1103/PhysRevA.88.022311

R02. NETZER, G.; MARKIDIS, S. QHDL: a Low-Level Circuit Description Language for Quantum Computing. Computing Frontiers, 2023. https://doi.org/10.1145/3587135.3592191 — versão de autor: https://arxiv.org/abs/2305.09419

R03. NETZER, G.; HEGDE, P. R.; PENG, I.; MARKIDIS, S. Tightly-integrated quantum–classical computing using the QHDL hardware description language. Future Generation Computer Systems, 174, 107977, 2026. https://doi.org/10.1016/j.future.2025.107977

R04. CROSS, A. et al. OpenQASM 3: A Broader and Deeper Quantum Assembly Language. ACM Transactions on Quantum Computing, 2022. https://doi.org/10.1145/3505636 — https://openqasm.com/language/ ; https://github.com/openqasm/openqasm

R05. GREEN, A. S. et al. Quipper: a scalable quantum programming language. PLDI, 2013. https://doi.org/10.1145/2491956.2462177

R06. MICROSOFT. Q# documentation, functor application. https://learn.microsoft.com/en-us/azure/quantum/user-guide/language/expressions/functorapplication

R07. BICHSEL, B.; BAADER, M.; GEHR, T.; VECHEV, M. Silq: A High-Level Quantum Language with Safe Uncomputation and Intuitive Semantics. PLDI, 2020. https://doi.org/10.1145/3385412.3386007

R08. PAYKIN, J.; RAND, R.; ZDANCEWIC, S. QWIRE: a core language for quantum circuits. POPL, 2017. https://doi.org/10.1145/3009837.3009894

R09. QSSA: An SSA-based IR for Quantum Computing. CC, 2022. https://doi.org/10.1145/3497776.3517772 ; https://arxiv.org/abs/2109.02409

R10. HIETALA, K. et al. A Verified Optimizer for Quantum Circuits. POPL, 2021. https://rand.cs.uchicago.edu/publication/hietala-2021-verified/

R11. QIR ALLIANCE. Scope and specification. https://github.com/qir-alliance/qir-spec

R12. NIGAM, R.; THOMAS, S.; LI, Z.; SAMPSON, A. A compiler infrastructure for accelerator generators. ASPLOS, 2021. https://doi.org/10.1145/3445814.3446712

R13. CHONG, F. T.; FRANKLIN, D.; MARTONOSI, M. Programming languages and compiler design for realistic quantum hardware. Nature, 549, 180–187, 2017. https://doi.org/10.1038/nature23459 — EPiQC formal constrained compilation: https://www.epiqc.cs.uchicago.edu/formal-constraint-based-compilation

R14. LI, G.; DING, Y.; XIE, Y. Tackling the Qubit Mapping Problem for NISQ-Era Quantum Devices. ASPLOS, 2019. https://doi.org/10.1145/3297858.3304023

R15. BLUVSTEIN, D. et al. Logical quantum processor based on reconfigurable atom arrays. Nature, 626, 58–65, 2024. https://doi.org/10.1038/s41586-023-06927-3

R16. WANG, H. et al. Atomique: A Quantum Compiler for Reconfigurable Neutral Atom Arrays. ISCA, 2024. https://hanlab.mit.edu/projects/atomique

R17. MQT QMAP. Zoned Neutral Atom Compiler. https://github.com/munich-quantum-toolkit/qmap/blob/main/docs/na_zoned_compiler.md

R18. NetQASM — A low-level instruction set architecture for hybrid quantum-classical programs in a quantum internet, 2022. https://doi.org/10.1088/2058-9565/ac753f

R19. VAN DER VECHT, B.; YÜCEL, A. T.; JIROVSKÁ, H.; WEHNER, S. Qoala: an Application Execution Environment for Quantum Internet Nodes, 2025. https://arxiv.org/abs/2502.17296

R20. DELLE DONNE, C. et al. An operating system for executing applications on quantum network nodes. Nature, 2025. https://doi.org/10.1038/s41586-025-08704-w — complementar: A Modular Quantum Network Architecture for Integrating Network Scheduling with Local Program Execution. https://arxiv.org/abs/2503.12582

R21. MAIN, D. et al. Distributed quantum computing across an optical network link. Nature, 2025. https://doi.org/10.1038/s41586-024-08404-x

R22. PAGE, D. N.; WOOTTERS, W. K. Evolution without evolution: Dynamics described by stationary observables. Physical Review D, 27, 2885, 1983. https://doi.org/10.1103/PhysRevD.27.2885

R23. HÖHN, P. A.; SMITH, A. R. H.; LOCK, M. P. E. Trinity of relational quantum dynamics. Physical Review D, 104, 066001, 2021. https://doi.org/10.1103/PhysRevD.104.066001

R24. GOOGLE QUANTUM AI AND COLLABORATORS. Quantum error correction below the surface code threshold. Nature, 638, 920–926, 2025. https://doi.org/10.1038/s41586-024-08449-y

R25. Reinforcement learning control of quantum error correction. Nature, 2026. https://doi.org/10.1038/s41586-026-10759-2

R26. A fault-tolerant neutral-atom architecture for universal quantum computation. Nature, 649, 39–46, 2026. https://doi.org/10.1038/s41586-025-09848-5

R27. A 98-qubit trapped-ion quantum computer with all-to-all connectivity. Nature, 2026. https://doi.org/10.1038/s41586-026-10676-4

R28. Error correction of a logical qubit encoded in a single atomic ion. Nature Physics, 22, 1446–1452, 2026. https://doi.org/10.1038/s41567-026-03315-2

R29. A digitally controlled silicon quantum processing unit. Nature, 2026. https://doi.org/10.1038/s41586-026-10754-7

R30. Simultaneous high-fidelity single-qubit gates in a spin qubit array. Nature Physics, 2026. https://doi.org/10.1038/s41567-026-03466-2

R31. A manufacturable platform for photonic quantum computing. Nature, 641, 876–883, 2025. https://doi.org/10.1038/s41586-025-08820-7

R32. Scaling and networking a modular photonic quantum computer. Nature, 638, 912–919, 2025. https://doi.org/10.1038/s41586-024-08406-9

R33. ROY, S.; WETHERBEE, O. C.; FATEMI, V. Error semitransparent universal control of a bosonic logical qubit. Nature Communications, 17, 11441, 2026. https://doi.org/10.1038/s41467-026-78317-y

R34. Quantum error correction of qudits beyond break-even. Nature, 2025. https://doi.org/10.1038/s41586-025-08899-y

R35. Demonstration of low-overhead quantum error correction codes. Nature Physics, 22, 308–314, 2026. https://doi.org/10.1038/s41567-025-03157-4

R36. MICROSOFT AZURE QUANTUM. Interferometric single-shot parity measurement in InAs–Al hybrid devices. Nature, 638, 651–655, 2025. https://doi.org/10.1038/s41586-024-08445-2

R37. Quantum error correction well below the color code threshold. Preprint, October 2026. https://arxiv.org/abs/2610.24077

R38. GOVINDANKUTTY, A. A study of qubit modalities in contemporary quantum computing. Review, 2026. https://doi.org/10.1007/s44464-026-00033-9

R39. BENNETT, C. H. et al. Teleporting an unknown quantum state via dual classical and Einstein-Podolsky-Rosen channels. Physical Review Letters, 70, 1895, 1993. https://doi.org/10.1103/PhysRevLett.70.1895

R40. MODEL CONTEXT PROTOCOL. Official Rust SDK and documentation. https://github.com/modelcontextprotocol/rust-sdk ; https://modelcontextprotocol.io/

R41. MUNICH QUANTUM TOOLKIT. MQT Bench. https://github.com/munich-quantum-toolkit/bench

R42. MUNICH QUANTUM TOOLKIT. QCEC. https://github.com/munich-quantum-toolkit/qcec — método ZX: https://doi.org/10.1109/JETCAS.2022.3202204

R43. QUANTUMLIB. Stim. https://github.com/quantumlib/Stim/wiki

R44. TOSI, G. et al. Silicon quantum processor with robust long-distance qubit couplings. Nature Communications, 8, 450, 2017. https://doi.org/10.1038/s41467-017-00378-x

R45. MANETSCH, H. J. et al. A tweezer array with 6,100 highly coherent atomic qubits. Nature, 647, 60–67, 2025. https://doi.org/10.1038/s41586-025-09641-4

R46. HOLMAN, A. et al. Trapping of single atoms in metasurface optical tweezer arrays. Nature, 649, 859–865, 2026. https://doi.org/10.1038/s41586-025-09961-5

R47. Heralded high-dimensional photon–photon quantum gate. Nature Photonics, 20, 460–467, 2026. https://doi.org/10.1038/s41566-026-01846-x

R48. TAN, D. B.; BLUVSTEIN, D.; LUKIN, M. D.; CONG, J. Compiling Quantum Circuits for Dynamically Field-Programmable Neutral Atoms Array Processors. Quantum, 8, 1281, 2024. https://doi.org/10.22331/q-2024-03-14-1281

R49. TAN, D. B.; LIN, W.-H.; CONG, J. Compilation for Dynamically Field-Programmable Qubit Arrays with Efficient and Provably Near-Optimal Scheduling. 2024. https://arxiv.org/abs/2405.15095

R50. TAN, B.; CONG, J. Optimal layout synthesis for quantum computing. ICCAD, 2020. https://doi.org/10.1145/3400302.3415620

R51. QUANTINUUM. Guppy. https://docs.quantinuum.com/guppy/ — accessed on December 9, 2026.

R52. QUANTINUUM. HUGR Documentation. https://quantinuum.github.io/hugr/ — accessed on December 9, 2026.

R53. IBM. Qiskit transpiler documentation: Target. https://quantum.cloud.ibm.com/docs/en/api/qiskit/transpiler — accessed on December 9, 2026.

R54. SIVARAJAH, S.; DILKES, S.; COWTAN, A.; SIMMONS, W.; EDGINGTON, A.; DUNCAN, R. t|ket⟩: a retargetable compiler for NISQ devices. Quantum Science and Technology, 6, 014003, 2021 (online 2020). https://doi.org/10.1088/2058-9565/ab8e92

R55. QUERA COMPUTING. Bloqade and Bloqade Lanes. https://www.bloqade.quera.com/docs/ ; https://github.com/QuEraComputing/bloqade-lanes — accessed on December 9, 2026; Lanes under development.

R56. Exploiting the Extended Neighborhood of Hexagonal Qubit Architecture for Mapping Quantum Circuits. 2024. https://doi.org/10.1145/3688391 — referência para construção remote-CNOT.

R57. RUNDGREN, A.; JORDAN, B.; ERDTMAN, S. JSON Canonicalization Scheme (JCS). RFC 8785, 2020. https://www.rfc-editor.org/rfc/rfc8785.html

R58. MODEL CONTEXT PROTOCOL. Announcement of revision 2026-07-28. https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/blog/content/posts/2026-07-28-spec-ga/index.md — accessed on December 9, 2026.

R59. HEIM, B. et al. Quantum programming languages. Nature Reviews Physics, 2, 709–722, 2020. https://doi.org/10.1038/s42254-020-00245-7

R60. TEZAK, N.; NIEDERBERGER, A.; PAVLICHIN, D. S.; SARMA, G.; MABUCHI, H. Specification of photonic circuits using quantum hardware description language. Philosophical Transactions of the Royal Society A, 370, 2012. https://doi.org/10.1098/rsta.2011.0526 — preprint arXiv:1111.3081.

R61. YUAN, C.; McNALLY, C.; CARBIN, M. Twist: Sound Reasoning for Purity and Entanglement in Quantum Programs. Proceedings of the ACM on Programming Languages, 6 (POPL), article 30, 2022. https://doi.org/10.1145/3498691

R62. VOICHICK, F.; LI, L.; RAND, R.; HICKS, M. Qunity: A Unified Language for Quantum and Classical Computing. Proceedings of the ACM on Programming Languages, 7 (POPL), 921–951, 2023. https://doi.org/10.1145/3571225

---

**End of version 0.1 — editorial and technical revision 7.** Before academic submission: complete the metadata and the full reading of the sources (including authors still missing in some recent references, and bibliographic standardization), formalize the typing rules and the operational semantics (§6.2), include idling in the risk model (§7.2), define verification for larger instances (§7.4), stabilize and release the reference implementation, test interoperability with third-party tools and run pre-registered benchmarks. The reference implementation and its tests do not replace formal proof or comparative evaluation. The manuscript and the implementation are published in the project's public repository; no article has been submitted to a journal or conference.
