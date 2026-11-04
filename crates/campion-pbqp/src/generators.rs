//! Seeded instance generators, shared by tests and benchmarks.
//!
//! The same parameters and seed give the same instance on every platform and
//! in every release, because the generators carry their own small random
//! number generator rather than depend on a library's stream.
//!
//! ```
//! use campion_pbqp::generators::{Uniform, uniform};
//!
//! let parameters = Uniform {
//!     nodes: 6,
//!     max_options: 4,
//!     edge_percent: 50,
//!     forbidden_percent: 10,
//!     max_magnitude: 100,
//! };
//! let instance = uniform(&parameters, 42, |draw| draw)?;
//! assert_eq!(instance.node_count(), 6);
//! assert_eq!(instance, uniform(&parameters, 42, |draw| draw)?);
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use campion_core::Cost;

use crate::builder::BuildError;
use crate::model::{Instance, NodeId};

/// The parameters of [`uniform`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Uniform {
    /// The number of nodes.
    pub nodes: usize,
    /// The largest domain. Each node draws its domain size from one to this.
    pub max_options: usize,
    /// The chance, in percent, that a pair of nodes has an edge.
    pub edge_percent: u32,
    /// The chance, in percent, that a cost is forbidden.
    pub forbidden_percent: u32,
    /// The largest absolute value of a draw.
    pub max_magnitude: u32,
}

/// Generates an instance with independent, uniformly drawn costs.
///
/// Each finite cost is `to_cost` of an integer draw between `-max_magnitude`
/// and `max_magnitude`. The choice of `to_cost` sets the cost type and scale.
/// An `f64` scale such as `draw / 8.0` keeps every sum exact, and one such as
/// `draw / 10.0` exercises rounding.
///
/// Returns the builder's error if the parameters give an unusable instance,
/// such as [`BuildError::EmptyDomain`] when `max_options` is zero.
pub fn uniform<C: Cost>(
    parameters: &Uniform,
    seed: u64,
    to_cost: impl Fn(i64) -> C,
) -> Result<Instance<C>, BuildError> {
    let mut random = SplitMix64 { state: seed };
    let draw_costs = |random: &mut SplitMix64, count: usize| -> Vec<C> {
        (0..count)
            .map(|_| {
                if random.is_chosen(parameters.forbidden_percent) {
                    C::INFINITY
                } else {
                    to_cost(random.magnitude_up_to(parameters.max_magnitude))
                }
            })
            .collect()
    };

    let mut builder = Instance::builder();
    let mut domain_sizes = Vec::with_capacity(parameters.nodes);
    for _ in 0..parameters.nodes {
        let domain_size = random.domain_size_up_to(parameters.max_options);
        domain_sizes.push(domain_size);
        builder.add_node(draw_costs(&mut random, domain_size))?;
    }
    for first in 0..parameters.nodes {
        for second in first + 1..parameters.nodes {
            if !random.is_chosen(parameters.edge_percent) {
                continue;
            }
            let (rows, cols) = (domain_sizes[first], domain_sizes[second]);
            let matrix = builder.add_matrix(rows, cols, draw_costs(&mut random, rows * cols))?;
            builder.add_edge(NodeId::new(first), NodeId::new(second), matrix)?;
        }
    }
    builder.build()
}

/// The SplitMix64 generator of Steele, Lea and Flood (OOPSLA 2014).
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Returns a value below `bound`. The modulo bias is far too small to
    /// matter for the bounds that generators use.
    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn is_chosen(&mut self, percent: u32) -> bool {
        self.below(100) < u64::from(percent)
    }

    /// Returns a size from one to `max`, or zero if `max` is zero.
    fn domain_size_up_to(&mut self, max: usize) -> usize {
        if max == 0 {
            return 0;
        }
        self.below(max as u64) as usize + 1
    }

    fn magnitude_up_to(&mut self, max: u32) -> i64 {
        let max = i64::from(max);
        self.below(2 * max as u64 + 1) as i64 - max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Uniform = Uniform {
        nodes: 5,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 20,
        max_magnitude: 9,
    };

    #[test]
    fn a_seed_repeats_its_instance() {
        let draw = |draw| draw;
        assert_eq!(uniform(&SMALL, 7, draw), uniform(&SMALL, 7, draw));
        assert_ne!(uniform(&SMALL, 7, draw), uniform(&SMALL, 8, draw));
    }

    #[test]
    fn the_random_stream_is_stable() {
        let mut random = SplitMix64 { state: 1234567 };
        assert_eq!(random.next(), 6457827717110365317);
        assert_eq!(random.next(), 3203168211198807973);
    }

    #[test]
    fn parameters_bound_the_instance() {
        let instance = uniform(&SMALL, 3, |draw| draw).unwrap();
        assert_eq!(instance.node_count(), 5);
        for node in instance.nodes() {
            let costs = instance.vector(node.original_costs());
            assert!((1..=3).contains(&costs.len()));
            assert!(costs.iter().all(|&cost| cost == i64::MAX || cost.abs() <= 9));
        }
    }

    #[test]
    fn percentages_reach_their_extremes() {
        let complete = Uniform {
            edge_percent: 100,
            forbidden_percent: 0,
            ..SMALL
        };
        let instance = uniform(&complete, 3, |draw| draw).unwrap();
        assert_eq!(instance.edge_count(), 10);
        assert!(instance.nodes().iter().all(|node| {
            let costs = instance.vector(node.original_costs());
            costs.iter().all(|&cost| cost != i64::MAX)
        }));

        let forbidden = Uniform {
            edge_percent: 0,
            forbidden_percent: 100,
            ..SMALL
        };
        let instance = uniform(&forbidden, 3, |draw| draw).unwrap();
        assert_eq!(instance.edge_count(), 0);
    }

    #[test]
    fn no_options_is_a_builder_error() {
        let empty = Uniform {
            max_options: 0,
            ..SMALL
        };
        assert_eq!(uniform(&empty, 3, |draw| draw), Err(BuildError::EmptyDomain));
    }
}
