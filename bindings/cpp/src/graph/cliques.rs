//! Maximal clique enumeration, the `campion::graph` part of the bridge for cliques.
//!
//! The cliques are collected in Rust, and a limit stops the enumeration through its
//! callback, so no C++ code runs inside it. Node ids cross as `uint32_t` values, and the
//! cliques arrive in the order the Rust callback receives them, so they match Rust's
//! exactly.

use std::ops::ControlFlow;

use campion_graph::maximal_cliques::enumerate;

impl ffi::MaximalCliques {
    /// Enumerates the maximal cliques of `graph`, stopping once it has `limit` of them.
    fn collect(graph: &campion_graph::Graph, limit: Option<usize>) -> Self {
        let mut found = Self {
            nodes: Vec::new(),
            offsets: vec![0],
        };
        if limit == Some(0) {
            return found;
        }
        let _ = enumerate(graph, |clique| {
            found.nodes.extend(clique.iter().map(|node| node.index() as u32));
            found.offsets.push(found.nodes.len());
            if Some(found.count()) == limit {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        found
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_graph_{0}"]
#[diplomat::attr(auto, namespace = "graph")]
pub mod ffi {
    use crate::graph::ffi::Graph;
    use crate::guarded;

    /// Why `maximal_cliques` returned no result. Every graph has one, so only a bug can
    /// cause this.
    pub enum CliqueError {
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Maximal cliques, each with its nodes in ascending order. Clique `i` is
    /// `nodes()[offsets()[i]]` up to, but not including, `nodes()[offsets()[i + 1]]`.
    #[diplomat::opaque]
    pub struct MaximalCliques {
        pub(super) nodes: Vec<u32>,
        pub(super) offsets: Vec<usize>,
    }

    impl MaximalCliques {
        /// The number of cliques.
        pub fn count(&self) -> usize {
            self.offsets.len() - 1
        }

        pub fn nodes<'a>(&'a self) -> &'a [u32] {
            &self.nodes
        }

        /// One offset per clique and one more, starting with 0.
        pub fn offsets<'a>(&'a self) -> &'a [usize] {
            &self.offsets
        }
    }

    /// Enumerates the maximal cliques of the simple graph underneath `graph` with Bron
    /// and Kerbosch's pivoting search over a degeneracy order, in the order the Rust
    /// enumeration finds them, and stops once it has `limit` of them, if `limit` is set.
    pub fn maximal_cliques(graph: &Graph, limit: Option<usize>) -> Result<Box<MaximalCliques>, CliqueError> {
        guarded(CliqueError::Panic, || {
            Ok(Box::new(MaximalCliques::collect(&graph.0, limit)))
        })
    }
}
