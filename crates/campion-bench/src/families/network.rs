//! The generator sources of the network family, the largest component of a fetched graph,
//! and the tests of its manifests, whose other instances come from the graph family's
//! generator sources.

use campion_graph::formats::{self, edge};
use campion_graph::{Graph, Ratio, components};
use campion_network::generators::planted_partition;
use serde::Deserialize;

#[cfg(test)]
mod tests;

/// The seed and parameters of a
/// [`planted_partition`] graph. Each probability is a pair, numerator and denominator.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPlantedPartition {
    seed: u64,
    sizes: Vec<u32>,
    within: [i64; 2],
    between: [i64; 2],
}

impl GeneratedPlantedPartition {
    /// Generates the graph and returns its `p edge` file, with no weights, or the reason
    /// the parameters give no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let graph = self.graph()?;
        let mut file = Vec::new();
        edge::write_unweighted(&graph, &mut file).expect("writing to a vector cannot fail");
        Ok(file)
    }

    pub(super) fn graph(&self) -> Result<Graph, String> {
        let ratio = |[numerator, denominator]: [i64; 2]| {
            Ratio::new(i128::from(numerator), i128::from(denominator))
                .ok_or_else(|| format!("{numerator}/{denominator} is not a probability"))
        };
        let planted = planted_partition(&self.sizes, ratio(self.within)?, ratio(self.between)?, self.seed)
            .map_err(|error| error.to_string())?;
        Ok(planted.graph)
    }
}

/// A fetched graph file whose largest connected component is the instance, for the
/// distance measures, which need a connected graph.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LargestComponent {
    /// A URL of the whole graph for `curl` to fetch.
    pub url: String,
    /// The lower-case hex SHA-256 of the whole graph's file as fetched.
    pub sha256: String,
    /// The whole graph's file name, whose suffixes tell its layout and compression.
    pub file: String,
}

impl LargestComponent {
    /// Reads the whole graph from the decompressed `bytes` of a file in `format`, and
    /// returns the `p edge` file of its largest component, with no weights. The tie
    /// between components of equal size goes to the one with the lowest node. Its nodes
    /// keep their order, numbered from one, and its edges, parallel edges and self-loops
    /// included, keep the input order.
    pub fn extract(&self, format: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let graph = formats::read_graph(format, bytes).map_err(|error| error.to_string())?;
        let component = largest_component(&graph);
        let mut file = Vec::new();
        edge::write_unweighted(&component, &mut file).expect("writing to a vector cannot fail");
        Ok(file)
    }
}

/// Returns the subgraph of `graph` induced by its largest component, as
/// [`LargestComponent::extract`] picks and numbers it.
fn largest_component(graph: &Graph) -> Graph {
    let components = components(graph);
    let mut sizes = vec![0_u32; components.count as usize];
    for &label in &components.labels {
        sizes[label as usize] += 1;
    }
    // `max_by_key` keeps the last of equal sizes, so the labels run in reverse to keep the
    // lowest, which is the component of the lowest node.
    let Some(largest) = (0..components.count).rev().max_by_key(|&label| sizes[label as usize]) else {
        // A graph without nodes has no component, and is its own result.
        return graph.clone();
    };

    let mut renumbered = vec![None; components.labels.len()];
    let mut nodes = 0;
    for (node, &label) in components.labels.iter().enumerate() {
        if label == largest {
            renumbered[node] = Some(nodes);
            nodes += 1;
        }
    }
    let (sources, targets): (Vec<u32>, Vec<u32>) = graph
        .edges()
        .iter()
        .filter_map(|[first, second]| Some((renumbered[first.index()]?, renumbered[second.index()]?)))
        .unzip();
    Graph::from_edges(nodes, &sources, &targets).expect("the renumbered ends are below the node count")
}
