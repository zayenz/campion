//! The generator sources of the network family and the tests of its manifests, whose other
//! instances come from the graph family's generator sources.

use campion_graph::formats::edge;
use campion_graph::{Graph, Ratio};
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
