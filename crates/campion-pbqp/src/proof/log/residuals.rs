//! The residuals of the propagating node's D and the deaths of the removed
//! options, which keep D clean, as the [log's documentation](super)
//! describes, with an undo trail that follows DFS.
//!
//! The residual of a variable is its objective coefficient minus its
//! coefficient in D. D is clean when every variable that the node's
//! decisions P leave unassigned has a non-negative residual. Then C = D + S
//! refutes, on its own, every option whose c₀ plus reparametrised cost
//! reaches the top, so a removal by the bound is a RUP step with C as its
//! only hint.
//!
//! The kernel keeps every reparametrised cost over live options
//! non-negative, so only a removed option, or a `y` with a removed option, can
//! go negative. Before each new D, [`Residuals::cancellations`] adds the
//! constraint multiples that make those residuals non-negative again:
//!
//! - a removed option's row or column, raised by its `at_most` marginal
//!   times the row's largest deficit, which lowers the option's own residual
//!   by as much;
//! - then each removed option with a deficit, by its [`Death`]: nothing if
//!   P sets it false, its node's `at_most` exactly-one times the largest
//!   deficit among the options that an assignment of the node removed, and
//!   otherwise its clause times its deficit.
//!
//! None changes c₀ plus the residuals of the true literals of P, so the bound
//! that C proves stays the same. An option is clean when it is removed,
//! since it was live, so only the rows, columns and options that a move
//! touched since the last D can need a cancellation.
//!
//! The residuals of literals that P assigns are not kept exact: a clause's
//! cancellation also changes the residuals of its path literals, which stay
//! assigned until DFS undoes past them and the trail with them.

use std::collections::{BTreeMap, BTreeSet};

use campion_core::Cost;
use campion_proof::ConstraintId;

use super::Multiplied;
use crate::model::NodeId;
use crate::proof::encoding::{Encoding, Layout};

/// Why a removed option is false under the decisions P of the node that
/// removed it and every node below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Death {
    /// A decision of P removed it, so ¬P assigns its literal.
    Path,
    /// A decision of P assigned another option of `node`, whose `at_most`
    /// exactly-one sets it false.
    Sibling { node: NodeId },
    /// A clause ¬P' ∨ ¬x with P' ⊆ P, a unit at the root, or the model's unit
    /// of a forbidden option.
    Clause(ConstraintId),
}

impl Death {
    /// Returns the constraint that sets the option false under P, or `None`
    /// if ¬P assigns it.
    pub(super) fn reason(self, layout: &Layout) -> Option<ConstraintId> {
        match self {
            Self::Path => None,
            Self::Sibling { node } => Some(layout.exactly_one(node).at_most),
            Self::Clause(id) => Some(id),
        }
    }
}

/// The death of every removed option, `None` for a live one.
pub(super) struct Deaths(Vec<Vec<Option<Death>>>);

impl Deaths {
    pub(super) fn new(encoding: &Encoding<'_>) -> Self {
        let instance = encoding.instance;
        let nodes = (0..instance.node_count()).map(|node| vec![None; instance.domain_size(NodeId::new(node))]);
        Self(nodes.collect())
    }

    pub(super) fn get(&self, node: NodeId, option: usize) -> Option<Death> {
        self.0[node.index()][option]
    }

    /// Records that `option` of `node` was removed, which `trail` undoes.
    pub(super) fn record(&mut self, node: NodeId, option: usize, death: Death, trail: &mut Trail) {
        let slot = &mut self.0[node.index()][option];
        debug_assert!(slot.is_none(), "an option is removed once");
        *slot = Some(death);
        trail.0.push(Undo::Death { node, option });
    }

    /// Returns whether every option of `node` is removed.
    pub(super) fn is_wiped_out(&self, node: NodeId) -> bool {
        self.0[node.index()].iter().all(Option::is_some)
    }

    /// Returns the deaths of the options of `node`, `None` for a live one.
    pub(super) fn of(&self, node: NodeId) -> impl Iterator<Item = Option<Death>> + '_ {
        self.0[node.index()].iter().copied()
    }
}

/// The residual of every variable in D, kept in i128 like D itself.
pub(super) struct Residuals {
    pairs: Vec<PairResiduals>,
    /// Each option's residual before what its node moved into c₀: its cost
    /// less its node's shift, 0 for a forbidden option, plus its Δ and its
    /// clause's cancellations.
    options: Vec<Vec<i128>>,
    /// The net amount moved from each node into c₀, its exactly-one's net
    /// multiplier, which every option's residual subtracts.
    projected: Vec<i128>,
}

impl Residuals {
    /// Returns the residuals of D₀: the normalised costs.
    pub(super) fn new(encoding: &Encoding<'_>, node_shifts: &[i128]) -> Self {
        let instance = encoding.instance;
        let options = instance
            .nodes()
            .iter()
            .zip(node_shifts)
            .map(|(node, &shift)| {
                let costs = instance.vector(node.original_costs());
                let finite = |cost: i64| if cost.is_infinite() { 0 } else { i128::from(cost) };
                costs.iter().map(|&cost| finite(cost) - shift).collect()
            })
            .collect();
        Self {
            pairs: (0..encoding.pairs.len())
                .map(|index| PairResiduals::new(encoding, index))
                .collect(),
            options,
            projected: vec![0; instance.node_count()],
        }
    }

    /// Takes in a kernel move of `amount` on `multiplied`, which `trail`
    /// undoes.
    pub(super) fn record(&mut self, multiplied: Multiplied, amount: i128, trail: &mut Trail) {
        match multiplied {
            Multiplied::ExactlyOne { node } => {
                trail.0.push(Undo::Projected {
                    node,
                    old: self.projected[node],
                });
                self.projected[node] += amount;
            }
            Multiplied::Marginal { pair, side, option } => {
                let residuals = self
                    .pairs
                    .get_mut(pair)
                    .expect("only RII and RM create edges, and the log refuses both before any move");
                let node = residuals.nodes[side];
                trail.0.push(Undo::Delta {
                    pair,
                    side,
                    option,
                    old: residuals.deltas[side][option],
                });
                residuals.deltas[side][option] += amount;
                self.raise_option(node, option, amount, trail);
            }
            Multiplied::Reason { .. } => unreachable!("a move multiplies a model constraint"),
        }
    }

    /// Returns the cancellations that make D clean again after the moves on
    /// `touched` since D was last clean, and takes them in. Each is a
    /// constraint and its multiplier as a move: a marginal's negative
    /// multiplier stands for its `at_most` constraint.
    pub(super) fn cancellations(
        &mut self,
        touched: impl IntoIterator<Item = Multiplied>,
        deaths: &Deaths,
        trail: &mut Trail,
    ) -> Vec<(Multiplied, i128)> {
        let (lines, mut options) = self.candidates(touched, deaths);
        let mut terms = Vec::new();
        for (pair, side, option) in lines {
            let lowest = self.pairs[pair].line(side, option).map(|(_, residual)| residual).min();
            if let Some(lowest) = lowest.filter(|&lowest| lowest < 0) {
                let multiplied = Multiplied::Marginal { pair, side, option };
                self.record(multiplied, lowest, trail);
                terms.push((multiplied, lowest));
                options.insert((self.pairs[pair].nodes[side], option));
            }
        }
        // Decision siblings share their node's exactly-one, so each node
        // cancels its largest deficit once.
        let mut siblings: BTreeMap<NodeId, i128> = BTreeMap::new();
        for (node, option) in options {
            let deficit = -self.option(node, option);
            if deficit <= 0 {
                continue;
            }
            match deaths
                .get(node, option)
                .expect("only removed options can have a deficit")
            {
                Death::Path => {}
                Death::Sibling { node } => {
                    let largest = siblings.entry(node).or_default();
                    *largest = (*largest).max(deficit);
                }
                Death::Clause(id) => {
                    self.raise_option(node, option, deficit, trail);
                    terms.push((Multiplied::Reason { id }, deficit));
                }
            }
        }
        for (node, deficit) in siblings {
            let multiplied = Multiplied::ExactlyOne { node: node.index() };
            self.record(multiplied, -deficit, trail);
            terms.push((multiplied, -deficit));
        }
        debug_assert!(self.is_clean(deaths), "the cancellations leave D clean");
        terms
    }

    /// Returns the rows and columns of removed options and the removed
    /// options, whose residuals a move on `touched` may have made negative.
    fn candidates(
        &self,
        touched: impl IntoIterator<Item = Multiplied>,
        deaths: &Deaths,
    ) -> (BTreeSet<Line>, BTreeSet<(NodeId, usize)>) {
        let (mut lines, mut options) = (BTreeSet::new(), BTreeSet::new());
        for multiplied in touched {
            match multiplied {
                Multiplied::ExactlyOne { node } => {
                    let node = NodeId::new(node);
                    let removed = deaths.of(node).enumerate().filter(|(_, death)| death.is_some());
                    options.extend(removed.map(|(option, _)| (node, option)));
                }
                Multiplied::Marginal { pair, side, option } => {
                    let residuals = &self.pairs[pair];
                    let node = residuals.nodes[side];
                    if deaths.get(node, option).is_some() {
                        lines.insert((pair, side, option));
                        options.insert((node, option));
                    }
                    let partner = residuals.nodes[1 - side];
                    for (other, _) in residuals.line(side, option) {
                        if deaths.get(partner, other).is_some() {
                            lines.insert((pair, 1 - side, other));
                        }
                    }
                }
                Multiplied::Reason { .. } => unreachable!("only the cancellations multiply a reason"),
            }
        }
        (lines, options)
    }

    /// Returns the residual of `option` of `node`.
    fn option(&self, node: NodeId, option: usize) -> i128 {
        self.options[node.index()][option] - self.projected[node.index()]
    }

    /// Raises the residual of `option` of `node` by `amount`, which `trail`
    /// undoes.
    fn raise_option(&mut self, node: NodeId, option: usize, amount: i128, trail: &mut Trail) {
        let residual = &mut self.options[node.index()][option];
        trail.0.push(Undo::Option {
            node,
            option,
            old: *residual,
        });
        *residual += amount;
    }

    /// Returns whether every `y` and every option that P does not set false
    /// has a non-negative residual.
    fn is_clean(&self, deaths: &Deaths) -> bool {
        let entries = self
            .pairs
            .iter()
            .all(|pair| (0..pair.deltas[0].len()).all(|row| pair.line(0, row).all(|(_, residual)| residual >= 0)));
        let options = self.options.iter().enumerate().all(|(node, options)| {
            let node = NodeId::new(node);
            (0..options.len())
                .all(|option| self.option(node, option) >= 0 || deaths.get(node, option) == Some(Death::Path))
        });
        entries && options
    }
}

/// A row or column of a pair: the pair, the side of its node and the option.
type Line = (usize, usize, usize);

/// The residuals of one node pair's `y` variables.
struct PairResiduals {
    /// The pair's first and second node.
    nodes: [NodeId; 2],
    cols: usize,
    /// The summed table less its shift, row-major, `None` where the pair is
    /// forbidden.
    costs: Vec<Option<i128>>,
    /// The Δ of the pair at its first and its second node, per option.
    deltas: [Vec<i128>; 2],
}

impl PairResiduals {
    fn new(encoding: &Encoding<'_>, index: usize) -> Self {
        let pair = &encoding.pairs[index];
        let shift = i128::from(pair.shift());
        let costs = (0..pair.rows())
            .flat_map(|row| (0..pair.cols()).map(move |col| (row, col)))
            .map(|(row, col)| {
                let cost = pair.cost(row, col);
                (!cost.is_infinite()).then(|| i128::from(cost) - shift)
            })
            .collect();
        Self {
            nodes: [pair.first, pair.second],
            cols: pair.cols(),
            costs,
            deltas: [vec![0; pair.rows()], vec![0; pair.cols()]],
        }
    }

    /// Returns the finite entries of the row (side 0) or column (side 1) of
    /// `option`, each as the partner's option and the entry's residual,
    /// C̃ − Δ₁(a) − Δ₂(b).
    fn line(&self, side: usize, option: usize) -> impl Iterator<Item = (usize, i128)> + '_ {
        let partners = self.deltas[1 - side].len();
        (0..partners).filter_map(move |other| {
            let (row, col) = if side == 0 { (option, other) } else { (other, option) };
            let cost = self.costs[row * self.cols + col]?;
            Some((other, cost - self.deltas[0][row] - self.deltas[1][col]))
        })
    }
}

/// The undo journal of [`Residuals`] and [`Deaths`], which DFS's undo to a
/// frame's checkpoint mirrors: the kernel undoes without events.
#[derive(Default)]
pub(super) struct Trail(Vec<Undo>);

/// A point of the [`Trail`] to undo to.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mark(usize);

/// One change to undo, with the value it overwrote.
enum Undo {
    Delta {
        pair: usize,
        side: usize,
        option: usize,
        old: i128,
    },
    Option {
        node: NodeId,
        option: usize,
        old: i128,
    },
    Projected {
        node: usize,
        old: i128,
    },
    Death {
        node: NodeId,
        option: usize,
    },
}

impl Trail {
    pub(super) fn mark(&self) -> Mark {
        Mark(self.0.len())
    }

    /// Undoes every change since `mark`, latest first.
    pub(super) fn undo_to(&mut self, mark: Mark, residuals: &mut Residuals, deaths: &mut Deaths) {
        for undo in self.0.drain(mark.0..).rev() {
            match undo {
                Undo::Delta {
                    pair,
                    side,
                    option,
                    old,
                } => residuals.pairs[pair].deltas[side][option] = old,
                Undo::Option { node, option, old } => residuals.options[node.index()][option] = old,
                Undo::Projected { node, old } => residuals.projected[node] = old,
                Undo::Death { node, option } => deaths.0[node.index()][option] = None,
            }
        }
    }
}
