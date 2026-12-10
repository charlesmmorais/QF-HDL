//! Deterministic 2-D layout of a fabric for visualization.
//!
//! Declarations carry no coordinates, so the layout is derived from the graph:
//! paths become lines, rectangular grids become grids, and anything else is
//! placed by stress majorization (SMACOF) on hop distances, started from
//! classical multidimensional scaling. The same input always yields the same picture, on desktop and web.

use serde::{Deserialize, Serialize};

use crate::Fabric;
use crate::topology::EdgeFilter;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutKind {
    Line,
    Grid { rows: u32, cols: u32 },
    Stress,
}

/// Site positions in abstract units (neighbouring sites ≈ 1 apart).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub kind: LayoutKind,
    pub points: Vec<Point>,
}

const STRESS_ITERATIONS: usize = 300;

impl Fabric {
    /// Compute the layout (static edges only define the shape; couplers are
    /// drawn on top, so diagonal couplers do not distort a grid).
    pub fn layout(&self) -> Layout {
        let n = self.sites as usize;
        let adj = self.adjacency(EdgeFilter::Active(&Default::default()));
        if let Some(order) = path_order(&adj) {
            let mut points = vec![Point { x: 0.0, y: 0.0 }; n];
            for (i, s) in order.iter().enumerate() {
                points[*s as usize] = Point {
                    x: i as f64,
                    y: 0.0,
                };
            }
            return Layout {
                kind: LayoutKind::Line,
                points,
            };
        }
        if let Some((rows, cols)) = row_major_grid(n, &adj) {
            let points = (0..n)
                .map(|s| Point {
                    x: (s % cols) as f64,
                    y: (s / cols) as f64,
                })
                .collect();
            return Layout {
                kind: LayoutKind::Grid {
                    rows: rows as u32,
                    cols: cols as u32,
                },
                points,
            };
        }
        Layout {
            kind: LayoutKind::Stress,
            points: stress(&self.distance_matrix(EdgeFilter::All)),
        }
    }
}

/// If the static graph is a simple path, its site order starting at the
/// lowest-numbered endpoint.
fn path_order(adj: &[Vec<u32>]) -> Option<Vec<u32>> {
    let n = adj.len();
    if n == 1 {
        return Some(vec![0]);
    }
    let edges: usize = adj.iter().map(Vec::len).sum::<usize>() / 2;
    if edges != n - 1 || adj.iter().any(|a| a.len() > 2 || a.is_empty()) {
        return None;
    }
    let start = (0..n).find(|s| adj[*s].len() == 1)? as u32;
    let mut order = vec![start];
    let mut prev = u32::MAX;
    let mut cur = start;
    while order.len() < n {
        let next = *adj[cur as usize].iter().find(|v| **v != prev)?;
        order.push(next);
        prev = cur;
        cur = next;
    }
    Some(order)
}

/// If the static graph is exactly a row-major `rows × cols` grid.
fn row_major_grid(n: usize, adj: &[Vec<u32>]) -> Option<(usize, usize)> {
    (2..n)
        .filter(|c| n % c == 0 && n / c >= 2)
        .find_map(|cols| {
            let rows = n / cols;
            let ok = (0..n).all(|s| {
                let (r, c) = (s / cols, s % cols);
                let mut want = Vec::new();
                if r > 0 {
                    want.push((s - cols) as u32);
                }
                if c > 0 {
                    want.push((s - 1) as u32);
                }
                if c + 1 < cols {
                    want.push((s + 1) as u32);
                }
                if r + 1 < rows {
                    want.push((s + cols) as u32);
                }
                want.sort_unstable();
                adj[s] == want
            });
            ok.then_some((rows, cols))
        })
}

/// Classical MDS followed by SMACOF stress majorization (unit weights on
/// reachable pairs), normalized so that the mean edge length is 1.
fn stress(dist: &[Vec<u32>]) -> Vec<Point> {
    let n = dist.len();
    let mut p = classical_mds(dist);
    for _ in 0..STRESS_ITERATIONS {
        let mut next = vec![(0.0, 0.0); n];
        for i in 0..n {
            let mut cnt = 0.0;
            let (mut sx, mut sy) = (0.0, 0.0);
            for j in 0..n {
                let d = dist[i][j];
                if i == j || d == u32::MAX {
                    continue;
                }
                let (dx, dy) = (p[i].0 - p[j].0, p[i].1 - p[j].1);
                let norm = (dx * dx + dy * dy).sqrt().max(1e-9);
                let ratio = f64::from(d) / norm;
                sx += p[j].0 + ratio * dx;
                sy += p[j].1 + ratio * dy;
                cnt += 1.0;
            }
            next[i] = if cnt > 0.0 {
                (sx / cnt, sy / cnt)
            } else {
                p[i]
            };
        }
        p = next;
    }
    // Centre at the origin and put site 0 on the left.
    let (cx, cy) = p.iter().fold((0.0, 0.0), |a, q| (a.0 + q.0, a.1 + q.1));
    let (cx, cy) = (cx / n as f64, cy / n as f64);
    let flip = if p[0].0 > cx { -1.0 } else { 1.0 };
    p.into_iter()
        .map(|(x, y)| Point {
            x: flip * (x - cx),
            y: y - cy,
        })
        .collect()
}

/// Classical (Torgerson) MDS in two dimensions. Unreachable pairs use the
/// largest finite distance plus one. Power iteration with fixed start
/// vectors keeps the result deterministic.
fn classical_mds(dist: &[Vec<u32>]) -> Vec<(f64, f64)> {
    let n = dist.len();
    if n == 1 {
        return vec![(0.0, 0.0)];
    }
    let far = dist
        .iter()
        .flatten()
        .filter(|d| **d != u32::MAX)
        .max()
        .copied()
        .unwrap_or(1) as f64
        + 1.0;
    let d2: Vec<Vec<f64>> = dist
        .iter()
        .map(|row| {
            row.iter()
                .map(|d| {
                    if *d == u32::MAX {
                        far * far
                    } else {
                        f64::from(*d).powi(2)
                    }
                })
                .collect()
        })
        .collect();
    let row_mean: Vec<f64> = d2
        .iter()
        .map(|r| r.iter().sum::<f64>() / n as f64)
        .collect();
    let total = row_mean.iter().sum::<f64>() / n as f64;
    let b: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| -0.5 * (d2[i][j] - row_mean[i] - row_mean[j] + total))
                .collect()
        })
        .collect();

    let mut axes: Vec<(f64, Vec<f64>)> = Vec::with_capacity(2);
    for k in 0..2 {
        let mut v: Vec<f64> = (0..n)
            .map(|i| ((i + 1) as f64 * (k as f64 + 1.3)).sin())
            .collect();
        let mut lambda = 0.0;
        for _ in 0..500 {
            let mut w: Vec<f64> = (0..n)
                .map(|i| (0..n).map(|j| b[i][j] * v[j]).sum())
                .collect();
            // Deflation: keep the iterate orthogonal to the axes already found.
            for (_, u) in &axes {
                let dot: f64 = w.iter().zip(u).map(|(a, b)| a * b).sum();
                for (wi, ui) in w.iter_mut().zip(u) {
                    *wi -= dot * ui;
                }
            }
            let norm = w.iter().map(|x| x * x).sum::<f64>().sqrt();
            if norm < 1e-12 {
                break;
            }
            lambda = norm;
            v = w.into_iter().map(|x| x / norm).collect();
        }
        axes.push((lambda, v));
    }
    (0..n)
        .map(|i| {
            let s0 = axes[0].0.max(0.0).sqrt();
            let s1 = axes[1].0.max(0.0).sqrt();
            // Tiny deterministic jitter breaks exact symmetry (e.g. collinear starts).
            let jitter = 1e-3 * ((i as f64) * 0.618).sin();
            (s0 * axes[0].1[i], s1 * axes[1].1[i] + jitter)
        })
        .collect()
}
