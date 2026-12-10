//! Fabric validation, topology and layout on the manuscript fabrics and the
//! shipped profiles.

use qf_fabric::{ActiveSet, Edge, EdgeFilter, Fabric, LayoutKind};
use qf_syntax::parse;

fn fabric(src: &str) -> Result<Fabric, Vec<String>> {
    let p = parse(&format!("qfhdl 0.1;\n{src}"));
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let (mut fs, diags) = Fabric::all_from_file(&p.file);
    if diags.iter().any(|d| d.is_error()) {
        return Err(diags.into_iter().map(|d| d.code).collect());
    }
    Ok(fs.remove(0))
}

fn profile(name: &str) -> Fabric {
    let path = format!("{}/../../profiles/{name}.qfhdl", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).unwrap();
    let p = parse(&src);
    let (mut fs, diags) = Fabric::all_from_file(&p.file);
    assert!(diags.iter().all(|d| !d.is_error()), "{name}: {diags:?}");
    fs.remove(0)
}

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

#[test]
fn adaptive_line_matches_manuscript() {
    let f = fabric(ADAPTIVE).unwrap();
    assert_eq!(f.sites, 4);
    assert_eq!(f.edges.len(), 3);
    assert_eq!(f.couplers.len(), 1);
    assert!(!f.couplers[0].initially_on);
    assert_eq!(f.duration("cx"), Some(100_000));
    assert_eq!(f.duration("configure"), Some(300_000));
    assert!(f.supports("measure") && !f.supports("cz"));

    let off = f.initial_active();
    assert!(!f.adjacent(0, 3, &off));
    assert_eq!(f.distances_from(0, EdgeFilter::Active(&off))[3], 3);
    assert_eq!(f.distances_from(0, EdgeFilter::All)[3], 1);
    let mut on = off.clone();
    on.set(Edge::new(3, 0), true);
    assert!(f.adjacent(3, 0, &on));
}

#[test]
fn shortest_paths_are_deterministic_and_respect_blocked_sites() {
    let f = profile("grid-3x3");
    let none = ActiveSet::default();
    let r = f
        .shortest_path(0, 8, EdgeFilter::Active(&none), |_| true)
        .unwrap();
    assert_eq!(r.hops(), 4);
    assert_eq!(r.sites, vec![0, 1, 2, 5, 8]);
    let r = f
        .shortest_path(0, 8, EdgeFilter::Active(&none), |s| s != 1)
        .unwrap();
    assert_eq!(r.sites, vec![0, 3, 4, 5, 8]);
    let r = f.shortest_path(0, 8, EdgeFilter::All, |_| true).unwrap();
    assert_eq!(r.sites, vec![0, 4, 8]);
    assert_eq!(r.interior(), &[4]);
}

#[test]
fn every_profile_is_valid_connected_and_laid_out() {
    for name in [
        "tiny-line",
        "adaptive-line",
        "ideal-line3",
        "grid-3x3",
        "heavy-hex-mini",
    ] {
        let f = profile(name);
        assert!(f.is_connected(), "{name}");
        let l = f.layout();
        assert_eq!(l.points.len(), f.sites as usize);
        // Neighbours are drawn at roughly unit distance.
        for e in &f.edges {
            let (p, q) = (l.points[e.a as usize], l.points[e.b as usize]);
            let d = ((p.x - q.x).powi(2) + (p.y - q.y).powi(2)).sqrt();
            assert!((0.5..1.6).contains(&d), "{name}: edge {e} drawn at {d}");
        }
    }
    assert_eq!(profile("tiny-line").layout().kind, LayoutKind::Line);
    assert_eq!(profile("adaptive-line").layout().kind, LayoutKind::Line);
    assert_eq!(
        profile("grid-3x3").layout().kind,
        LayoutKind::Grid { rows: 3, cols: 3 }
    );
    assert_eq!(profile("heavy-hex-mini").layout().kind, LayoutKind::Stress);
}

#[test]
fn layout_is_deterministic() {
    let f = profile("heavy-hex-mini");
    assert_eq!(f.layout(), f.layout());
}

#[test]
fn invalid_declarations_report_e2003() {
    for src in [
        "fabric F { connect 0 <-> 1; }",
        "fabric F { sites 0; }",
        "fabric F { sites 2; sites 3; }",
        "fabric F { sites 2; connect 0 <-> 2; }",
        "fabric F { sites 2; connect 1 <-> 1; }",
        "fabric F { sites 2; connect 0 <-> 1; switchable 1 <-> 0 initially on; }",
        "fabric F { sites 2; native { h, ccx }; }",
        "fabric F { sites 2; native { h }; duration foo = 1ns; }",
        "fabric F { sites 2; native { h }; duration h = 1ns; duration h = 2ns; }",
        "fabric F { sites 2; native { h }; error h = 1.0; }",
    ] {
        let codes = fabric(src).expect_err(src);
        assert!(codes.iter().all(|c| c == "E2003"), "{src}: {codes:?}");
    }
}

#[test]
fn warnings_flag_unused_and_untimed_values() {
    let p = parse(
        "qfhdl 0.1; fabric F { sites 2; switchable 0 <-> 1 initially off; native { h }; duration cx = 1ns; }",
    );
    let (fs, diags) = Fabric::all_from_file(&p.file);
    assert_eq!(fs.len(), 1);
    let codes: Vec<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.contains(&"W2005"), "{codes:?}");
    assert!(codes.contains(&"W2006"), "{codes:?}");
}

#[test]
fn serializes_with_stable_shape() {
    let f = fabric(ADAPTIVE).unwrap();
    let v = serde_json::to_value(&f).unwrap();
    assert_eq!(v["sites"], 4);
    assert_eq!(v["couplers"][0]["edge"]["a"], 0);
    assert_eq!(v["couplers"][0]["edge"]["b"], 3);
    assert_eq!(v["durations"]["configure"], 300_000);
    let back: Fabric = serde_json::from_value(v).unwrap();
    assert_eq!(back.edges, f.edges);
}
