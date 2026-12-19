//! Proofs of maximum clique solves, checked with VeriPB, and the OPB model they refer
//! to.
//!
//! [`solve`] runs [`max_clique::solve`] and also writes the OPB model of the graph and a
//! VeriPB proof of the result, following Gocht, McCreesh and Nordström. The model
//! shares nothing with the solver, like the solution checker, so that a mistake in one
//! cannot hide behind a mistake in the other. Only [`Problem::MaxClique`] has proofs.
//!
//! # Sizes and the objective
//!
//! OPB minimises, so the model's objective is minus the number of nodes in the clique.
//! A clique of k nodes, which reports and run records give as the cost k, appears in the
//! proof as `soli … : -k ;`. A finished solve concludes `BOUNDS -k : id -k ;`, which
//! proves the clique optimal. A solve that a limit stops concludes
//! `BOUNDS -c : id -k ;`, where c is the number of colours of the initial DSATUR
//! colouring. It proves the bound that the solver reports: no clique has more than c
//! nodes.
//!
//! # Model
//!
//! `x{v}` is true when the clique holds node v, counting from 0, so node 1 of a DIMACS
//! file is `x0`. The objective is `min: -1 x0 -1 x1 … ;`. VeriPB numbers the
//! constraints from 1, one for each pair of nodes u < v that no edge joins, in
//! lexicographic order of the pairs: `1 ~xu 1 ~xv >= 1 ;`. Self-loops are inert and
//! parallel edges count as one. The header counts the variables and constraints.
//!
//! # Proofs
//!
//! A proof logs, in VeriPB's format 3.0:
//!
//! - every improving clique as `soli`, from the greedy clique to the last one the search
//!   found, with every node's literal;
//! - if the DSATUR colouring uses as many colours as the greedy clique has nodes, a
//!   `pol` that adds the at-most-one constraint of each colour class to the last
//!   solution's bound, which is a contradiction, and nothing else;
//! - otherwise, a unit `~x` for each node that the core numbers drop, in smallest-last
//!   order, and then the search: for each colour-bound prune, a `pol` that adds the
//!   at-most-one of each colour class left to the last solution's bound, and for each
//!   search node whose subtree closes, the RUP clause that its clique is not all
//!   true. The root's clause is the empty one, a contradiction;
//! - if a limit stopped the search, a `pol` that adds up the at-most-one of each class of
//!   the DSATUR colouring, over all nodes of the graph, which proves the lower bound -c;
//! - `conclusion BOUNDS`, as above.
//!
//! A class's at-most-one comes from its non-edges by Gocht et al.'s cutting planes: for
//! nodes v₁ … vₘ, the non-edge of v₁ and v₂, then, from the at-most-one Aₖ of the first
//! k nodes, Aₖ₊₁ = (Aₖ·(k−1) + Σⱼ≤ₖ non-edge(vⱼ, vₖ₊₁)) / k. Each prune's bound and the
//! clauses of a search node's children are deleted once the node's own clause holds.
//!
//! - S. Gocht, C. McCreesh and J. Nordström, Certifying solvers for clique and maximum
//!   common (connected) subgraph problems, CP 2020.
//!
//! # Example
//!
//! ```
//! use campion_clique::{Instance, Problem, proof};
//! use campion_core::Limits;
//! use campion_graph::Graph;
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 2.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3])?;
//! let instance = Instance::new(&graph, Problem::MaxClique);
//!
//! let (mut opb, mut log) = (Vec::new(), Vec::new());
//! let report = proof::solve(&instance, Limits::default(), &mut opb, &mut log)?;
//! assert_eq!(report.outcome.solution().unwrap().cost(), 3);
//! assert_eq!(
//!     String::from_utf8(opb)?,
//!     "* #variable= 4 #constraint= 2\n\
//!      min: -1 x0 -1 x1 -1 x2 -1 x3 ;\n\
//!      1 ~x0 1 ~x3 >= 1 ;\n\
//!      1 ~x1 1 ~x3 >= 1 ;\n"
//! );
//! assert_eq!(
//!     String::from_utf8(log)?,
//!     "pseudo-Boolean proof version 3.0\n\
//!      soli x0 x1 x2 ~x3 : -3 ;\n\
//!      pol 3 ~x2 + 1 + ~x1 + ;\n\
//!      output NONE ;\n\
//!      conclusion BOUNDS -3 : 4 -3 ;\n\
//!      end pseudo-Boolean proof ;\n"
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod encoding;
mod log;

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io::{self, Write};

use campion_core::Limits;

use crate::max_clique::{self, CliqueReport};
use crate::model::{Instance, Problem};
use encoding::Encoding;
use log::ProofLog;

/// Why [`solve`] returned no result.
///
/// After an error, what the writers hold is no proof: the caller discards both.
#[derive(Debug)]
pub enum ProofError {
    /// The instance asks a problem that has no proofs, which is any but
    /// [`Problem::MaxClique`]. Nothing was written.
    Unsupported(Problem),
    /// Writing failed.
    Io(io::Error),
}

impl Display for ProofError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(problem) => {
                let name = match problem {
                    Problem::MaxClique => "maximum clique",
                    Problem::MaxIndependentSet => "maximum independent set",
                    Problem::MinVertexCover => "minimum vertex cover",
                };
                write!(
                    formatter,
                    "{name} has no proof logging; proofs cover maximum clique only"
                )
            }
            Self::Io(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for ProofError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unsupported(_) => None,
            Self::Io(error) => Some(error),
        }
    }
}

impl From<io::Error> for ProofError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// [`max_clique::solve`] on the instance's graph, which also writes the OPB model of
/// the graph to `opb` and a VeriPB proof of the result to `proof`, as the [module
/// documentation](self) describes.
///
/// The solve itself is the one [`max_clique::solve`] runs: the same search, nodes and
/// result.
///
/// # Errors
///
/// Returns [`ProofError::Unsupported`] for any problem but [`Problem::MaxClique`],
/// before writing anything, and [`ProofError::Io`] if writing fails. After an error,
/// discard what the writers hold.
pub fn solve(
    instance: &Instance,
    limits: Limits,
    opb: impl Write,
    proof: impl Write,
) -> Result<CliqueReport, ProofError> {
    if instance.problem() != Problem::MaxClique {
        return Err(ProofError::Unsupported(instance.problem()));
    }
    let encoding = Encoding::new(instance.graph());
    encoding.write(opb)?;
    let mut log = ProofLog::start(&encoding, proof)?;
    let report = max_clique::solve_observed(instance.graph(), limits, &mut log);
    log.finish(&report.outcome)?;
    Ok(report)
}
