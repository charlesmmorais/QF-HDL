//! The Adaptive Synthesis Engine against manuscript §7.1–§7.4: strategy
//! tables, contracts, quality labels, and physical equivalence checked on
//! the simulator.

use qf_compile::oracle::Gf2Map;
use qf_compile::{
    Options, Policy, Quality, Routing, Status, Strategy, Synthesis, compile_deploy,
    route::bridge_sequence,
};
use qf_fabric::Fabric;
use qf_ir::{Circuit, Output};
use qf_sim::{Engine, RunConfig};
use qf_syntax::ast::Decl;
use qf_syntax::parse;

const BELL: &str = "module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}";

const TINY: &str = "fabric TinyLine {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, measure, reset };
}";

const ADAPTIVE: &str = "fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration configure = 300ns;
}";

const GHZ: &str = "module GHZ<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}";

fn profile(name: &str) -> String {
    let path = format!("{}/../../profiles/{name}.qfhdl", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path)
        .unwrap()
        .replace("qfhdl 0.1;", "")
}

fn compile_with(src_parts: &[&str], opts: &Options) -> Result<Synthesis, Vec<String>> {
    let src = format!("qfhdl 0.1;\n{}", src_parts.join("\n"));
    let p = parse(&src);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let (fabrics, fdiags) = Fabric::all_from_file(&p.file);
    assert!(fdiags.iter().all(|d| !d.is_error()), "{fdiags:?}");
    let deploy = p
        .file
        .decls
        .iter()
        .find_map(|d| match d {
            Decl::Deploy(d) => Some(d),
            _ => None,
        })
        .expect("a deploy");
    compile_deploy(&p.file, &src, deploy, &fabrics, opts)
        .map_err(|ds| ds.into_iter().map(|d| d.code).collect())
}

fn compile(parts: &[&str]) -> Synthesis {
    compile_with(parts, &Options::default()).expect("compiles")
}

fn only(routing: Routing, couplers: bool) -> Options {
    Options {
        policies: Some(vec![Policy { routing, couplers }]),
        ..Options::default()
    }
}

fn codes(s: &Synthesis) -> Vec<&str> {
    s.diagnostics.iter().map(|d| d.code.as_str()).collect()
}

/// Exact output distribution of a circuit.
fn distribution(c: &Circuit) -> Vec<(String, f64)> {
    let mut d = Engine::run(c, &RunConfig::default())
        .expect("runs")
        .exact
        .expect("exact")
        .outcomes;
    d.retain(|(_, p)| *p > 1e-12);
    d.sort_by(|a, b| a.0.cmp(&b.0));
    d
}

fn assert_same_distribution(logical: &Circuit, physical: &Circuit) {
    let (a, b) = (distribution(logical), distribution(physical));
    assert_eq!(a.len(), b.len(), "{a:?} vs {b:?}");
    for ((ka, pa), (kb, pb)) in a.iter().zip(&b) {
        assert_eq!(ka, kb);
        assert!((pa - pb).abs() < 1e-9, "{ka}: {pa} vs {pb}");
    }
}

fn logical(parts: &[&str], module: &str, args: &[u64]) -> Circuit {
    let src = format!("qfhdl 0.1;\n{}", parts.join("\n"));
    qf_semantics::elaborate(&parse(&src).file, module, args)
        .unwrap()
        .circuit
}

// ── §7.1 strategy tables ────────────────────────────────────────────────────

const BELL_02: &str = "deploy Bell on TinyLine { place ctrl at 0; place target at 2; prefer minimize two_qubit_gates; }";
const BELL_03: &str = "deploy Bell on AdaptiveLine { place ctrl at 0; place target at 3; prefer minimize two_qubit_gates; }";

#[test]
fn tinyline_table() {
    for (routing, cx) in [
        (Routing::SwapFree, 4),
        (Routing::SwapRestored, 7),
        (Routing::Bridge, 4),
        (Routing::CleanTransfer, 3),
    ] {
        let s = compile_with(&[BELL, TINY, BELL_02], &only(routing, false)).unwrap();
        let plan = s.plan.as_ref().expect("plan");
        assert_eq!(plan.candidate.metrics.two_qubit_gates, cx, "{routing:?}");
        assert_eq!(plan.initial_map["a"], 0);
        assert_eq!(plan.initial_map["b"], 2);
        assert_eq!(
            plan.candidate.metrics.preserve_layout,
            !routing.free_layout(),
            "{routing:?}"
        );
    }
}

#[test]
fn adaptive_line_table() {
    for (routing, couplers, cx) in [
        (Routing::SwapFree, false, 7),
        (Routing::SwapRestored, false, 13),
        (Routing::Bridge, false, 8),
        (Routing::CleanTransfer, false, 5),
        (Routing::Bridge, true, 1),
    ] {
        let s = compile_with(&[BELL, ADAPTIVE, BELL_03], &only(routing, couplers)).unwrap();
        let m = &s.plan.as_ref().expect("plan").candidate.metrics;
        assert_eq!(m.two_qubit_gates, cx, "{routing:?} couplers={couplers}");
        assert_eq!(m.configures, u32::from(couplers));
    }
}

#[test]
fn manuscript_contract_on_adaptive_line() {
    let deploy = "deploy Bell on AdaptiveLine {
        place ctrl at 0;
        place target at 3;
        require qubits <= 4;
        require latency <= 2us;
        prefer minimize two_qubit_gates;
        prefer minimize latency;
    }";
    let s = compile(&[BELL, ADAPTIVE, deploy]);
    let plan = s.plan.as_ref().unwrap();
    assert_eq!(plan.candidate.status, Status::Accepted);
    assert!(
        plan.strategies
            .iter()
            .any(|u| u.strategy == Strategy::Coupler)
    );
    // h 50 ns → configure 300 ns → cx 100 ns → measure 800 ns (in parallel).
    assert_eq!(plan.candidate.metrics.latency, Some(1_250_000));
    assert!(
        matches!(s.quality, Quality::Optimal { .. }),
        "{:?}",
        s.quality
    );
    assert!(
        s.pareto.len() >= 2,
        "coupler and clean-transfer trade gates for latency"
    );
    assert!(s.exploration.exhaustive);
}

#[test]
fn bridge_is_correct_for_any_distance() {
    for d in 1..=7usize {
        let path: Vec<u32> = (0..=d as u32).collect();
        let seq: Vec<(usize, usize)> = bridge_sequence(&path)
            .iter()
            .map(|(c, t)| (*c as usize, *t as usize))
            .collect();
        assert_eq!(seq.len(), if d == 1 { 1 } else { 4 * (d - 1) });
        assert_eq!(
            Gf2Map::identity(d + 1).apply(&seq),
            Gf2Map::of_cx(d + 1, 0, d),
            "d = {d}"
        );
    }
}

#[test]
fn free_placement_is_optimal_against_the_bound() {
    let s = compile(&[
        BELL,
        TINY,
        "deploy Bell on TinyLine { require qubits <= 3; prefer minimize two_qubit_gates; }",
    ]);
    let m = &s.plan.as_ref().unwrap().candidate.metrics;
    assert_eq!((m.two_qubit_gates, m.swaps, m.qubits), (1, Some(0), 2));
    assert!(matches!(s.quality, Quality::Optimal { value, .. } if value == 1.0));
}

#[test]
fn preserve_layout_selects_restoring_strategies() {
    let s = compile(&[
        BELL,
        TINY,
        "deploy Bell on TinyLine { place ctrl at 0; place target at 2; require preserve_layout; prefer minimize two_qubit_gates; }",
    ]);
    let plan = s.plan.unwrap();
    assert!(plan.candidate.metrics.preserve_layout);
    assert_eq!(
        plan.candidate.metrics.two_qubit_gates, 4,
        "bridge beats restored SWAP (7)"
    );
    assert_eq!(plan.initial_map, plan.final_map);
}

// ── contracts and diagnostics ───────────────────────────────────────────────

#[test]
fn provable_violation_is_e4001() {
    let s = compile(&[
        BELL,
        TINY,
        "deploy Bell on TinyLine { require qubits <= 1; }",
    ]);
    assert!(s.plan.is_none());
    assert!(codes(&s).contains(&"E4001"));
    assert!(matches!(s.quality, Quality::ProvenInfeasible { .. }));
}

#[test]
fn unmet_constraint_in_explored_space_is_e4006_not_a_proof() {
    let s = compile(&[
        BELL,
        TINY,
        "deploy Bell on TinyLine { place ctrl at 0; place target at 2; require two_qubit_gates <= 2; }",
    ]);
    assert!(s.plan.is_none());
    assert!(codes(&s).contains(&"E4006"));
    assert!(matches!(s.quality, Quality::NoPlanFound { .. }));
}

#[test]
fn e4006_points_at_the_violated_constraint_not_the_first_one() {
    let parts = [
        BELL,
        ADAPTIVE,
        "deploy Bell on AdaptiveLine { place ctrl at 0; place target at 3; \
         require qubits <= 4; require latency <= 500ns; }",
    ];
    let src = format!("qfhdl 0.1;\n{}", parts.join("\n"));
    let s = compile(&parts);
    let d = s
        .diagnostics
        .iter()
        .find(|d| d.code == "E4006")
        .expect("E4006");
    let marked: Vec<(&str, bool)> = d
        .labels
        .iter()
        .map(|l| (&src[l.span.range()], l.primary))
        .collect();
    assert_eq!(marked, [("require latency <= 500ns;", true)]);
}

#[test]
fn missing_durations_make_latency_inconclusive() {
    let s = compile(&[
        BELL,
        TINY,
        "deploy Bell on TinyLine { require latency <= 2us; }",
    ]);
    assert!(codes(&s).contains(&"W4002"));
    assert!(matches!(s.quality, Quality::Inconclusive { .. }));
    assert_eq!(s.plan.unwrap().candidate.status, Status::Inconclusive);
}

#[test]
fn contract_errors() {
    let cases = [
        (
            "deploy Bell on TinyLine { prefer minimize speed; }",
            "E4004",
        ),
        (
            "deploy Bell on TinyLine { prefer minimize preserve_layout; }",
            "E4004",
        ),
        (
            "deploy Bell on TinyLine { require fidelity >= 0.9; }",
            "E4004",
        ),
        ("deploy Bell on TinyLine { place nope at 0; }", "E4003"),
        ("deploy Bell on TinyLine { place ctrl at 7; }", "E4003"),
        (
            "deploy Bell on TinyLine { place ctrl at 1; place target at 1; }",
            "E4003",
        ),
        ("deploy Bell on Nowhere { }", "E4005"),
    ];
    for (deploy, code) in cases {
        let err = compile_with(&[BELL, TINY, deploy], &Options::default()).expect_err(deploy);
        assert!(err.contains(&code.to_owned()), "{deploy}: {err:?}");
    }
}

#[test]
fn unrealizable_gate_is_e2001() {
    let fabric = "fabric NoCx { sites 2; connect 0 <-> 1; native { h, measure }; }";
    let s = compile(&[BELL, fabric, "deploy Bell on NoCx { }"]);
    assert!(s.plan.is_none());
    assert!(codes(&s).contains(&"E2001"));
}

#[test]
fn array_ports_are_placed_by_element() {
    let s = compile(&[
        GHZ,
        TINY,
        "deploy GHZ<3> on TinyLine { place data[2] at 2; require qubits <= 3; }",
    ]);
    let plan = s.plan.unwrap();
    assert_eq!(plan.initial_map["q[2]"], 2);
    let err = compile_with(
        &[GHZ, TINY, "deploy GHZ<3> on TinyLine { place data at 2; }"],
        &Options::default(),
    )
    .unwrap_err();
    assert_eq!(err, vec!["E4003"]);
}

// ── physical equivalence on the simulator ───────────────────────────────────

#[test]
fn every_policy_preserves_the_bell_distribution() {
    let l = logical(&[BELL], "Bell", &[]);
    for policy in Policy::all_for(&compile_fabric(ADAPTIVE)) {
        let opts = Options {
            policies: Some(vec![policy]),
            ..Options::default()
        };
        let s = compile_with(&[BELL, ADAPTIVE, BELL_03], &opts).unwrap();
        assert_same_distribution(&l, &s.plan.unwrap().circuit);
    }
}

#[test]
fn ghz_on_every_profile_matches_logical_distribution() {
    let l = logical(&[GHZ], "GHZ", &[3]);
    for (name, fabric) in [
        ("TinyLine", "tiny-line"),
        ("AdaptiveLine", "adaptive-line"),
        ("IdealLine3", "ideal-line3"),
        ("Grid3x3", "grid-3x3"),
        ("HeavyHexMini", "heavy-hex-mini"),
    ] {
        let src = profile(fabric);
        let deploy = format!("deploy GHZ<3> on {name} {{ prefer minimize two_qubit_gates; }}");
        let s = compile(&[GHZ, &src, &deploy]);
        let plan = s
            .plan
            .unwrap_or_else(|| panic!("{name}: {:?}", s.diagnostics));
        assert_same_distribution(&l, &plan.circuit);
    }
}

#[test]
fn conditional_gates_are_routed_with_restoring_strategies() {
    let module = "module Cond() -> bit[2] {
        qubit a @port(pa), b @port(pb), c @port(pc);
        h a; h b;
        let m = measure a;
        if m == 1 { cx b, c; }
        let r = measure [b, c];
        discard a; discard b; discard c;
        return r;
    }";
    let l = logical(&[module], "Cond", &[]);
    for routing in Routing::ALL {
        let s = compile_with(
            &[
                module,
                TINY,
                "deploy Cond on TinyLine { place pb at 0; place pa at 1; place pc at 2; }",
            ],
            &only(routing, false),
        )
        .unwrap();
        let plan = s.plan.unwrap();
        assert!(
            plan.strategies
                .iter()
                .any(|u| u.strategy == Strategy::Bridge),
            "{routing:?}"
        );
        assert_same_distribution(&l, &plan.circuit);
    }
}

#[test]
fn reset_is_emulated_when_not_native() {
    let module =
        "module R() -> bit { qubit q; h q; reset q; let r = measure q; discard q; return r; }";
    let fabric = "fabric NoReset { sites 1; native { h, x, measure }; }";
    let s = compile(&[module, fabric, "deploy R on NoReset { }"]);
    let plan = s.plan.unwrap();
    assert!(plan.circuit.is_dynamic());
    assert_eq!(distribution(&plan.circuit), vec![("0".to_owned(), 1.0)]);
}

#[test]
fn schedules_never_overlap_on_a_site() {
    let s = compile(&[
        GHZ,
        &profile("grid-3x3"),
        "deploy GHZ<3> on Grid3x3 { place data[0] at 0; place data[2] at 8; }",
    ]);
    let plan = s.plan.unwrap();
    assert!(!plan.schedule.unit);
    let slots: Vec<_> = plan
        .schedule
        .slots
        .iter()
        .filter(|s| !s.conditional)
        .collect();
    for (i, a) in slots.iter().enumerate() {
        for b in &slots[i + 1..] {
            if a.sites.iter().any(|x| b.sites.contains(x)) {
                assert!(a.end <= b.start || b.end <= a.start, "{a:?} overlaps {b:?}");
            }
        }
    }
    assert_eq!(
        plan.schedule.makespan,
        plan.candidate.metrics.latency.unwrap()
    );
}

#[test]
fn outputs_and_ports_survive_routing() {
    let s = compile(&[BELL, TINY, BELL_02]);
    let plan = s.plan.unwrap();
    assert_eq!(plan.circuit.output, Output::Bits(vec![0, 1]));
    assert_eq!(plan.circuit.qubits[0].port.as_deref(), Some("ctrl"));
    let json = serde_json::to_value(&plan).unwrap();
    assert!(
        json["schedule"]["slots"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
}

fn compile_fabric(src: &str) -> Fabric {
    let p = parse(&format!("qfhdl 0.1;\n{src}"));
    Fabric::all_from_file(&p.file).0.remove(0)
}
