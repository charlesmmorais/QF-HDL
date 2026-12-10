//! Human-readable output. Results go to stdout, diagnostics to stderr.

use std::path::Path;

use qf_api::{CheckReport, Document, InteropReport, OracleReport, ReproduceReport, RunResult};
use serde_json::Value;

/// ANSI styling, disabled for pipes, `NO_COLOR` and `--color never`.
pub struct Paint {
    pub on: bool,
}

impl Paint {
    fn wrap(&self, code: &str, s: &str) -> String {
        if self.on {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_owned()
        }
    }
    pub fn bold(&self, s: &str) -> String {
        self.wrap("1", s)
    }
    pub fn dim(&self, s: &str) -> String {
        self.wrap("2", s)
    }
    pub fn red(&self, s: &str) -> String {
        self.wrap("1;31", s)
    }
    pub fn green(&self, s: &str) -> String {
        self.wrap("1;32", s)
    }
    pub fn yellow(&self, s: &str) -> String {
        self.wrap("1;33", s)
    }
    pub fn cyan(&self, s: &str) -> String {
        self.wrap("36", s)
    }
}

/// Picoseconds in the largest unit that keeps a leading digit.
pub fn time(ps: u64) -> String {
    let (v, unit) = match ps {
        0..1_000 => return format!("{ps} ps"),
        1_000..1_000_000 => (ps as f64 / 1e3, "ns"),
        1_000_000..1_000_000_000 => (ps as f64 / 1e6, "µs"),
        _ => (ps as f64 / 1e9, "ms"),
    };
    let s = format!("{v:.3}");
    format!("{} {unit}", s.trim_end_matches('0').trim_end_matches('.'))
}

pub fn check_summary(p: &Paint, r: &CheckReport) {
    let status = if r.ok { p.green("ok") } else { p.red("failed") };
    println!(
        "{status}: {} error(s), {} warning(s); {} callable(s), {} fabric(s), {} deployment(s)",
        r.errors,
        r.warnings,
        r.callables.len(),
        r.fabrics.len(),
        r.deploys.len()
    );
}

pub fn run(p: &Paint, r: &RunResult) {
    let key = if r.key_bits.is_empty() {
        "(no bits)".to_owned()
    } else {
        r.key_bits.join(" ")
    };
    println!(
        "{} {key}  {}",
        p.bold("outcome"),
        p.dim(&format!("{} shots, seed {}", r.shots, r.seed))
    );
    let exact: Vec<(String, f64)> = r
        .exact
        .as_ref()
        .map(|e| e.outcomes.clone())
        .unwrap_or_default();
    let mut keys: Vec<&String> = r
        .counts
        .keys()
        .chain(exact.iter().map(|(k, _)| k))
        .collect();
    keys.sort();
    keys.dedup();
    for k in keys {
        let n = r.counts.get(k).copied().unwrap_or(0);
        let freq = if r.shots == 0 {
            0.0
        } else {
            n as f64 / r.shots as f64
        };
        let bar = "█".repeat((freq * 40.0).round() as usize);
        let ex = exact
            .iter()
            .find(|(e, _)| e == k)
            .map(|(_, q)| format!("exact {q:.6}"))
            .unwrap_or_default();
        println!("  {}  {:>7}  {:<40}  {}", p.cyan(k), n, bar, p.dim(&ex));
    }
    for n in &r.notes {
        println!("{} {n}", p.dim("note:"));
    }
}

fn metric_line(m: &Value) -> String {
    let mut parts = vec![
        format!("qubits {}", m["qubits"]),
        format!("two-qubit gates {}", m["two_qubit_gates"]),
        format!("depth {}", m["depth"]),
    ];
    if let Some(l) = m["latency"].as_u64() {
        parts.push(format!("latency {}", time(l)));
    }
    if let Some(r) = m["risk"].as_f64() {
        parts.push(format!("risk {r:.4}"));
    }
    for (k, label) in [("swaps", "swaps"), ("configures", "reconfigurations")] {
        if m[k].as_u64().is_some_and(|n| n > 0) {
            parts.push(format!("{label} {}", m[k]));
        }
    }
    parts.join(" · ")
}

/// A JSON number without a spurious `.0`.
fn number(v: &Value) -> String {
    match v.as_f64() {
        Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => format!("{}", x as i64),
        Some(x) => format!("{x}"),
        None => v.to_string(),
    }
}

fn plural(n: &Value, one: &str, many: &str) -> String {
    format!("{n} {}", if n.as_u64() == Some(1) { one } else { many })
}

fn quality(p: &Paint, q: &Value) -> String {
    match q["kind"].as_str().unwrap_or_default() {
        "optimal" => format!(
            "{} ({} = {}; {})",
            p.green("optimal"),
            q["metric"].as_str().unwrap_or_default(),
            number(&q["value"]),
            q["scope"].as_str().unwrap_or_default()
        ),
        "best_found" => format!(
            "{} — {}",
            p.yellow("best found, not proven optimal"),
            q["note"].as_str().unwrap_or_default()
        ),
        "inconclusive" => format!("{} — undecided: {}", p.yellow("inconclusive"), q["unknown"]),
        "proven_infeasible" => format!("{} — {}", p.red("proven infeasible"), q["reasons"]),
        "no_plan_found" => format!(
            "{} — {}",
            p.red("no plan found (not a proof)"),
            q["note"].as_str().unwrap_or_default()
        ),
        other => other.to_owned(),
    }
}

pub fn build(p: &Paint, doc: &Document, r: &Value, written: Option<&Path>) {
    let syn = &r["synthesis"];
    println!(
        "{}  {}",
        p.bold(r["deploy"].as_str().unwrap_or_default()),
        quality(p, &syn["quality"])
    );
    let plan = &syn["plan"];
    if plan.is_null() {
        println!("  no plan");
        return;
    }
    let cand = &plan["candidate"];
    let map: Vec<String> = plan["initial_map"]
        .as_object()
        .map(|m| m.iter().map(|(k, v)| format!("{k}→{v}")).collect())
        .unwrap_or_default();
    println!(
        "  policy      {}",
        cand["policy_label"].as_str().unwrap_or_default()
    );
    println!("  placement   {}", map.join("  "));
    println!("  metrics     {}", metric_line(&cand["metrics"]));
    if let Some(strats) = plan["strategies"].as_array().filter(|s| !s.is_empty()) {
        println!("  strategies");
        for s in strats {
            let line = s["span"]["start"]
                .as_u64()
                .map(|b| format!("line {}", doc.position(b as usize).line + 1))
                .unwrap_or_default();
            println!(
                "    {:<8} {:<15} {}",
                p.dim(&line),
                s["strategy"].as_str().unwrap_or_default(),
                s["detail"].as_str().unwrap_or_default()
            );
        }
    }
    if let Some(reqs) = cand["requirements"].as_array().filter(|r| !r.is_empty()) {
        let items: Vec<String> = reqs
            .iter()
            .map(|q| {
                let t = q["text"].as_str().unwrap_or_default();
                match q["truth"]["value"].as_str() {
                    Some("true") => format!("{} {t}", p.green("✔")),
                    Some("false") => format!("{} {t}", p.red("✘")),
                    _ => format!("{} {t}", p.yellow("?")),
                }
            })
            .collect();
        println!("  require     {}", items.join("   "));
    }
    let ex = &syn["exploration"];
    println!(
        "  explored    {} ({} × {}){}; Pareto set {}",
        plural(&ex["candidates"], "candidate", "candidates"),
        plural(&ex["placements"], "placement", "placements"),
        plural(&ex["policies"], "policy", "policies"),
        if ex["exhaustive"] == true {
            ", exhaustive"
        } else {
            ""
        },
        syn["pareto"].as_array().map_or(0, Vec::len)
    );
    let v = &r["verification"];
    if !v.is_null() {
        let verdict = v["verdict"].as_str().unwrap_or_default();
        let shown = match verdict {
            "verified" => p.green("verified"),
            "failed" => p.red("FAILED"),
            _ => p.yellow(verdict),
        };
        let checks = v["checks"].as_array().map_or(0, Vec::len);
        println!("  verifier    {shown} ({checks} independent checks)");
        for c in v["checks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["status"] != "pass")
        {
            println!(
                "    {} {}: {}",
                p.red("✘"),
                c["name"].as_str().unwrap_or_default(),
                c["detail"].as_str().unwrap_or_default()
            );
        }
    }
    match (written, r["qfc"]["hash"]["value"].as_str()) {
        (Some(path), Some(h)) => println!(
            "  wrote       {}  {}",
            path.display(),
            p.dim(&format!("sha-256 {}…", &h[..16]))
        ),
        (None, Some(_)) => {}
        _ => println!("  {}", p.dim("no QFC written: the plan was not verified")),
    }
}

pub fn integrity(p: &Paint, path: &Path, v: &Value) {
    println!("{} {} is intact", p.green("ok:"), path.display());
    println!(
        "  deploy      {}",
        v["deploy"]["id"].as_str().unwrap_or_default()
    );
    println!(
        "  built by    {} {}",
        v["tool"]["name"].as_str().unwrap_or_default(),
        v["tool"]["version"].as_str().unwrap_or_default()
    );
    println!(
        "  verifier    {}",
        v["verification"]["verdict"].as_str().unwrap_or_default()
    );
    println!(
        "  sha-256     {}",
        v["hash"]["value"].as_str().unwrap_or_default()
    );
}

pub fn reproduce(p: &Paint, r: &ReproduceReport) {
    if r.reproduced {
        println!(
            "{} byte-identical QFC regenerated from the source",
            p.green("reproduced:")
        );
    } else {
        println!("{} the regenerated QFC differs", p.red("not reproduced:"));
        if !r.source_matches {
            println!("  the source differs from the one recorded");
        }
        if !r.tool_matches {
            println!("  the tool version differs from the one recorded");
        }
        if !r.differences.is_empty() {
            println!("  sections that differ: {}", r.differences.join(", "));
        }
    }
    println!("  recorded    {}", r.recorded_hash);
    if let Some(h) = &r.regenerated_hash {
        println!("  regenerated {h}");
    }
}

pub fn oracle(p: &Paint, r: &OracleReport) {
    let layout = if r.restore_layout {
        "layout restored"
    } else {
        "output permutation allowed"
    };
    println!(
        "{} CX(q{} → q{}) on a {}-qubit line, {layout}",
        p.bold(&format!("min CX = {}", r.min_cx)),
        r.control,
        r.target,
        r.qubits
    );
    let seq: Vec<String> = r
        .sequence
        .iter()
        .map(|(c, t)| format!("cx {c},{t}"))
        .collect();
    println!("  sequence    {}", seq.join("; "));
    if let Some(perm) = &r.permutation {
        println!("  permutation {perm:?}");
    }
    println!(
        "  {}",
        p.dim(&format!(
            "{} ({} states explored)",
            r.method, r.states_explored
        ))
    );
}

pub fn interop_report(p: &Paint, r: &InteropReport) {
    let v = serde_json::to_value(r).unwrap_or(Value::Null);
    for e in v["entries"].as_array().into_iter().flatten() {
        let tag = if e["level"] == "loss" {
            p.yellow("loss:")
        } else {
            p.dim("info:")
        };
        let at = e["line"]
            .as_u64()
            .map(|l| format!("line {l}: "))
            .unwrap_or_default();
        eprintln!("{tag} {at}{}", e["message"].as_str().unwrap_or_default());
    }
}
