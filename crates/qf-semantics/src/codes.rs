//! Catalog of diagnostic codes (manuscript §6.2, extended in revision 4).
//!
//! The catalog is data: the CLI (`qf explain <code>`), the MCP `qf_spec` tool,
//! the LSP and the documentation all render it.

use serde::Serialize;

/// One catalog entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CodeInfo {
    pub code: &'static str,
    pub title: &'static str,
    /// Manuscript section and whether the code is original (rev. 3) or rev. 4.
    pub origin: &'static str,
    pub explanation: &'static str,
}

macro_rules! catalog {
    ($($code:literal, $origin:literal, $title:literal, $expl:literal;)*) => {
        /// All codes, in order.
        pub const CATALOG: &[CodeInfo] = &[
            $(CodeInfo { code: $code, title: $title, origin: $origin, explanation: $expl }),*
        ];
    };
}

catalog! {
    "E0001", "§11 (rev. 4)", "syntax error",
        "The source does not match the core grammar of §11. The message names the expected token.";
    "E0002", "§11 (rev. 4)", "unterminated block comment",
        "A `/*` comment is never closed with `*/`.";
    "E0003", "§11 (rev. 4)", "invalid number",
        "A numeric literal has an invalid suffix (only ns, us, ms and s are time units) or is out of range.";
    "E0004", "§11 (rev. 4)", "unexpected character",
        "A character outside the lexical grammar. Identifiers are ASCII; other text is allowed only in comments.";
    "E0005", "§11 (rev. 4)", "version declaration",
        "Complete files begin with exactly one `qfhdl 0.1;` declaration.";
    "E1001", "§6.2", "incompatible uses of a linear qubit reference",
        "A qubit was used after its capability ended (discard, transfer with `in`, or return), or consumed twice. Qubit references are linear: they cannot be duplicated or used after transfer. After `let r = M(q);` with `in` parameter, `q` is consumed even when `M` returns that same qubit: only `r` names it.";
    "E1002", "§6.2", "aliased operands",
        "The same qubit appears more than once in one operation, e.g. `cx q, q`. Control and target must be distinct.";
    "E1003", "§6.2", "adjoint of a non-unitary operation",
        "`adjoint` applies only to `unitary` blocks. Measurement, reset, loss and discard are not invertible in general.";
    "E1004", "§6.2", "branches leave different resources",
        "Mutually exclusive branches must end with compatible ownership: a qubit discarded in one branch must also end in the other.";
    "E1005", "§6.2 (rev. 4)", "qubit never released",
        "A qubit reaches the end of its scope alive without `discard` or `return`. Ancillas must be closed explicitly; dropping them silently could affect the joint state. The same holds for a qubit returned by a call: bind it with `let` and release it, never drop it with a bare call statement.";
    "E1006", "§5.5 (rev. 4)", "overlapping resources in `parallel`",
        "Statements inside `parallel { … }` must act on pairwise distinct qubits.";
    "E1007", "§11 (rev. 4)", "recursive call",
        "Module and unitary calls are inlined during elaboration; recursion has no finite elaboration.";
    "E1008", "§11 (rev. 4)", "index out of bounds",
        "An index elaborated to a value outside the declared size.";
    "E1009", "§11 (rev. 4)", "undefined name",
        "The name is not declared in scope.";
    "E1010", "§11 (rev. 4)", "constant expression required",
        "Sizes, indices, loop bounds and gate parameters must be elaborated statically to constants.";
    "E1011", "§11 (rev. 4)", "invalid `return`",
        "`return` must be the last statement of a module body and match the declared result type; modules without a result type do not return.";
    "E1012", "§11 (rev. 4)", "missing `return`",
        "A module with a result type must end with `return`.";
    "E1013", "§11 (rev. 4)", "duplicate declaration",
        "A name or port label is declared twice in the same scope.";
    "E1014", "§11 (rev. 4)", "type mismatch",
        "An expression or operand has a type incompatible with its use.";
    "E1015", "§11 (rev. 4)", "wrong number of operands or parameters",
        "Gate and call arity is checked semantically, not by the grammar, including the generic arguments of a call: a generic module is instantiated explicitly, `Ghz<3>(q)`.";
    "E1016", "§11 (rev. 4)", "unsupported language version",
        "The core language version is 0.1.";
    "E1017", "§7.2 (rev. 4)", "duplicate port label",
        "Port labels exported with `@port(label)` must be unique per module.";
    "E1018", "§11 (rev. 4, narrowed in rev. 6)", "classical parameter outside the core",
        "A classical (`bit`, `uint` or `bool`) parameter has no source of values: a top-level module has no caller to supply it (use a generic `const` parameter instead), and `unitary` blocks take only qubits (user-defined parameterized gates are outside the core). Since revision 6, calls to generic modules and to modules with a result are part of the core: `Ghz<3>(q);` and `let r = Teleport(q);`.";
    "E1019", "§6.2", "effect not allowed in `unitary`",
        "A `unitary` block admits only effect U: no allocation, measurement, discard/reset, classical control, communication, reconfiguration or observation.";
    "E1020", "§11 (rev. 7)", "elaboration limit exceeded",
        "Elaboration unrolls `for` loops and inlines calls; it stops after 1048576 steps (statements, loop iterations and operations emitted), so that a short source cannot exhaust time or memory in the checker, the language server or the MCP server. Reduce loop ranges or register sizes, or split the computation.";
    "E2001", "§6.2", "interaction without viable realization",
        "The fabric offers no realization for this operation (gate not native and not decomposable, or sites not connected).";
    "E2002", "§6.2", "coupler does not exist",
        "A reconfiguration refers to a coupler that the fabric does not declare.";
    "E2003", "§7.1 (rev. 4)", "invalid fabric declaration",
        "Site indices out of range, self-loops, duplicate edges, non-positive site count, or invalid duration/error values.";
    "W2004", "§7.1 (rev. 4)", "duplicate capability",
        "A capability is listed more than once in `native { … }`.";
    "W2005", "§7.1 (rev. 4)", "value for a non-native capability",
        "A `duration` or `error` refers to a capability the fabric does not offer; the value is never used.";
    "W2006", "§7.1 (rev. 4)", "untimed reconfiguration",
        "The fabric has switchable couplers and durations but no `duration configure`; plans that reconfigure cannot be timed.";
    "E3001", "§6.2", "amplitude inspection on a physical device",
        "Reading amplitudes (effect O) is available only in simulators.";
    "E3002", "§6.2", "type not supported by the backend",
        "The backend rejects the type instead of converting it silently.";
    "E4001", "§6.2", "hard constraint violated",
        "The candidate plan provably violates a `require` constraint of the Synthesis Contract.";
    "W4002", "§6.2", "hard constraint not verifiable",
        "A `require` constraint cannot be checked (missing data or pending proof). The result is inconclusive and is not accepted as a verified plan.";
    "E4003", "§6.2", "invalid placement",
        "`place` names an unknown port label, an invalid index, a site outside the fabric, or two labels on the same site.";
    "E4004", "§7.2 (rev. 4)", "unknown contract metric",
        "`require`/`prefer` refer to a metric the compiler does not define.";
    "E4005", "§7.2 (rev. 4)", "deploy target not found",
        "`deploy` names a module or fabric that is not declared, or generic arguments do not match.";
    "E4006", "§7.2 (rev. 4)", "no plan found",
        "No candidate in the explored search space satisfies the hard constraints. A heuristic search does not prove infeasibility; the message states what was explored.";
}

/// Look up a code.
pub fn lookup(code: &str) -> Option<&'static CodeInfo> {
    CATALOG.iter().find(|c| c.code.eq_ignore_ascii_case(code))
}

#[cfg(test)]
mod tests {
    #[test]
    fn codes_are_unique_and_sorted() {
        let codes: Vec<&str> = super::CATALOG.iter().map(|c| c.code).collect();
        let mut sorted = codes.clone();
        sorted.sort_by_key(|c| (&c[1..], c.starts_with('W')));
        sorted.dedup();
        assert_eq!(codes.len(), sorted.len());
        assert!(super::lookup("e1001").is_some());
    }
}
