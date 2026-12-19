//! The proof log of a maximum clique solve: the steps it writes for each step of the
//! solver, as the [module documentation](super) describes.
//!
//! Each step refers to the *objective bound*, the constraint that the last `soli`
//! derived: the clique has more nodes than the incumbent. A colour-bound prune derives,
//! by one `pol`, the objective bound plus the at-most-one of each colour class left, and
//! keeps it until its search node closes. A closed search node derives the clause that
//! its clique is not all true. Under that clique, unit propagation sets false every node
//! that a non-edge, a dropped node's unit or an excluded branch's clause rules out, so
//! that only the candidates the prune left remain, and the prune's bound, or the
//! objective bound if nothing was pruned, then has too few literals left to hold.
//!
//! A node's clause is kept until its parent's clause is derived, and the root's clause
//! is the empty one, the contradiction that proves the incumbent optimal.
//!
//! A solve that a limit stops derives no contradiction. It concludes with the sum of the
//! at-most-ones of the initial colouring's classes, which bounds every clique by the number
//! of colours without the objective bound.

use std::io::{self, Write};
use std::mem;

use campion_core::Outcome;
use campion_graph::NodeId;
use campion_graph::colouring::Colouring;
use campion_proof::{Bound, Conclusion, ConstraintId, Literal, Pol, ProofWriter};

use super::encoding::{Encoding, Variable};
use crate::max_clique::{ColouredNode, SearchObserver};

/// The proof log of one solve, which the solver tells each step as its
/// [`SearchObserver`].
///
/// The first write that fails stops the log, and [`finish`](Self::finish) returns its
/// error. The search goes on without it.
pub(super) struct ProofLog<'a, W: Write> {
    writer: ProofWriter<W>,
    encoding: &'a Encoding,
    /// The node of the graph at each position of the search order.
    originals: Vec<NodeId>,
    /// The constraint that the last `soli` derived, once the greedy clique is logged.
    objective_bound: Option<ConstraintId>,
    /// The bound of the last colour-bound prune, until its search node closes.
    pending_bound: Option<ConstraintId>,
    /// The clauses of the closed search nodes whose parent is still open, indexed by the
    /// size of their clique.
    backtracks_by_depth: Vec<Vec<ConstraintId>>,
    /// The contradiction that the colouring or the root's clause derived.
    contradiction: Option<ConstraintId>,
    error: Option<io::Error>,
}

impl<'a, W: Write> ProofLog<'a, W> {
    /// Writes the proof's header to `out`, for the model of `encoding`.
    pub(super) fn start(encoding: &'a Encoding, out: W) -> io::Result<Self> {
        Ok(Self {
            writer: ProofWriter::new(out, encoding.constraint_count())?,
            encoding,
            originals: Vec::new(),
            objective_bound: None,
            pending_bound: None,
            backtracks_by_depth: Vec::new(),
            contradiction: None,
            error: None,
        })
    }

    /// Writes the conclusion for the solve's `outcome` and flushes the proof, or returns
    /// the first error the log met.
    pub(super) fn finish(mut self, outcome: &Outcome<i64, Vec<NodeId>, Option<Colouring>>) -> io::Result<()> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let conclusion = match outcome {
            Outcome::Optimal { solution: clique, .. } => {
                let value = Bound::Value(-i128::from(clique.cost()));
                Conclusion::Bounds {
                    lower: value,
                    hint: self
                        .contradiction
                        .expect("a finished solve refutes every larger clique"),
                    upper: value,
                }
            }
            Outcome::Feasible {
                solution: clique,
                bound,
            } => {
                let colouring = bound
                    .as_ref()
                    .and_then(|bound| bound.witness.as_ref())
                    .expect("a stopped solve has the initial colouring as its witness");
                Conclusion::Bounds {
                    lower: Bound::Value(-i128::from(colouring.colour_count)),
                    hint: self.writer.pol(&self.colour_count_bound(colouring))?,
                    upper: Bound::Value(-i128::from(clique.cost())),
                }
            }
            Outcome::Infeasible | Outcome::Unknown { .. } => {
                unreachable!("the greedy clique gives every solve a clique")
            }
        };
        self.writer.finish(conclusion)?;
        Ok(())
    }

    /// Runs `step` unless an earlier step failed, and keeps its error.
    fn attempt(&mut self, step: impl FnOnce(&mut Self) -> io::Result<()>) {
        if self.error.is_none()
            && let Err(error) = step(self)
        {
            self.error = Some(error);
        }
    }

    /// Logs `clique`, of nodes of the graph, as a solution at minus its size.
    fn log_clique(&mut self, clique: &[NodeId]) -> io::Result<()> {
        let mut is_member = vec![false; self.encoding.node_count() as usize];
        for node in clique {
            is_member[node.index()] = true;
        }
        let literals = is_member.iter().enumerate().map(|(index, &is_member)| Literal {
            variable: Variable(NodeId::new(index as u32)),
            negated: !is_member,
        });
        let value = -(clique.len() as i128);
        self.objective_bound = Some(self.writer.log_improving_solution(literals, value)?);
        Ok(())
    }

    /// Derives the contradiction that `colouring`, with as many colours as the incumbent
    /// has nodes, proves.
    fn refute_by_colouring(&mut self, colouring: &Colouring) -> io::Result<()> {
        let bound = self.colour_bound(&colour_classes(colouring));
        self.contradiction = Some(self.writer.pol(&bound)?);
        Ok(())
    }

    /// Derives the unit `~x` of each node of `dropped`, in smallest-last order. A node's
    /// core number is below the incumbent's size and bounds its neighbours after it,
    /// while the units set those before it false, so the node and its possible neighbours
    /// are too few for the objective bound.
    fn exclude_dropped(&mut self, dropped: &[NodeId]) -> io::Result<()> {
        for &node in dropped {
            self.writer.rup([(1, Literal::negative(Variable(node)))], 1)?;
        }
        Ok(())
    }

    /// Derives the bound of a prune that leaves the candidates `remaining`, of search
    /// positions in colouring order.
    fn bound_by_colours(&mut self, remaining: &[ColouredNode]) -> io::Result<()> {
        let classes: Vec<Vec<NodeId>> = remaining
            .chunk_by(|first, second| first.colour == second.colour)
            .map(|class| {
                class
                    .iter()
                    .map(|coloured| self.originals[coloured.node.index()])
                    .collect()
            })
            .collect();
        let bound = self.colour_bound(&classes);
        self.pending_bound = Some(self.writer.pol(&bound)?);
        Ok(())
    }

    /// Derives the clause that the search node of `clique`, of search positions, closes
    /// with, then deletes the prune's bound and its children's clauses, which it no
    /// longer needs.
    fn backtrack(&mut self, clique: &[NodeId]) -> io::Result<()> {
        let terms = clique
            .iter()
            .map(|node| (1, Literal::negative(Variable(self.originals[node.index()]))));
        let clause = self.writer.rup(terms, 1)?;
        let depth = clique.len();
        let children = self
            .backtracks_by_depth
            .get_mut(depth + 1)
            .map(mem::take)
            .unwrap_or_default();
        self.writer
            .delete(self.pending_bound.take().into_iter().chain(children))?;
        if depth == 0 {
            self.contradiction = Some(clause);
        } else {
            if self.backtracks_by_depth.len() <= depth {
                self.backtracks_by_depth.resize_with(depth + 1, Vec::new);
            }
            self.backtracks_by_depth[depth].push(clause);
        }
        Ok(())
    }

    /// Returns the objective bound plus the at-most-one of each of `classes`: the nodes
    /// outside the classes number more than the incumbent's size less the classes'
    /// number.
    fn colour_bound(&self, classes: &[Vec<NodeId>]) -> Pol {
        let objective_bound = self.objective_bound.expect("the greedy clique is logged first");
        classes.iter().fold(Pol::from(objective_bound), |sum, class| {
            sum.plus(self.at_most_one(class))
        })
    }

    /// Returns the derivation of `Σ ~x >= |class| - 1` over a class of pairwise
    /// non-adjacent nodes, by Gocht et al.'s cutting planes from their non-edges, or
    /// the literal axiom of a class of one node.
    fn at_most_one(&self, class: &[NodeId]) -> Pol {
        let (&first, rest) = class.split_first().expect("a colour class has a node");
        let Some((&second, rest)) = rest.split_first() else {
            return Pol::axiom(Literal::negative(Variable(first)));
        };
        let mut derivation = Pol::from(self.encoding.non_edge(first, second));
        for (index, &next) in rest.iter().enumerate() {
            // From the at-most-one of the first `summed` nodes to the next one's.
            let summed = index + 2;
            derivation = class[..summed]
                .iter()
                .fold(derivation.times(summed as u128 - 1), |sum, &member| {
                    sum.plus(self.encoding.non_edge(member, next))
                })
                .divided_by(summed as u128);
        }
        derivation
    }

    /// Returns the sum of the at-most-ones of the classes of `colouring`,
    /// `Σ ~x >= n - c` over all n nodes for c colours, which bounds the objective by -c.
    fn colour_count_bound(&self, colouring: &Colouring) -> Pol {
        colour_classes(colouring)
            .iter()
            .map(|class| self.at_most_one(class))
            .reduce(Pol::plus)
            .expect("a solve that searches has a node")
    }
}

/// Returns the nodes of each colour of `colouring`.
fn colour_classes(colouring: &Colouring) -> Vec<Vec<NodeId>> {
    let mut classes = vec![Vec::new(); colouring.colour_count as usize];
    for (index, &colour) in colouring.colours.iter().enumerate() {
        classes[colour as usize].push(NodeId::new(index as u32));
    }
    classes
}

impl<W: Write> SearchObserver for ProofLog<'_, W> {
    fn incumbent_found(&mut self, clique: &[NodeId]) {
        self.attempt(|log| log.log_clique(clique));
    }

    fn settled_by_colouring(&mut self, colouring: &Colouring) {
        self.attempt(|log| log.refute_by_colouring(colouring));
    }

    fn search_ordered(&mut self, dropped: &[NodeId], originals: &[NodeId]) {
        self.originals = originals.to_vec();
        self.attempt(|log| log.exclude_dropped(dropped));
    }

    fn improved(&mut self, clique: &[NodeId]) {
        let clique: Vec<NodeId> = clique.iter().map(|node| self.originals[node.index()]).collect();
        self.attempt(|log| log.log_clique(&clique));
    }

    fn pruned(&mut self, remaining: &[ColouredNode]) {
        self.attempt(|log| log.bound_by_colours(remaining));
    }

    fn closed(&mut self, clique: &[NodeId]) {
        self.attempt(|log| log.backtrack(clique));
    }
}
