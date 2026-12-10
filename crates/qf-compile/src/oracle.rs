//! Exact minimum-CX oracle over GF(2) (manuscript Appendix A.2).
//!
//! A circuit of CX gates acts on computational-basis states as an invertible
//! linear map over GF(2); two CX circuits are unitarily equal iff their maps
//! are equal. Breadth-first search over GL(n, 2) from the identity therefore
//! yields the minimum number of CX gates realizing a target map on a given
//! coupling graph, optionally up to a permutation of the outputs (layout not
//! restored). The scope is exactly that model: CX only, no other gates,
//! measurements or ancilla assumptions.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};

use serde::Serialize;

/// Largest register supported (n² bits must fit a `u64`).
pub const MAX_QUBITS: usize = 8;

/// Default bound on visited states (GL(4,2) has 20 160 elements).
pub const DEFAULT_MAX_STATES: usize = 2_000_000;

/// A linear map over GF(2): row `i` is the set of input qubits XOR-ed into qubit `i`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Gf2Map {
    n: usize,
    bits: u64,
}

impl Gf2Map {
    pub fn identity(n: usize) -> Gf2Map {
        assert!((1..=MAX_QUBITS).contains(&n), "1..={MAX_QUBITS} qubits");
        let mut m = Gf2Map { n, bits: 0 };
        for i in 0..n {
            m.set_row(i, 1 << i);
        }
        m
    }

    pub fn n(self) -> usize {
        self.n
    }

    pub fn row(self, i: usize) -> u64 {
        (self.bits >> (i * self.n)) & ((1u64 << self.n) - 1)
    }

    fn set_row(&mut self, i: usize, v: u64) {
        let mask = ((1u64 << self.n) - 1) << (i * self.n);
        self.bits = (self.bits & !mask) | (v << (i * self.n));
    }

    /// Apply CX(control, target): target ^= control.
    pub fn cx(mut self, control: usize, target: usize) -> Gf2Map {
        let r = self.row(target) ^ self.row(control);
        self.set_row(target, r);
        self
    }

    /// Apply a sequence of CX gates.
    pub fn apply(self, seq: &[(usize, usize)]) -> Gf2Map {
        seq.iter().fold(self, |m, &(c, t)| m.cx(c, t))
    }

    /// The map of a single CX(control, target).
    pub fn of_cx(n: usize, control: usize, target: usize) -> Gf2Map {
        Gf2Map::identity(n).cx(control, target)
    }

    /// If `self` equals `target` up to a permutation of outputs, the
    /// permutation `p` with `self.row(i) == target.row(p[i])`.
    pub fn permutation_to(self, target: Gf2Map) -> Option<Vec<usize>> {
        let mut p = Vec::with_capacity(self.n);
        for i in 0..self.n {
            p.push((0..self.n).find(|j| target.row(*j) == self.row(i))?);
        }
        Some(p)
    }

    fn rows_sorted(self) -> Vec<u64> {
        let mut r: Vec<u64> = (0..self.n).map(|i| self.row(i)).collect();
        r.sort_unstable();
        r
    }
}

/// An oracle query.
#[derive(Debug, Clone)]
pub struct Problem {
    pub n: usize,
    /// Undirected coupling edges; CX is allowed in both directions.
    pub edges: Vec<(usize, usize)>,
    pub target: Gf2Map,
    /// Accept the target up to a permutation of outputs (layout not restored).
    pub allow_permutation: bool,
    pub max_states: usize,
}

impl Problem {
    /// A line of `n` sites with the target CX(control, target).
    pub fn line_cx(n: usize, control: usize, target: usize, allow_permutation: bool) -> Problem {
        Problem {
            n,
            edges: (0..n.saturating_sub(1)).map(|i| (i, i + 1)).collect(),
            target: Gf2Map::of_cx(n, control, target),
            allow_permutation,
            max_states: DEFAULT_MAX_STATES,
        }
    }
}

/// A proven minimum within the oracle's model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Solution {
    pub cx_count: usize,
    pub sequence: Vec<(usize, usize)>,
    /// Output permutation when the layout is not restored (`None` = identity).
    pub permutation: Option<Vec<usize>>,
    pub states_explored: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OracleError {
    #[error("register of {0} qubits is outside 1..={MAX_QUBITS}")]
    Size(usize),
    #[error("edge ({0}, {1}) is invalid")]
    Edge(usize, usize),
    #[error("search budget of {0} states exhausted without a solution")]
    Budget(usize),
    #[error("the target is not reachable with CX gates on this coupling graph")]
    Unreachable,
}

/// Minimum CX count by breadth-first search.
pub fn min_cx(p: &Problem) -> Result<Solution, OracleError> {
    if !(1..=MAX_QUBITS).contains(&p.n) || p.target.n() != p.n {
        return Err(OracleError::Size(p.n));
    }
    let mut moves = Vec::with_capacity(p.edges.len() * 2);
    for &(a, b) in &p.edges {
        if a >= p.n || b >= p.n || a == b {
            return Err(OracleError::Edge(a, b));
        }
        moves.push((a, b));
        moves.push((b, a));
    }
    moves.sort_unstable();
    moves.dedup();

    let target_sorted = p.target.rows_sorted();
    let is_goal = |m: Gf2Map| {
        if p.allow_permutation {
            m.rows_sorted() == target_sorted
        } else {
            m == p.target
        }
    };
    let start = Gf2Map::identity(p.n);
    let mut parent: HashMap<Gf2Map, (Gf2Map, u8)> = HashMap::new();
    parent.insert(start, (start, u8::MAX));
    let mut queue = VecDeque::from([start]);
    while let Some(m) = queue.pop_front() {
        if is_goal(m) {
            let mut sequence = Vec::new();
            let mut cur = m;
            while cur != start {
                let (prev, mv) = parent[&cur];
                sequence.push(moves[mv as usize]);
                cur = prev;
            }
            sequence.reverse();
            let permutation = (m != p.target)
                .then(|| m.permutation_to(p.target))
                .flatten();
            return Ok(Solution {
                cx_count: sequence.len(),
                sequence,
                permutation,
                states_explored: parent.len(),
            });
        }
        for (i, &(c, t)) in moves.iter().enumerate() {
            let next = m.cx(c, t);
            if let Entry::Vacant(e) = parent.entry(next) {
                e.insert((m, i as u8));
                queue.push_back(next);
            }
        }
        if parent.len() > p.max_states {
            return Err(OracleError::Budget(p.max_states));
        }
    }
    Err(OracleError::Unreachable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appendix_a2_line3() {
        let free = min_cx(&Problem::line_cx(3, 0, 2, true)).unwrap();
        let restored = min_cx(&Problem::line_cx(3, 0, 2, false)).unwrap();
        assert_eq!((free.cx_count, restored.cx_count), (4, 4));
        assert_eq!(
            Gf2Map::identity(3).apply(&restored.sequence),
            Gf2Map::of_cx(3, 0, 2)
        );
    }

    #[test]
    fn appendix_a2_line4() {
        let free = min_cx(&Problem::line_cx(4, 0, 3, true)).unwrap();
        let restored = min_cx(&Problem::line_cx(4, 0, 3, false)).unwrap();
        assert_eq!((free.cx_count, restored.cx_count), (7, 8));
        let p = free.permutation.expect("free layout permutes outputs");
        let reached = Gf2Map::identity(4).apply(&free.sequence);
        let target = Gf2Map::of_cx(4, 0, 3);
        for (i, j) in p.iter().enumerate() {
            assert_eq!(reached.row(i), target.row(*j));
        }
        assert!(restored.states_explored <= 20_160);
    }

    #[test]
    fn budget_is_enforced() {
        let mut p = Problem::line_cx(4, 0, 3, false);
        p.max_states = 50;
        assert_eq!(min_cx(&p), Err(OracleError::Budget(50)));
    }
}
