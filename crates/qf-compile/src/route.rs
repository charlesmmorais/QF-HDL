//! Placement-aware routing with the strategies of manuscript §7.1 and the
//! state-aware transfer of §7.4.
//!
//! The router walks the logical circuit, keeps the logical→site map, the
//! active couplers and conservative per-site facts, and emits a physical
//! circuit over fabric sites. Every inserted operation records the strategy
//! and the logical operation that motivated it.

use std::collections::BTreeSet;

use qf_fabric::{ActiveSet, Edge, EdgeFilter, Fabric};
use qf_ir::{Circuit, GateKind, Op, OpKind, Origin, Output, QubitInfo, SrcSpan};
use serde::{Deserialize, Serialize};

/// How non-adjacent interactions are routed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Routing {
    /// SWAP chain; the final layout is free.
    SwapFree,
    /// SWAP chain there and back; layout restored.
    SwapRestored,
    /// CX bridge through the path, 4(d−1) CX, every site restored.
    Bridge,
    /// Move identities into proven-|0⟩ sites (2 CX per hop), then SWAP if needed.
    CleanTransfer,
}

impl Routing {
    pub const ALL: [Routing; 4] = [
        Routing::SwapFree,
        Routing::SwapRestored,
        Routing::Bridge,
        Routing::CleanTransfer,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Routing::SwapFree => "swap",
            Routing::SwapRestored => "swap-restored",
            Routing::Bridge => "bridge",
            Routing::CleanTransfer => "clean-transfer",
        }
    }

    /// Whether the logical→site map may change.
    pub fn free_layout(self) -> bool {
        matches!(self, Routing::SwapFree | Routing::CleanTransfer)
    }
}

/// A routing policy: base strategy plus whether switchable couplers may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Policy {
    pub routing: Routing,
    pub couplers: bool,
}

impl Policy {
    /// Every policy that makes sense on `fabric`.
    pub fn all_for(fabric: &Fabric) -> Vec<Policy> {
        let coupler_options: &[bool] = if fabric.couplers.is_empty() {
            &[false]
        } else {
            &[false, true]
        };
        Routing::ALL
            .iter()
            .flat_map(|r| {
                coupler_options.iter().map(|c| Policy {
                    routing: *r,
                    couplers: *c,
                })
            })
            .collect()
    }

    pub fn label(self) -> String {
        if self.couplers {
            format!("{}+couplers", self.routing.name())
        } else {
            self.routing.name().to_owned()
        }
    }
}

/// Strategy used for one logical operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    Direct,
    Coupler,
    Swap,
    SwapRestored,
    Bridge,
    CleanTransfer,
    /// A logical SWAP realized by relabelling (no gates).
    Relabel,
}

impl Strategy {
    pub fn name(self) -> &'static str {
        match self {
            Strategy::Direct => "direct",
            Strategy::Coupler => "coupler",
            Strategy::Swap => "swap",
            Strategy::SwapRestored => "swap-restored",
            Strategy::Bridge => "bridge",
            Strategy::CleanTransfer => "clean-transfer",
            Strategy::Relabel => "relabel",
        }
    }
}

/// Record of how one logical two-qubit operation was realized.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrategyUse {
    pub logical_op: u32,
    pub strategy: Strategy,
    /// Sites of the operands before routing.
    pub from_sites: [u32; 2],
    /// Path used (empty for direct).
    pub path: Vec<u32>,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<SrcSpan>,
}

/// A conservative fact about a site's state (manuscript §7.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fact {
    /// Pure |0⟩, uncorrelated with anything.
    Zero,
    Unknown,
}

/// Routing failure (reported as E2001).
#[derive(Debug, Clone, PartialEq)]
pub struct RouteError {
    pub message: String,
    pub span: Option<SrcSpan>,
}

/// Result of routing one candidate.
#[derive(Debug, Clone)]
pub struct Routed {
    pub circuit: Circuit,
    pub initial: Vec<u32>,
    /// Site of each logical qubit at the end of its life (discard or end).
    pub final_sites: Vec<u32>,
    pub strategies: Vec<StrategyUse>,
    pub peak_sites: u32,
    pub swaps: u32,
    pub assumptions: BTreeSet<String>,
}

pub const ASSUME_ZERO: &str = "sites not holding a qubit start in |0⟩ and uncorrelated (fabric initialization); clean transfers rely on it";

struct Router<'a> {
    fabric: &'a Fabric,
    policy: Policy,
    loc: Vec<u32>,
    occ: Vec<Option<u32>>,
    facts: Vec<Fact>,
    junk: Vec<bool>,
    end_site: Vec<Option<u32>>,
    active: ActiveSet,
    strategies: Vec<StrategyUse>,
    counter: u32,
    peak: usize,
    swaps: u32,
    assumptions: BTreeSet<String>,
}

/// Route `logical` on `fabric` from `placement` (logical qubit → site).
pub fn route(
    logical: &Circuit,
    fabric: &Fabric,
    placement: &[u32],
    policy: Policy,
) -> Result<Routed, RouteError> {
    let n = fabric.sites as usize;
    let mut occ = vec![None; n];
    let mut facts = vec![Fact::Zero; n];
    for (q, s) in placement.iter().enumerate() {
        occ[*s as usize] = Some(q as u32);
        if logical.qubits[q].input {
            facts[*s as usize] = Fact::Unknown;
        }
    }
    let mut r = Router {
        fabric,
        policy,
        loc: placement.to_vec(),
        occ,
        facts,
        junk: vec![false; placement.len()],
        end_site: vec![None; placement.len()],
        active: fabric.initial_active(),
        strategies: Vec::new(),
        counter: 0,
        peak: placement.len(),
        swaps: 0,
        assumptions: BTreeSet::new(),
    };
    let mut ops = Vec::new();
    r.block(&logical.ops, false, &mut ops)?;

    // Deferred discards: a partial trace commutes with operations on other
    // sites, so junk is traced out at the end, where it physically lies.
    let mut junk_sites: Vec<u32> = (0..placement.len())
        .filter(|q| r.junk[*q])
        .map(|q| r.loc[q])
        .collect();
    junk_sites.sort_unstable();
    for s in junk_sites {
        ops.push(
            Op::new(OpKind::Discard { qubit: s }).with_origin(Origin::Inserted {
                strategy: "deferred-discard".into(),
                for_op: None,
                reason: "discarded identities are traced out at the end of the plan".into(),
            }),
        );
    }
    for q in 0..placement.len() {
        if r.end_site[q].is_none() {
            r.end_site[q] = Some(r.loc[q]);
        }
    }

    let mut qubits: Vec<QubitInfo> = (0..fabric.sites)
        .map(|s| QubitInfo {
            name: format!("s{s}"),
            port: None,
            input: false,
        })
        .collect();
    for (q, s) in placement.iter().enumerate() {
        let info = &mut qubits[*s as usize];
        // The exported label, not the local name: identities are in the initial map.
        info.port.clone_from(&logical.qubits[q].port);
        info.input = logical.qubits[q].input;
    }
    let output = match &logical.output {
        Output::Qubits(qs) => Output::Qubits(qs.iter().map(|q| r.loc[*q as usize]).collect()),
        o => o.clone(),
    };
    let circuit = Circuit {
        name: logical.name.clone(),
        qubits,
        bits: logical.bits.clone(),
        ops,
        output,
    };
    Ok(Routed {
        circuit,
        initial: placement.to_vec(),
        final_sites: r.end_site.iter().map(|s| s.expect("set above")).collect(),
        strategies: r.strategies,
        peak_sites: r.peak as u32,
        swaps: r.swaps,
        assumptions: r.assumptions,
    })
}

/// The 4(d−1)-CX bridge realizing CX(`path[0]` → `path[d]`) with every interior
/// site restored, for arbitrary interior states.
///
/// A prefix cascade accumulates `q0 ⊕ … ⊕ q(d−1)` on `q(d−1)`, a CX adds it to
/// the target, and the cascade is undone; the same construction on
/// `q1 … q(d−1)` then removes the interior contributions.
pub fn bridge_sequence(path: &[u32]) -> Vec<(u32, u32)> {
    fn add_prefix_xor(p: &[u32], target: u32, out: &mut Vec<(u32, u32)>) {
        let cascade: Vec<(u32, u32)> = p.windows(2).map(|w| (w[0], w[1])).collect();
        out.extend(cascade.iter().copied());
        out.push((*p.last().expect("non-empty"), target));
        out.extend(cascade.iter().rev().copied());
    }
    let d = path.len() - 1;
    let target = path[d];
    let mut out = Vec::with_capacity(4 * d.saturating_sub(1));
    if d == 1 {
        out.push((path[0], target));
        return out;
    }
    add_prefix_xor(&path[..d], target, &mut out);
    add_prefix_xor(&path[1..d], target, &mut out);
    out
}

/// The logical operation an inserted operation serves.
#[derive(Debug, Clone, Copy)]
struct Cause {
    idx: u32,
    span: Option<SrcSpan>,
}

enum Routed2 {
    /// Operands are adjacent; emit the gate, then the undo swaps.
    Adjacent { undo: Vec<(u32, u32)> },
    /// The strategy already implemented the gate.
    Implemented,
}

impl Router<'_> {
    fn inserted(kind: OpKind, strategy: Strategy, cause: Cause, reason: &str) -> Op {
        Op {
            kind,
            span: cause.span,
            origin: Origin::Inserted {
                strategy: strategy.name().into(),
                for_op: Some(cause.idx),
                reason: reason.into(),
            },
            logical: Some(cause.idx),
        }
    }

    /// Account for sites used by an operation (peak occupancy, auxiliaries included).
    fn occupy(&mut self, sites: &[u32]) {
        let occupied = self.occ.iter().filter(|o| o.is_some()).count();
        let extra = sites
            .iter()
            .filter(|s| self.occ[**s as usize].is_none())
            .count();
        self.peak = self.peak.max(occupied + extra);
    }

    /// An operation that changes the state of `sites` in a way the facts do not track.
    fn touch(&mut self, sites: &[u32]) {
        self.occupy(sites);
        for s in sites {
            self.facts[*s as usize] = Fact::Unknown;
        }
    }

    fn swap_sites(&mut self, a: u32, b: u32) {
        let (ia, ib) = (a as usize, b as usize);
        self.occ.swap(ia, ib);
        self.facts.swap(ia, ib);
        for s in [a, b] {
            if let Some(q) = self.occ[s as usize] {
                self.loc[q as usize] = s;
            }
        }
    }

    fn block(&mut self, ops: &[Op], in_branch: bool, out: &mut Vec<Op>) -> Result<(), RouteError> {
        for op in ops {
            let idx = self.counter;
            self.counter += 1;
            let tag = |kind: OpKind| Op {
                kind,
                span: op.span,
                origin: op.origin.clone(),
                logical: Some(idx),
            };
            match &op.kind {
                OpKind::Gate {
                    gate,
                    params,
                    qubits,
                } if qubits.len() == 1 => {
                    let s = self.loc[qubits[0] as usize];
                    self.touch(&[s]);
                    out.push(tag(OpKind::Gate {
                        gate: *gate,
                        params: params.clone(),
                        qubits: vec![s],
                    }));
                }
                OpKind::Gate {
                    gate: GateKind::Swap,
                    qubits,
                    ..
                } if !in_branch && self.policy.routing.free_layout() => {
                    let (a, b) = (qubits[0], qubits[1]);
                    let (sa, sb) = (self.loc[a as usize], self.loc[b as usize]);
                    self.swap_sites(sa, sb);
                    self.strategies.push(StrategyUse {
                        logical_op: idx,
                        strategy: Strategy::Relabel,
                        from_sites: [sa, sb],
                        path: vec![],
                        detail: "logical SWAP realized by exchanging the site map (0 gates)".into(),
                        span: op.span,
                    });
                }
                OpKind::Gate {
                    gate,
                    params,
                    qubits,
                } => {
                    let (a, b) = (qubits[0], qubits[1]);
                    let cause = Cause { idx, span: op.span };
                    match self.two_qubit(*gate, a, b, cause, in_branch, out)? {
                        Routed2::Implemented => {}
                        Routed2::Adjacent { undo } => {
                            let (sa, sb) = (self.loc[a as usize], self.loc[b as usize]);
                            self.touch(&[sa, sb]);
                            out.push(tag(OpKind::Gate {
                                gate: *gate,
                                params: params.clone(),
                                qubits: vec![sa, sb],
                            }));
                            for (x, y) in undo {
                                self.emit_swap(x, y, Strategy::SwapRestored, cause, out);
                            }
                        }
                    }
                }
                OpKind::Measure { qubit, bit } => {
                    let s = self.loc[*qubit as usize];
                    self.touch(&[s]);
                    out.push(tag(OpKind::Measure {
                        qubit: s,
                        bit: *bit,
                    }));
                }
                OpKind::Reset { qubit } => {
                    let s = self.loc[*qubit as usize];
                    self.touch(&[s]);
                    self.facts[s as usize] = Fact::Zero;
                    out.push(tag(OpKind::Reset { qubit: s }));
                }
                OpKind::Discard { qubit } => {
                    let q = *qubit as usize;
                    self.junk[q] = true;
                    self.end_site[q] = Some(self.loc[q]);
                }
                OpKind::Configure { a, b, on } => {
                    self.active.set(Edge::new(*a, *b), *on);
                    out.push(tag(op.kind.clone()));
                }
                OpKind::If {
                    cond,
                    then_ops,
                    else_ops,
                } => {
                    let saved = (
                        self.loc.clone(),
                        self.occ.clone(),
                        self.facts.clone(),
                        self.junk.clone(),
                        self.end_site.clone(),
                    );
                    let mut t = Vec::new();
                    self.block(then_ops, true, &mut t)?;
                    let after_then = (self.facts.clone(), self.junk.clone(), self.end_site.clone());
                    self.loc = saved.0;
                    self.occ = saved.1;
                    self.facts = saved.2;
                    self.junk = saved.3;
                    self.end_site = saved.4;
                    let mut e = Vec::new();
                    self.block(else_ops, true, &mut e)?;
                    // Restored strategies leave the map unchanged; keep only common facts.
                    for (f, g) in self.facts.iter_mut().zip(after_then.0) {
                        if g != *f {
                            *f = Fact::Unknown;
                        }
                    }
                    for (j, g) in self.junk.iter_mut().zip(after_then.1) {
                        *j |= g;
                    }
                    for (s, g) in self.end_site.iter_mut().zip(after_then.2) {
                        *s = s.or(g);
                    }
                    out.push(tag(OpKind::If {
                        cond: cond.clone(),
                        then_ops: t,
                        else_ops: e,
                    }));
                }
            }
        }
        Ok(())
    }

    fn emit_swap(&mut self, x: u32, y: u32, strategy: Strategy, cause: Cause, out: &mut Vec<Op>) {
        self.occupy(&[x, y]);
        self.swap_sites(x, y);
        self.swaps += 1;
        out.push(Self::inserted(
            OpKind::Gate {
                gate: GateKind::Swap,
                params: vec![],
                qubits: vec![x, y],
            },
            strategy,
            cause,
            "move an identity along the path",
        ));
    }

    /// Emit an inserted CX; the caller maintains the facts it affects.
    fn emit_cx(
        &mut self,
        c: u32,
        t: u32,
        strategy: Strategy,
        cause: Cause,
        reason: &str,
        out: &mut Vec<Op>,
    ) {
        self.occupy(&[c, t]);
        out.push(Self::inserted(
            OpKind::Gate {
                gate: GateKind::Cx,
                params: vec![],
                qubits: vec![c, t],
            },
            strategy,
            cause,
            reason,
        ));
    }

    fn two_qubit(
        &mut self,
        gate: GateKind,
        a: u32,
        b: u32,
        cause: Cause,
        in_branch: bool,
        out: &mut Vec<Op>,
    ) -> Result<Routed2, RouteError> {
        let Cause { idx, span } = cause;
        let (sa, sb) = (self.loc[a as usize], self.loc[b as usize]);
        let record = |this: &mut Self, strategy, path: Vec<u32>, detail: String| {
            this.strategies.push(StrategyUse {
                logical_op: idx,
                strategy,
                from_sites: [sa, sb],
                path,
                detail,
                span,
            });
        };
        if self.fabric.adjacent(sa, sb, &self.active) {
            record(
                self,
                Strategy::Direct,
                vec![],
                format!("sites {sa} and {sb} are adjacent"),
            );
            return Ok(Routed2::Adjacent { undo: vec![] });
        }
        let use_couplers = self.policy.couplers && !in_branch;
        if use_couplers && self.fabric.coupler(Edge::new(sa, sb)).is_some() {
            self.occupy(&[sa, sb]);
            self.active.set(Edge::new(sa, sb), true);
            out.push(Self::inserted(
                OpKind::Configure {
                    a: sa,
                    b: sb,
                    on: true,
                },
                Strategy::Coupler,
                cause,
                "switch on the coupler between the operands",
            ));
            record(
                self,
                Strategy::Coupler,
                vec![sa, sb],
                format!("coupler {sa}<->{sb} switched on"),
            );
            return Ok(Routed2::Adjacent { undo: vec![] });
        }

        let path = match self
            .fabric
            .shortest_path(sa, sb, EdgeFilter::Active(&self.active), |_| true)
        {
            Some(p) => p.sites,
            None if use_couplers => {
                let p = self
                    .fabric
                    .shortest_path(sa, sb, EdgeFilter::All, |_| true)
                    .ok_or_else(|| self.no_path(sa, sb, span))?
                    .sites;
                for w in p.windows(2) {
                    let e = Edge::new(w[0], w[1]);
                    if !self.fabric.edges.contains(&e) && !self.active.contains(e) {
                        self.occupy(&[w[0], w[1]]);
                        self.active.set(e, true);
                        out.push(Self::inserted(
                            OpKind::Configure {
                                a: e.a,
                                b: e.b,
                                on: true,
                            },
                            Strategy::Coupler,
                            cause,
                            "switch on a coupler on the routing path",
                        ));
                    }
                }
                p
            }
            None => return Err(self.no_path(sa, sb, span)),
        };

        let routing = if in_branch {
            if gate == GateKind::Cx || gate == GateKind::Cz {
                Routing::Bridge
            } else {
                Routing::SwapRestored
            }
        } else {
            self.policy.routing
        };
        match routing {
            Routing::Bridge if matches!(gate, GateKind::Cx | GateKind::Cz) => {
                let hops = path.len() - 1;
                // CZ is symmetric: H·CX·H on the target end of the path.
                if gate == GateKind::Cz {
                    self.touch(&[sb]);
                    out.push(Self::inserted(
                        OpKind::Gate {
                            gate: GateKind::H,
                            params: vec![],
                            qubits: vec![sb],
                        },
                        Strategy::Bridge,
                        cause,
                        "CZ = H·CX·H on the target",
                    ));
                }
                for (c, t) in bridge_sequence(&path) {
                    self.emit_cx(
                        c,
                        t,
                        Strategy::Bridge,
                        cause,
                        "bridge: CX through the path, restoring every site",
                        out,
                    );
                }
                // Interior sites are restored exactly; only the target changes.
                self.facts[sb as usize] = Fact::Unknown;
                if gate == GateKind::Cz {
                    out.push(Self::inserted(
                        OpKind::Gate {
                            gate: GateKind::H,
                            params: vec![],
                            qubits: vec![sb],
                        },
                        Strategy::Bridge,
                        cause,
                        "CZ = H·CX·H on the target",
                    ));
                }
                record(
                    self,
                    Strategy::Bridge,
                    path.clone(),
                    format!(
                        "{}-CX bridge over {hops} hops; sites {:?} restored for any state",
                        4 * (hops - 1),
                        &path[1..hops]
                    ),
                );
                Ok(Routed2::Implemented)
            }
            Routing::CleanTransfer => self.clean_transfer(a, b, &path, cause, out),
            Routing::SwapRestored | Routing::Bridge => {
                let moves: Vec<(u32, u32)> = path
                    .windows(2)
                    .take(path.len() - 2)
                    .map(|w| (w[0], w[1]))
                    .collect();
                for &(x, y) in &moves {
                    self.emit_swap(x, y, Strategy::SwapRestored, cause, out);
                }
                record(
                    self,
                    Strategy::SwapRestored,
                    path.clone(),
                    format!("{} SWAP(s) there and back; layout restored", moves.len()),
                );
                Ok(Routed2::Adjacent {
                    undo: moves.into_iter().rev().collect(),
                })
            }
            Routing::SwapFree => {
                let moves = path.len() - 2;
                for w in path.windows(2).take(moves) {
                    self.emit_swap(w[0], w[1], Strategy::Swap, cause, out);
                }
                record(
                    self,
                    Strategy::Swap,
                    path.clone(),
                    format!("{moves} SWAP(s); final layout free"),
                );
                Ok(Routed2::Adjacent { undo: vec![] })
            }
        }
    }

    /// Move `a` forward and `b` backward along `path` through free sites
    /// proven to be |0⟩: CX(src, dst), CX(dst, src) transfers the identity and
    /// returns `src` to |0⟩ (manuscript §7.4). Falls back to SWAPs if blocked.
    fn clean_transfer(
        &mut self,
        a: u32,
        b: u32,
        path: &[u32],
        cause: Cause,
        out: &mut Vec<Op>,
    ) -> Result<Routed2, RouteError> {
        let Cause { idx, span } = cause;
        let (mut i, mut j) = (0usize, path.len() - 1);
        let mut hops = 0;
        let mut advanced = true;
        while j - i > 1 && advanced {
            advanced = false;
            for forward in [true, false] {
                if j - i <= 1 {
                    break;
                }
                let (src, dst) = if forward {
                    (path[i], path[i + 1])
                } else {
                    (path[j], path[j - 1])
                };
                let d = dst as usize;
                if self.occ[d].is_none() && self.facts[d] == Fact::Zero {
                    self.emit_cx(
                        src,
                        dst,
                        Strategy::CleanTransfer,
                        cause,
                        "transfer into a site proven |0⟩",
                        out,
                    );
                    self.emit_cx(
                        dst,
                        src,
                        Strategy::CleanTransfer,
                        cause,
                        "transfer: source returns to |0⟩",
                        out,
                    );
                    self.swap_sites(src, dst);
                    self.facts[src as usize] = Fact::Zero;
                    self.facts[d] = Fact::Unknown;
                    self.assumptions.insert(ASSUME_ZERO.into());
                    hops += 1;
                    advanced = true;
                    if forward {
                        i += 1;
                    } else {
                        j -= 1;
                    }
                }
            }
        }
        let mut swaps = 0;
        while j - i > 1 {
            self.emit_swap(path[i], path[i + 1], Strategy::Swap, cause, out);
            i += 1;
            swaps += 1;
        }
        debug_assert!(self.fabric.adjacent(
            self.loc[a as usize],
            self.loc[b as usize],
            &self.active
        ));
        self.strategies.push(StrategyUse {
            logical_op: idx,
            strategy: Strategy::CleanTransfer,
            from_sites: [path[0], *path.last().expect("non-empty")],
            path: path.to_vec(),
            detail: format!(
                "{hops} clean transfer(s) ({} CX){}",
                2 * hops,
                if swaps > 0 {
                    format!(" and {swaps} SWAP(s)")
                } else {
                    String::new()
                }
            ),
            span,
        });
        Ok(Routed2::Adjacent { undo: vec![] })
    }

    fn no_path(&self, sa: u32, sb: u32, span: Option<SrcSpan>) -> RouteError {
        RouteError {
            message: format!(
                "sites {sa} and {sb} are not connected in `{}`",
                self.fabric.name
            ),
            span,
        }
    }
}
