//! The A* heuristic from a road network's node coordinates.

use campion_graph::{Digraph, NodeId};
use gecode_iris::{Params, iris};

/// Reads a DIMACS `.co` file, as `co.iris` describes, into each node's x and y.
///
/// # Panics
///
/// If the file breaks the layout, or does not list the nodes in order.
pub fn read(input: &[u8]) -> Vec<[i64; 2]> {
    let spec = iris!(file = "benches/road_networks/co.iris");
    let data = spec
        .read(input, "dimacs-co", &Params::new())
        .unwrap_or_else(|failure| panic!("the coordinates do not read: {failure}"));
    let column = |name: &str| data.ints(name, &[]).expect("the spec defines it on every line");
    let (nodes, xs, ys) = (column("node"), column("x"), column("y"));
    let node_count = data.int("node_count").expect("the spec defines the node count") as usize;
    let in_order = nodes.len() == node_count && nodes.iter().zip(1..).all(|(&node, id)| node == id);
    assert!(in_order, "the coordinates list each node once, in order");
    xs.iter().zip(ys).map(|(&x, &y)| [x, y]).collect()
}

/// A lower bound on the distance between two nodes: their straight-line distance times
/// the least weight per unit of distance over all arcs.
///
/// The bound is consistent in exact arithmetic, because the straight-line distance obeys
/// the triangle inequality and no arc is shorter than its scaled length. Rounding down to
/// integers keeps it so, since the weights are integers. The scale is reduced by a millionth
/// to absorb floating-point error, and `AStarWorkspace` checks every arc before it searches.
pub struct CoordinateHeuristic {
    /// Each node's position, with x scaled by the cosine of the mean latitude, so that a unit
    /// of x and a unit of y are about as long.
    points: Vec<[f64; 2]>,
    /// The least weight per unit of straight-line distance over all arcs between distinct
    /// points.
    scale: f64,
}

impl CoordinateHeuristic {
    /// Prepares the heuristic for `graph`, whose nodes have the longitude and latitude
    /// `coordinates`, in millionths of a degree.
    pub fn new(graph: &Digraph, weights: &[i64], coordinates: &[[i64; 2]]) -> Self {
        assert_eq!(
            coordinates.len(),
            graph.node_count() as usize,
            "each node has coordinates"
        );
        let mean_latitude = coordinates.iter().map(|&[_, y]| y as f64).sum::<f64>() / coordinates.len() as f64;
        let x_scale = (mean_latitude * 1e-6).to_radians().cos();
        let points = coordinates
            .iter()
            .map(|&[x, y]| [x as f64 * x_scale, y as f64])
            .collect();
        let mut heuristic = Self { points, scale: 0.0 };
        let least_ratio = graph
            .edges()
            .iter()
            .zip(weights)
            .filter_map(|(&[tail, head], &weight)| {
                let length = heuristic.length(tail, head);
                (length > 0.0).then_some(weight as f64 / length)
            })
            .fold(f64::INFINITY, f64::min);
        heuristic.scale = least_ratio * (1.0 - 1e-6);
        heuristic
    }

    /// Returns the weight per unit of straight-line distance that the bound assumes.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Writes into `heuristic` each node's lower bound on its distance to `target`.
    pub fn fill_toward(&self, target: NodeId, heuristic: &mut [i64]) {
        for (node, value) in heuristic.iter_mut().enumerate() {
            *value = (self.scale * self.length(NodeId::new(node as u32), target)).floor() as i64;
        }
    }

    /// Returns the straight-line distance between two nodes.
    fn length(&self, from: NodeId, to: NodeId) -> f64 {
        let [x0, y0] = self.points[from.index()];
        let [x1, y1] = self.points[to.index()];
        (x1 - x0).hypot(y1 - y0)
    }
}
