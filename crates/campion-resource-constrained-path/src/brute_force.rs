//! The oracle that tests compare the solvers with.
//!
//! [`elementary_paths`] lists every elementary path from the source to the sink, so it
//! serves on small instances. It reads the graph alone and ignores costs and resources,
//! so it shares nothing with the solvers. The checker then gives each path's cost or
//! rejects it as over budget, and the least cost it gives is the optimum:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_resource_constrained_path::Instance;
//! use campion_resource_constrained_path::brute_force::elementary_paths;
//!
//! // Node 0 reaches node 2 directly, or through node 1.
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let instance = Instance::new(graph, NodeId::new(0), NodeId::new(2), vec![], vec![], vec![4, 1, 1])?;
//!
//! assert_eq!(elementary_paths(&instance)?.len(), 2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, NodeId};

use crate::Instance;

/// The most edges that [`elementary_paths`] agrees to examine.
pub const MAX_PATH_STEPS: u64 = 1 << 20;

/// Returns every elementary path from the instance's source to its sink, each as its
/// edge ids in order, by depth-first search over the edges leaving each node. Parallel
/// edges give distinct paths. When the source is the sink, the only path is the empty
/// one.
///
/// Each edge examined is a step. Beyond [`MAX_PATH_STEPS`] steps it returns
/// [`TooManyPathSteps`].
pub fn elementary_paths(instance: &Instance) -> Result<Vec<Vec<EdgeId>>, TooManyPathSteps> {
    let graph = instance.graph();
    let (source, sink) = (instance.source(), instance.sink());
    if source == sink {
        return Ok(vec![Vec::new()]);
    }
    let mut paths = Vec::new();
    let mut path = Vec::new();
    let mut is_on_path = vec![false; graph.node_count() as usize];
    is_on_path[source.index()] = true;
    let mut frames = vec![Frame {
        node: source,
        next_arc: 0,
    }];
    let mut steps = 0_u64;
    while let Some(frame) = frames.last_mut() {
        let Some(&arc) = graph.out_arcs(frame.node).get(frame.next_arc) else {
            is_on_path[frame.node.index()] = false;
            frames.pop();
            path.pop();
            continue;
        };
        frame.next_arc += 1;
        steps += 1;
        if steps > MAX_PATH_STEPS {
            return Err(TooManyPathSteps);
        }
        let head = graph.head(arc);
        if is_on_path[head.index()] {
            continue;
        }
        path.push(arc.edge());
        if head == sink {
            paths.push(path.clone());
            path.pop();
            continue;
        }
        is_on_path[head.index()] = true;
        frames.push(Frame {
            node: head,
            next_arc: 0,
        });
    }
    Ok(paths)
}

/// A node on the current path and the position of the next edge to try from it.
struct Frame {
    node: NodeId,
    next_arc: usize,
}

/// The instance has too many paths for [`elementary_paths`] to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyPathSteps;

impl Display for TooManyPathSteps {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "listing the paths would examine more than {MAX_PATH_STEPS} edges"
        )
    }
}

impl Error for TooManyPathSteps {}
