//! A layered layout for directed graphs: every node stands in the layer after the layers of all
//! the nodes that point to it, and the order inside a layer is chosen to keep the edges short and
//! uncrossed. Joins and diamonds read cleanly, unlike the tree layout. Each connected component
//! is laid out on its own and the components stand side by side.

use std::collections::HashMap;

use egui::Pos2;
use petgraph::{csr::IndexType, Direction::Outgoing, EdgeType};
use serde::{Deserialize, Serialize};

use crate::{
    layouts::{hierarchical::Orientation, Layout, LayoutState},
    DisplayEdge, DisplayNode, Graph,
};

/// Rounds of ordering sweeps (down then up) per component.
const SWEEPS: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    /// Run only once unless reset via `GraphView::reset_layout` or by setting `triggered = false`.
    pub triggered: bool,
    /// Distance between layers. The Y step for `TopDown` and the X step for `LeftRight`.
    pub row_dist: f32,
    /// Distance between nodes of a layer. The X step for `TopDown` and the Y step for `LeftRight`.
    pub col_dist: f32,
    /// Layout orientation: the direction in which the edges point.
    pub orientation: Orientation,
}

impl Default for State {
    fn default() -> Self {
        Self {
            triggered: false,
            row_dist: 100.0,
            col_dist: 50.0,
            orientation: Orientation::TopDown,
        }
    }
}

impl LayoutState for State {}

#[derive(Debug, Default)]
pub struct Layered {
    state: State,
}

impl Layout<State> for Layered {
    fn next<N, E, Ty, Ix, Dn, De>(&mut self, g: &mut Graph<N, E, Ty, Ix, Dn, De>, _: &egui::Ui)
    where
        N: Clone,
        E: Clone,
        Ty: EdgeType,
        Ix: IndexType,
        Dn: DisplayNode<N, E, Ty, Ix>,
        De: DisplayEdge<N, E, Ty, Ix, Dn>,
    {
        if self.state.triggered {
            return;
        }
        let nodes: Vec<_> = g.g().node_indices().collect();
        let index: HashMap<_, usize> = nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        let mut edges = Vec::new();
        for n in &nodes {
            for m in g.g().neighbors_directed(*n, Outgoing) {
                edges.push((index[n], index[&m]));
            }
        }
        for (i, (layer, col)) in place(nodes.len(), &edges).into_iter().enumerate() {
            let (row, col) = (
                layer as f32 * self.state.row_dist,
                col * self.state.col_dist,
            );
            let loc = match self.state.orientation {
                Orientation::TopDown => Pos2::new(col, row),
                Orientation::LeftRight => Pos2::new(row, col),
            };
            g.g_mut()[nodes[i]].set_location(loc);
        }
        self.state.triggered = true;
    }

    fn state(&self) -> State {
        self.state.clone()
    }

    fn from_state(state: State) -> impl Layout<State> {
        Layered { state }
    }
}

/// The layer and the position in the layer (in node steps) of each of `n` nodes, for directed
/// `edges` between node numbers. The same input always gives the same result.
fn place(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, f32)> {
    let mut out = vec![(0, 0.0); n];
    let mut next_col = 0.0;
    for comp in components(n, edges) {
        let local: HashMap<usize, usize> = comp.iter().enumerate().map(|(i, v)| (*v, i)).collect();
        let es: Vec<(usize, usize)> = edges
            .iter()
            .filter_map(|(a, b)| Some((*local.get(a)?, *local.get(b)?)))
            .collect();
        let layers = layer_of(comp.len(), &es);
        let order = order_layers(comp.len(), &es, &layers);
        let width = order.iter().map(Vec::len).max().unwrap_or(1);
        for row in &order {
            // center a layer under the widest one
            let shift = (width - row.len()) as f32 / 2.0;
            for (i, v) in row.iter().enumerate() {
                out[comp[*v]] = (layers[*v], next_col + shift + i as f32);
            }
        }
        next_col += width as f32 + 1.0;
    }
    out
}

/// The connected components (ignoring the direction), each a sorted list of nodes, ordered by
/// their first node.
fn components(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut adj = vec![Vec::new(); n];
    for (a, b) in edges {
        adj[*a].push(*b);
        adj[*b].push(*a);
    }
    let mut seen = vec![false; n];
    let mut out = Vec::new();
    for start in 0..n {
        if seen[start] {
            continue;
        }
        let (mut comp, mut stack) = (Vec::new(), vec![start]);
        seen[start] = true;
        while let Some(v) = stack.pop() {
            comp.push(v);
            for w in &adj[v] {
                if !seen[*w] {
                    seen[*w] = true;
                    stack.push(*w);
                }
            }
        }
        comp.sort_unstable();
        out.push(comp);
    }
    out
}

/// The longest path from a source to each node. A cycle is broken at its lowest node.
fn layer_of(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut indeg = vec![0usize; n];
    let mut out_edges = vec![Vec::new(); n];
    for (a, b) in edges {
        if a != b {
            indeg[*b] += 1;
            out_edges[*a].push(*b);
        }
    }
    let (mut layer, mut done) = (vec![0usize; n], vec![false; n]);
    let mut queue: Vec<usize> = (0..n).filter(|v| indeg[*v] == 0).collect();
    let mut placed = 0;
    while placed < n {
        let Some(v) = queue.pop().or_else(|| (0..n).find(|v| !done[*v])) else {
            break;
        };
        if done[v] {
            continue;
        }
        done[v] = true;
        placed += 1;
        for w in &out_edges[v] {
            if done[*w] {
                continue;
            }
            layer[*w] = layer[*w].max(layer[v] + 1);
            indeg[*w] -= 1;
            if indeg[*w] == 0 {
                queue.push(*w);
            }
        }
    }
    layer
}

/// The nodes of each layer in an order that keeps the edges short: sweeps of the mean position of
/// the neighbours in the layer before (down) and after (up).
fn order_layers(n: usize, edges: &[(usize, usize)], layer: &[usize]) -> Vec<Vec<usize>> {
    let depth = layer.iter().max().map_or(0, |m| m + 1);
    let mut rows = vec![Vec::new(); depth];
    for v in 0..n {
        rows[layer[v]].push(v);
    }
    let (mut ins, mut outs) = (vec![Vec::new(); n], vec![Vec::new(); n]);
    for (a, b) in edges {
        outs[*a].push(*b);
        ins[*b].push(*a);
    }
    let mut pos = vec![0.0f32; n];
    let set_pos = |rows: &[Vec<usize>], pos: &mut [f32]| {
        for row in rows {
            for (i, v) in row.iter().enumerate() {
                pos[*v] = i as f32;
            }
        }
    };
    set_pos(&rows, &mut pos);
    for _ in 0..SWEEPS {
        for down in [true, false] {
            let idx: Vec<usize> = if down {
                (1..depth).collect()
            } else {
                (0..depth.saturating_sub(1)).rev().collect()
            };
            for l in idx {
                let nb = if down { &ins } else { &outs };
                let mut keyed: Vec<(f32, usize)> = rows[l]
                    .iter()
                    .map(|v| {
                        let ps: Vec<f32> = nb[*v].iter().map(|w| pos[*w]).collect();
                        let key = if ps.is_empty() {
                            pos[*v]
                        } else {
                            ps.iter().sum::<f32>() / ps.len() as f32
                        };
                        (key, *v)
                    })
                    .collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                rows[l] = keyed.into_iter().map(|(_, v)| v).collect();
                set_pos(&rows, &mut pos);
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_goes_down_a_layer_each() {
        let p = place(3, &[(0, 1), (1, 2)]);
        assert_eq!(p.iter().map(|x| x.0).collect::<Vec<_>>(), [0, 1, 2]);
    }

    #[test]
    fn a_node_stands_after_all_its_sources() {
        // 0 -> 1 -> 3, 0 -> 3, 2 -> 3: node 3 is in layer 2
        let p = place(4, &[(0, 1), (1, 3), (0, 3), (2, 3)]);
        assert_eq!((p[0].0, p[1].0, p[2].0, p[3].0), (0, 1, 0, 2));
    }

    #[test]
    fn components_stand_apart() {
        let p = place(4, &[(0, 1), (2, 3)]);
        assert!(p[2].1 > p[0].1.max(p[1].1));
    }

    #[test]
    fn a_cycle_terminates_and_is_deterministic() {
        let e = [(0, 1), (1, 2), (2, 0)];
        assert_eq!(place(3, &e), place(3, &e));
        let layers: Vec<usize> = place(3, &e).iter().map(|x| x.0).collect();
        assert_eq!(layers.iter().max(), Some(&2));
    }

    #[test]
    fn ordering_uncrosses_a_simple_cross() {
        // sources 0 and 1 point to 3 and 2 in the crossed order; the sweep removes the crossing
        let p = place(4, &[(0, 3), (1, 2)]);
        let col = |v: usize| p[v].1;
        assert!((col(0) < col(1)) == (col(3) < col(2)));
    }
}
