//! ASAP list scheduling with site, coupler and classical-bit dependencies,
//! and the plan metrics derived from it.
//!
//! Latency is conservative for classical control: an `if` starts when its
//! condition bits are available and every site either branch touches is free,
//! and lasts as long as its longer branch.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use qf_fabric::{CONFIGURE, Fabric, MEASURE, RESET};
use qf_ir::{Circuit, Op, OpKind};
use serde::{Deserialize, Serialize};

use crate::contract::Metrics;

/// One scheduled operation (for the Gantt view).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    /// Index path into the circuit (`[3, 0]` = first op of the then-block of op 3).
    pub path: Vec<u32>,
    pub label: String,
    pub sites: Vec<u32>,
    /// Picoseconds, or unit steps when `Schedule::unit` is set.
    pub start: u64,
    pub end: u64,
    pub inserted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logical: Option<u32>,
    /// Inside a branch of an `if` (executed conditionally).
    pub conditional: bool,
}

/// A schedule of the physical plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Schedule {
    /// True when durations were missing and unit durations were used.
    pub unit: bool,
    pub makespan: u64,
    /// Capabilities without a declared duration.
    pub missing_durations: Vec<String>,
    pub slots: Vec<Slot>,
}

fn capability(op: &OpKind) -> Option<String> {
    match op {
        OpKind::Gate { gate, .. } => Some(gate.capability().to_owned()),
        OpKind::Measure { .. } => Some(MEASURE.to_owned()),
        OpKind::Reset { .. } => Some(RESET.to_owned()),
        OpKind::Configure { .. } => Some(CONFIGURE.to_owned()),
        OpKind::Discard { .. } | OpKind::If { .. } => None,
    }
}

fn label(op: &OpKind) -> String {
    match op {
        OpKind::Gate { gate, params, .. } if params.is_empty() => gate.name().to_owned(),
        OpKind::Gate { gate, params, .. } => {
            let ps: Vec<String> = params.iter().map(|p| format!("{p:.4}")).collect();
            format!("{}({})", gate.name(), ps.join(", "))
        }
        OpKind::Measure { bit, .. } => format!("measure → b{bit}"),
        OpKind::Reset { .. } => "reset".into(),
        OpKind::Discard { .. } => "discard".into(),
        OpKind::Configure { a, b, on } => {
            format!("configure {a}<->{b} {}", if *on { "on" } else { "off" })
        }
        OpKind::If { .. } => "if".into(),
    }
}

fn sites_of(op: &Op, out: &mut BTreeSet<u32>) {
    match &op.kind {
        OpKind::If {
            then_ops, else_ops, ..
        } => {
            for o in then_ops.iter().chain(else_ops) {
                sites_of(o, out);
            }
        }
        k => out.extend(k.qubits()),
    }
}

struct Scheduler<'f> {
    duration: Box<dyn Fn(&str) -> u64 + 'f>,
    site_free: HashMap<u32, u64>,
    bit_ready: HashMap<u32, u64>,
    slots: Vec<Slot>,
}

impl Scheduler<'_> {
    fn block(&mut self, ops: &[Op], prefix: &[u32], conditional: bool, floor: u64) -> u64 {
        let mut end_all = floor;
        for (i, op) in ops.iter().enumerate() {
            let mut path = prefix.to_vec();
            path.push(i as u32);
            let end = match &op.kind {
                OpKind::If {
                    cond,
                    then_ops,
                    else_ops,
                } => {
                    let mut bits = Vec::new();
                    cond.bits_read(&mut bits);
                    let mut sites = BTreeSet::new();
                    sites_of(op, &mut sites);
                    let start = bits
                        .iter()
                        .map(|b| self.bit_ready.get(b).copied().unwrap_or(0))
                        .chain(
                            sites
                                .iter()
                                .map(|s| self.site_free.get(s).copied().unwrap_or(0)),
                        )
                        .fold(floor, u64::max);
                    let saved = self.site_free.clone();
                    for s in &sites {
                        self.site_free.insert(*s, start);
                    }
                    let mut tp = path.clone();
                    tp.push(0);
                    let t_end = self.block(then_ops, &tp, true, start);
                    let after_then = std::mem::replace(&mut self.site_free, saved);
                    for s in &sites {
                        self.site_free.insert(*s, start);
                    }
                    let mut ep = path.clone();
                    ep.push(1);
                    let e_end = self.block(else_ops, &ep, true, start);
                    let end = t_end.max(e_end);
                    for (s, t) in after_then {
                        let e = self.site_free.entry(s).or_insert(0);
                        *e = (*e).max(t);
                    }
                    for s in &sites {
                        self.site_free.insert(*s, end);
                    }
                    self.slots.push(Slot {
                        path,
                        label: format!("if ({} bit(s))", bits.len()),
                        sites: sites.into_iter().collect(),
                        start,
                        end,
                        inserted: false,
                        logical: op.logical,
                        conditional,
                    });
                    end
                }
                kind => {
                    let sites = kind.qubits();
                    let mut start = sites
                        .iter()
                        .map(|s| self.site_free.get(s).copied().unwrap_or(0))
                        .fold(floor, u64::max);
                    if let OpKind::Measure { bit, .. } = kind {
                        // Write-after-read on the classical bit is ordered by program order.
                        start = start.max(self.bit_ready.get(bit).copied().unwrap_or(0));
                    }
                    let d = capability(kind).map_or(0, |c| (self.duration)(&c));
                    let end = start + d;
                    for s in &sites {
                        self.site_free.insert(*s, end);
                    }
                    if let OpKind::Measure { bit, .. } = kind {
                        self.bit_ready.insert(*bit, end);
                    }
                    if !matches!(kind, OpKind::Discard { .. }) {
                        self.slots.push(Slot {
                            path,
                            label: label(kind),
                            sites,
                            start,
                            end,
                            inserted: matches!(op.origin, qf_ir::Origin::Inserted { .. }),
                            logical: op.logical,
                            conditional,
                        });
                    }
                    end
                }
            };
            end_all = end_all.max(end);
        }
        end_all
    }
}

fn run(circuit: &Circuit, duration: Box<dyn Fn(&str) -> u64 + '_>) -> (u64, Vec<Slot>) {
    let mut s = Scheduler {
        duration,
        site_free: HashMap::new(),
        bit_ready: HashMap::new(),
        slots: Vec::new(),
    };
    let end = s.block(&circuit.ops, &[], false, 0);
    s.slots
        .sort_by(|a, b| (a.start, &a.path).cmp(&(b.start, &b.path)));
    (end, s.slots)
}

fn used_capabilities(ops: &[Op], out: &mut BTreeSet<String>) {
    for op in ops {
        if let OpKind::If {
            then_ops, else_ops, ..
        } = &op.kind
        {
            used_capabilities(then_ops, out);
            used_capabilities(else_ops, out);
        } else if let Some(c) = capability(&op.kind) {
            out.insert(c);
        }
    }
}

/// Schedule with the fabric's durations, or with unit durations if any is missing.
pub fn schedule(circuit: &Circuit, fabric: &Fabric) -> Schedule {
    let mut caps = BTreeSet::new();
    used_capabilities(&circuit.ops, &mut caps);
    let missing: Vec<String> = caps
        .iter()
        .filter(|c| fabric.duration(c).is_none())
        .cloned()
        .collect();
    if missing.is_empty() {
        let durations = fabric.durations.clone();
        let (makespan, slots) = run(
            circuit,
            Box::new(move |c| durations.get(c).copied().unwrap_or(0)),
        );
        Schedule {
            unit: false,
            makespan,
            missing_durations: vec![],
            slots,
        }
    } else {
        let (makespan, slots) = run(circuit, Box::new(|_| 1));
        Schedule {
            unit: true,
            makespan,
            missing_durations: missing,
            slots,
        }
    }
}

/// Depth: layers of quantum operations with unit durations.
pub fn depth(circuit: &Circuit) -> u32 {
    run(circuit, Box::new(|_| 1)).0 as u32
}

/// Count gates (both branches of every `if`).
fn count(ops: &[Op], two: &mut u32, all: &mut u32, configures: &mut u32) {
    for op in ops {
        match &op.kind {
            OpKind::Gate { gate, .. } => {
                *all += 1;
                if gate.is_two_qubit() {
                    *two += 1;
                }
            }
            OpKind::Configure { .. } => *configures += 1,
            OpKind::If {
                then_ops, else_ops, ..
            } => {
                count(then_ops, two, all, configures);
                count(else_ops, two, all, configures);
            }
            _ => {}
        }
    }
}

/// Risk proxy Σ −ln(1 − e) over operations with a declared error rate.
/// Returns `None` when the fabric declares no error rates at all, and the
/// capabilities assumed error-free otherwise.
pub fn risk(circuit: &Circuit, fabric: &Fabric) -> (Option<f64>, Vec<String>) {
    if fabric.errors.is_empty() {
        return (None, vec![]);
    }
    fn go(ops: &[Op], fabric: &Fabric, sum: &mut f64, unrated: &mut BTreeSet<String>) {
        for op in ops {
            if let OpKind::If {
                then_ops, else_ops, ..
            } = &op.kind
            {
                // Conservative: both branches count.
                go(then_ops, fabric, sum, unrated);
                go(else_ops, fabric, sum, unrated);
            } else if let Some(c) = capability(&op.kind) {
                match fabric.error(&c) {
                    Some(e) => *sum += -(1.0 - e).ln(),
                    None => {
                        unrated.insert(c);
                    }
                }
            }
        }
    }
    let mut sum = 0.0;
    let mut unrated = BTreeSet::new();
    go(&circuit.ops, fabric, &mut sum, &mut unrated);
    (Some(sum), unrated.into_iter().collect())
}

/// All metrics of a native physical plan.
pub fn metrics(
    circuit: &Circuit,
    fabric: &Fabric,
    schedule: &Schedule,
    peak_sites: u32,
    swaps: u32,
    initial: &[u32],
    final_sites: &[u32],
) -> Metrics {
    let (mut two, mut all, mut configures) = (0, 0, 0);
    count(&circuit.ops, &mut two, &mut all, &mut configures);
    Metrics {
        qubits: peak_sites,
        latency: (!schedule.unit).then_some(schedule.makespan),
        two_qubit_gates: two,
        depth: depth(circuit),
        risk: risk(circuit, fabric).0,
        preserve_layout: initial == final_sites,
        gates: all,
        swaps,
        configures,
    }
}

/// Logical qubit name → site.
pub fn site_map(names: &[String], sites: &[u32]) -> BTreeMap<String, u32> {
    names.iter().cloned().zip(sites.iter().copied()).collect()
}
