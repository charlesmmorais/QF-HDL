//! Graph queries over the fabric with a given set of active couplers.

use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::{Edge, Fabric};

/// Switchable couplers that are currently on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActiveSet(BTreeSet<Edge>);

impl ActiveSet {
    pub fn contains(&self, e: Edge) -> bool {
        self.0.contains(&e)
    }

    pub fn set(&mut self, e: Edge, on: bool) -> bool {
        if on {
            self.0.insert(e)
        } else {
            self.0.remove(&e)
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Edge> + '_ {
        self.0.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl FromIterator<Edge> for ActiveSet {
    fn from_iter<I: IntoIterator<Item = Edge>>(iter: I) -> Self {
        ActiveSet(iter.into_iter().collect())
    }
}

/// A shortest path between two sites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    /// Sites from source to destination, inclusive.
    pub sites: Vec<u32>,
}

impl Route {
    /// Number of edges.
    pub fn hops(&self) -> usize {
        self.sites.len().saturating_sub(1)
    }

    pub fn interior(&self) -> &[u32] {
        match self.sites.len() {
            0..=2 => &[],
            n => &self.sites[1..n - 1],
        }
    }
}

/// Which edges a query may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeFilter<'a> {
    /// Static edges plus the given active couplers.
    Active(&'a ActiveSet),
    /// Static edges and every coupler (as if all were switched on).
    All,
}

impl Fabric {
    /// Neighbours of `s`, in increasing order (deterministic).
    pub fn neighbors(&self, s: u32, filter: EdgeFilter<'_>) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .edges
            .iter()
            .copied()
            .chain(
                self.couplers
                    .iter()
                    .map(|c| c.edge)
                    .filter(|e| match filter {
                        EdgeFilter::All => true,
                        EdgeFilter::Active(a) => a.contains(*e),
                    }),
            )
            .filter(|e| e.touches(s))
            .map(|e| e.other(s))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Adjacency lists for all sites.
    pub fn adjacency(&self, filter: EdgeFilter<'_>) -> Vec<Vec<u32>> {
        (0..self.sites).map(|s| self.neighbors(s, filter)).collect()
    }

    /// BFS distances from `src` (`u32::MAX` when unreachable).
    pub fn distances_from(&self, src: u32, filter: EdgeFilter<'_>) -> Vec<u32> {
        let adj = self.adjacency(filter);
        bfs(&adj, src, |_| true).0
    }

    /// All-pairs hop distances.
    pub fn distance_matrix(&self, filter: EdgeFilter<'_>) -> Vec<Vec<u32>> {
        let adj = self.adjacency(filter);
        (0..self.sites).map(|s| bfs(&adj, s, |_| true).0).collect()
    }

    /// Lexicographically smallest shortest path from `a` to `b` avoiding the
    /// sites rejected by `allowed` (the endpoints are always allowed).
    pub fn shortest_path(
        &self,
        a: u32,
        b: u32,
        filter: EdgeFilter<'_>,
        allowed: impl Fn(u32) -> bool,
    ) -> Option<Route> {
        if a >= self.sites || b >= self.sites {
            return None;
        }
        let adj = self.adjacency(filter);
        let (dist, parent) = bfs(&adj, a, |s| s == b || allowed(s));
        if dist[b as usize] == u32::MAX {
            return None;
        }
        let mut sites = vec![b];
        let mut cur = b;
        while cur != a {
            cur = parent[cur as usize];
            sites.push(cur);
        }
        sites.reverse();
        Some(Route { sites })
    }

    /// Whether every site can reach every other (with all couplers on).
    pub fn is_connected(&self) -> bool {
        self.distances_from(0, EdgeFilter::All)
            .iter()
            .all(|d| *d != u32::MAX)
    }

    /// Number of edges incident to `s` (static and switchable).
    pub fn degree(&self, s: u32) -> usize {
        self.neighbors(s, EdgeFilter::All).len()
    }
}

fn bfs(adj: &[Vec<u32>], src: u32, allowed: impl Fn(u32) -> bool) -> (Vec<u32>, Vec<u32>) {
    let n = adj.len();
    let mut dist = vec![u32::MAX; n];
    let mut parent = vec![u32::MAX; n];
    let mut queue = VecDeque::new();
    dist[src as usize] = 0;
    queue.push_back(src);
    while let Some(u) = queue.pop_front() {
        for &v in &adj[u as usize] {
            if dist[v as usize] == u32::MAX && allowed(v) {
                dist[v as usize] = dist[u as usize] + 1;
                parent[v as usize] = u;
                queue.push_back(v);
            }
        }
    }
    (dist, parent)
}
