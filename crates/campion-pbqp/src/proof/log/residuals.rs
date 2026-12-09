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
//! non-negative, so only a removed option, a literal with a removed option,
//! or an entry that a created edge forbids although its set has a literal,
//! can go negative. Before each new D, [`Residuals::cancellations`] adds the
//! constraint multiples that make those residuals non-negative again:
//!
//! - a removed option's row or column, raised by its `at_most` marginal
//!   times the row's largest deficit, which lowers the option's own residual
//!   by as much;
//! - each forbidden entry of a created edge with a deficit, by the clause
//!   ¬P ∨ ¬y that RII derived for it times its deficit;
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

use campion_proof::ConstraintId;

use super::literals::LiteralSet;
use super::{Multiplied, checked};
use crate::model::NodeId;
use crate::proof::encoding::{Encoding, Layout};
use crate::proof::{LoggedCost, ProofError};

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

/// The death of every removed option, `None` for a live one, and the clause
/// ¬P' ∨ ¬y, P' ⊆ P, of every entry with live options and a literal that a
/// created edge forbids.
pub(super) struct Deaths {
    options: Vec<Vec<Option<Death>>>,
    /// The clauses by set, row and column.
    entries: BTreeMap<(usize, usize, usize), ConstraintId>,
}

impl Deaths {
    pub(super) fn new<C: LoggedCost>(encoding: &Encoding<'_, C>) -> Self {
        let instance = encoding.instance;
        let nodes = (0..instance.node_count()).map(|node| vec![None; instance.domain_size(NodeId::new(node))]);
        Self {
            options: nodes.collect(),
            entries: BTreeMap::new(),
        }
    }

    pub(super) fn get(&self, node: NodeId, option: usize) -> Option<Death> {
        self.options[node.index()][option]
    }

    /// Records that `option` of `node` was removed, which `trail` undoes.
    pub(super) fn record(&mut self, node: NodeId, option: usize, death: Death, trail: &mut Trail) {
        let slot = &mut self.options[node.index()][option];
        debug_assert!(slot.is_none(), "an option is removed once");
        *slot = Some(death);
        trail.0.push(Undo::Death { node, option });
    }

    /// Returns the clause that sets the entry of `set` false, if a created
    /// edge forbids it.
    pub(super) fn entry(&self, set: usize, (row, col): (usize, usize)) -> Option<ConstraintId> {
        self.entries.get(&(set, row, col)).copied()
    }

    /// Records `clause`, which sets the entry of `set` false, which `trail`
    /// undoes.
    pub(super) fn record_entry(
        &mut self,
        set: usize,
        (row, col): (usize, usize),
        clause: ConstraintId,
        trail: &mut Trail,
    ) {
        let previous = self.entries.insert((set, row, col), clause);
        debug_assert!(previous.is_none(), "an entry dies once");
        trail.0.push(Undo::EntryDeath { set, row, col });
    }

    /// Returns whether every option of `node` is removed.
    pub(super) fn is_wiped_out(&self, node: NodeId) -> bool {
        self.options[node.index()].iter().all(Option::is_some)
    }

    /// Returns the only live option of `node`, or `None` if it has none or
    /// more than one.
    pub(super) fn only_live(&self, node: NodeId) -> Option<usize> {
        let options = self.options[node.index()].iter().enumerate();
        let mut live = options.filter_map(|(option, death)| death.is_none().then_some(option));
        match (live.next(), live.next()) {
            (Some(option), None) => Some(option),
            _ => None,
        }
    }

    /// Returns the deaths of the options of `node`, `None` for a live one.
    pub(super) fn of(&self, node: NodeId) -> impl Iterator<Item = Option<Death>> + '_ {
        self.options[node.index()].iter().copied()
    }
}

/// A node that RI folded into its only neighbour, `parent`, over the
/// literal set `set`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Fold {
    pub(super) parent: NodeId,
    pub(super) set: usize,
}

/// The nodes that RI folded into a neighbour under the propagating node's
/// path, which a dominance step's witness moves with the node they hang
/// from.
pub(super) struct Folds {
    parents: Vec<Option<Fold>>,
    /// The nodes folded into each node, in the order of their folds.
    children: Vec<Vec<NodeId>>,
}

impl Folds {
    pub(super) fn new(node_count: usize) -> Self {
        Self {
            parents: vec![None; node_count],
            children: vec![Vec::new(); node_count],
        }
    }

    /// Returns the fold of `node`, if RI folded it.
    pub(super) fn parent(&self, node: NodeId) -> Option<Fold> {
        self.parents[node.index()]
    }

    /// Returns the nodes folded into `node`.
    pub(super) fn children(&self, node: NodeId) -> &[NodeId] {
        &self.children[node.index()]
    }

    /// Records that RI folded `node` by `fold`, which `trail` undoes.
    pub(super) fn record(&mut self, node: NodeId, fold: Fold, trail: &mut Trail) {
        debug_assert!(self.parents[node.index()].is_none(), "a node is folded once");
        self.parents[node.index()] = Some(fold);
        self.children[fold.parent.index()].push(node);
        trail.0.push(Undo::Fold { node });
    }
}

/// The residual of every variable in D but RII's triple literals, kept in
/// i128 like D itself.
pub(super) struct Residuals {
    /// The residuals of each literal set's literals, by set id.
    sets: Vec<SetResiduals>,
    /// Each option's residual before what its node moved into c₀: its cost
    /// less its node's shift, 0 for a forbidden option, plus its Δ and its
    /// clause's cancellations.
    options: Vec<Vec<i128>>,
    /// The net amount moved from each node into c₀, its exactly-one's net
    /// multiplier, which every option's residual subtracts.
    projected: Vec<i128>,
    /// What the cancellations of decision siblings moved from c₀ into each
    /// node, which the kernel's c₀ still holds.
    cancelled: Vec<i128>,
}

/// An entry with a literal: its set, its row and column, and its residual.
pub(super) type Entry = (usize, (usize, usize), i128);

impl Residuals {
    /// Returns the residuals of K·D₀, for K = `scale`: the normalised costs
    /// times K.
    pub(super) fn new<C: LoggedCost>(
        encoding: &Encoding<'_, C>,
        node_shifts: &[i128],
        scale: i128,
    ) -> Result<Self, ProofError> {
        let instance = encoding.instance;
        let options = instance
            .nodes()
            .iter()
            .zip(node_shifts)
            .map(|(node, &shift)| {
                let costs = instance.vector(node.original_costs());
                let finite = |cost: C| if cost.is_infinite() { 0 } else { encoding.scalar(cost) };
                costs
                    .iter()
                    .map(|&cost| checked::mul(checked::sub(finite(cost), shift)?, scale))
                    .collect()
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            sets: (0..encoding.pairs.len())
                .map(|index| SetResiduals::of_pair(encoding, index, scale))
                .collect::<Result<_, _>>()?,
            options,
            projected: vec![0; instance.node_count()],
            cancelled: vec![0; instance.node_count()],
        })
    }

    /// Adds the residuals of `literals`, a z-set whose id follows every set
    /// so far. Its literals are in neither the objective nor D.
    pub(super) fn add_product<C>(&mut self, literals: &LiteralSet<'_, C>) {
        self.sets.push(SetResiduals {
            nodes: [literals.first, literals.second],
            cols: literals.cols,
            entries: vec![Some(0); literals.rows * literals.cols],
            deltas: [vec![0; literals.rows], vec![0; literals.cols]],
        });
    }

    /// Takes in a kernel move of `amount` on `multiplied`, which `trail`
    /// undoes.
    pub(super) fn record(&mut self, multiplied: Multiplied, amount: i128, trail: &mut Trail) -> Result<(), ProofError> {
        match multiplied {
            Multiplied::ExactlyOne { node } => {
                trail.0.push(Undo::Projected {
                    node,
                    old: self.projected[node],
                });
                self.projected[node] = checked::add(self.projected[node], amount)?;
                Ok(())
            }
            Multiplied::Marginal { set, side, option } => {
                let residuals = &mut self.sets[set];
                let node = residuals.nodes[side];
                trail.0.push(Undo::Delta {
                    set,
                    side,
                    option,
                    old: residuals.deltas[side][option],
                });
                residuals.deltas[side][option] = checked::add(residuals.deltas[side][option], amount)?;
                self.raise_option(node, option, amount, trail)
            }
            Multiplied::Constraint { .. } => unreachable!("a move multiplies a marginal or an exactly-one"),
        }
    }

    /// Returns the residual of the entry of `set`, or `None` if it has no
    /// literal.
    pub(super) fn entry(&self, set: usize, (row, col): (usize, usize)) -> Result<Option<i128>, ProofError> {
        self.sets[set].residual(row, col)
    }

    /// Raises the residual of the entry of `set`, which has a literal, by
    /// `amount`, which `trail` undoes.
    pub(super) fn raise_entry(
        &mut self,
        set: usize,
        (row, col): (usize, usize),
        amount: i128,
        trail: &mut Trail,
    ) -> Result<(), ProofError> {
        let residuals = &mut self.sets[set];
        let index = row * residuals.cols + col;
        let base = residuals.entries[index].as_mut().expect("the entry has a literal");
        trail.0.push(Undo::Entry { set, index, old: *base });
        *base = checked::add(*base, amount)?;
        Ok(())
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
    ) -> Result<Vec<(Multiplied, i128)>, ProofError> {
        let Candidates {
            lines,
            entries,
            mut options,
        } = self.candidates(touched, deaths);
        let mut terms = Vec::new();
        for (set, side, option) in lines {
            let residuals = self.sets[set].line(side, option).map(|(_, residual)| residual);
            let lowest = residuals.collect::<Result<Vec<_>, _>>()?.into_iter().min();
            if let Some(lowest) = lowest.filter(|&lowest| lowest < 0) {
                let multiplied = Multiplied::Marginal { set, side, option };
                self.record(multiplied, lowest, trail)?;
                terms.push((multiplied, lowest));
                options.insert((self.sets[set].nodes[side], option));
            }
        }
        for (set, row, col) in entries {
            let residual = self
                .entry(set, (row, col))?
                .expect("a forbidden entry of a created edge has a literal");
            let deficit = checked::neg(residual)?;
            if deficit > 0 {
                let id = deaths.entry(set, (row, col)).expect("the candidate entry has a clause");
                self.raise_entry(set, (row, col), deficit, trail)?;
                terms.push((Multiplied::Constraint { id }, deficit));
            }
        }
        // Decision siblings share their node's exactly-one, so each node
        // cancels its largest deficit once.
        let mut siblings: BTreeMap<NodeId, i128> = BTreeMap::new();
        for (node, option) in options {
            let deficit = checked::neg(self.option(node, option)?)?;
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
                    self.raise_option(node, option, deficit, trail)?;
                    terms.push((Multiplied::Constraint { id }, deficit));
                }
            }
        }
        for (node, deficit) in siblings {
            trail.0.push(Undo::Cancelled {
                node,
                old: self.cancelled[node.index()],
            });
            self.cancelled[node.index()] = checked::add(self.cancelled[node.index()], deficit)?;
            let multiplied = Multiplied::ExactlyOne { node: node.index() };
            self.record(multiplied, -deficit, trail)?;
            terms.push((multiplied, -deficit));
        }
        Ok(terms)
    }

    /// Returns whether every literal that a move on `touched` lowers has a
    /// non-negative residual, but an option that P sets false: the options
    /// of a node whose exactly-one moved, and a marginal's option and the
    /// entries of its line. The kernel keeps its own residuals non-negative;
    /// a fold of them may not stay so (see [`super::require_order`]).
    pub(super) fn is_clean_on(&self, touched: &[Multiplied], deaths: &Deaths) -> Result<bool, ProofError> {
        let is_clean_option = |node: NodeId, option: usize| -> Result<bool, ProofError> {
            Ok(deaths.get(node, option) == Some(Death::Path) || self.option(node, option)? >= 0)
        };
        for &multiplied in touched {
            let is_clean = match multiplied {
                Multiplied::ExactlyOne { node } => {
                    let node = NodeId::new(node);
                    (0..self.options[node.index()].len())
                        .map(|option| is_clean_option(node, option))
                        .collect::<Result<Vec<_>, _>>()?
                        .into_iter()
                        .all(|is_clean| is_clean)
                }
                Multiplied::Marginal { set, side, option } => {
                    let residuals = &self.sets[set];
                    let mut line = residuals.line(side, option).map(|(_, residual)| residual);
                    is_clean_option(residuals.nodes[side], option)?
                        && line.try_fold(true, |is_clean, residual| {
                            Ok::<_, ProofError>(is_clean && residual? >= 0)
                        })?
                }
                Multiplied::Constraint { .. } => true,
            };
            if !is_clean {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Returns the rows and columns of removed options, the forbidden entries
    /// of created edges and the removed options, whose residuals a move on
    /// `touched` may have made negative. A constraint that RII or a
    /// cancellation multiplies lowers no residual that needs one.
    fn candidates(&self, touched: impl IntoIterator<Item = Multiplied>, deaths: &Deaths) -> Candidates {
        let mut candidates = Candidates::default();
        let Candidates {
            lines,
            entries,
            options,
        } = &mut candidates;
        for multiplied in touched {
            match multiplied {
                Multiplied::ExactlyOne { node } => {
                    let node = NodeId::new(node);
                    let removed = deaths.of(node).enumerate().filter(|(_, death)| death.is_some());
                    options.extend(removed.map(|(option, _)| (node, option)));
                }
                Multiplied::Marginal { set, side, option } => {
                    let residuals = &self.sets[set];
                    let node = residuals.nodes[side];
                    if deaths.get(node, option).is_some() {
                        lines.insert((set, side, option));
                        options.insert((node, option));
                    }
                    let partner = residuals.nodes[1 - side];
                    for (other, _) in residuals.line(side, option) {
                        if deaths.get(partner, other).is_some() {
                            lines.insert((set, 1 - side, other));
                        }
                        let (row, col) = if side == 0 { (option, other) } else { (other, option) };
                        if !deaths.entries.is_empty() && deaths.entry(set, (row, col)).is_some() {
                            entries.insert((set, row, col));
                        }
                    }
                }
                Multiplied::Constraint { .. } => {}
            }
        }
        candidates
    }

    /// Returns every option with its residual, by node and option.
    pub(super) fn options(&self) -> Result<Vec<(NodeId, usize, i128)>, ProofError> {
        self.options
            .iter()
            .enumerate()
            .flat_map(move |(node, options)| {
                let node = NodeId::new(node);
                (0..options.len()).map(move |option| Ok((node, option, self.option(node, option)?)))
            })
            .collect()
    }

    /// Returns every entry with a literal and its residual, by set, row and
    /// column.
    pub(super) fn entries(&self) -> Result<Vec<Entry>, ProofError> {
        self.sets
            .iter()
            .enumerate()
            .flat_map(|(index, set)| {
                let rows = set.deltas[0].len();
                (0..rows).flat_map(move |row| {
                    set.line(0, row)
                        .map(move |(col, residual)| Ok((index, (row, col), residual?)))
                })
            })
            .collect()
    }

    /// Returns the residual of `option` of `node`.
    pub(super) fn option(&self, node: NodeId, option: usize) -> Result<i128, ProofError> {
        checked::sub(self.options[node.index()][option], self.projected[node.index()])
    }

    /// Returns the residual of `option` of `node` against the kernel's c₀:
    /// without what the cancellations of decision siblings moved into it.
    pub(super) fn kernel_option(&self, node: NodeId, option: usize) -> Result<i128, ProofError> {
        checked::sub(self.option(node, option)?, self.cancelled[node.index()])
    }

    /// Raises the residual of `option` of `node` by `amount`, which `trail`
    /// undoes.
    pub(super) fn raise_option(
        &mut self,
        node: NodeId,
        option: usize,
        amount: i128,
        trail: &mut Trail,
    ) -> Result<(), ProofError> {
        let residual = &mut self.options[node.index()][option];
        trail.0.push(Undo::Option {
            node,
            option,
            old: *residual,
        });
        *residual = checked::add(*residual, amount)?;
        Ok(())
    }

    /// Returns whether every `y` and every option that P does not set false
    /// has a non-negative residual.
    pub(super) fn is_clean(&self, deaths: &Deaths) -> bool {
        let entries = self.sets.iter().all(|set| {
            (0..set.deltas[0].len()).all(|row| set.line(0, row).all(|(_, residual)| residual.is_ok_and(|r| r >= 0)))
        });
        let options = self.options.iter().enumerate().all(|(node, options)| {
            let node = NodeId::new(node);
            (0..options.len()).all(|option| {
                self.option(node, option).is_ok_and(|r| r >= 0) || deaths.get(node, option) == Some(Death::Path)
            })
        });
        entries && options
    }
}

/// A row or column of a set: the set, the side of its node and the option.
type Line = (usize, usize, usize);

/// What [`Residuals::cancellations`] may need to cancel.
#[derive(Default)]
struct Candidates {
    lines: BTreeSet<Line>,
    /// Forbidden entries of created edges, by set, row and column.
    entries: BTreeSet<(usize, usize, usize)>,
    options: BTreeSet<(NodeId, usize)>,
}

/// The residuals of one literal set's literals.
struct SetResiduals {
    /// The set's first and second node.
    nodes: [NodeId; 2],
    cols: usize,
    /// Each literal's residual before the Δ, row-major, `None` for an entry
    /// without one: a pair's summed cost less its shift, or 0 in a z-set,
    /// changed by RII's steps.
    entries: Vec<Option<i128>>,
    /// The Δ of the set at its first and its second node, per option.
    deltas: [Vec<i128>; 2],
}

impl SetResiduals {
    fn of_pair<C: LoggedCost>(encoding: &Encoding<'_, C>, index: usize, scale: i128) -> Result<Self, ProofError> {
        let pair = &encoding.pairs[index];
        let shift = encoding.scalar(pair.shift());
        let costs = (0..pair.rows())
            .flat_map(|row| (0..pair.cols()).map(move |col| (row, col)))
            .map(|(row, col)| {
                let cost = pair.cost(row, col);
                (!cost.is_infinite())
                    .then(|| checked::mul(checked::sub(encoding.scalar(cost), shift)?, scale))
                    .transpose()
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            nodes: [pair.first, pair.second],
            cols: pair.cols(),
            entries: costs,
            deltas: [vec![0; pair.rows()], vec![0; pair.cols()]],
        })
    }

    /// Returns the residual of the entry, or `None` if it has no literal.
    fn residual(&self, row: usize, col: usize) -> Result<Option<i128>, ProofError> {
        let Some(base) = self.entries[row * self.cols + col] else {
            return Ok(None);
        };
        Ok(Some(checked::sub(
            checked::sub(base, self.deltas[0][row])?,
            self.deltas[1][col],
        )?))
    }

    /// Returns the entries with literals of the row (side 0) or column
    /// (side 1) of `option`, each as the partner's option and the entry's
    /// residual.
    fn line(&self, side: usize, option: usize) -> impl Iterator<Item = (usize, Result<i128, ProofError>)> + '_ {
        let partners = self.deltas[1 - side].len();
        (0..partners).filter_map(move |other| {
            let (row, col) = if side == 0 { (option, other) } else { (other, option) };
            self.residual(row, col).transpose().map(|residual| (other, residual))
        })
    }
}

/// The undo journal of [`Residuals`], [`Deaths`] and [`Folds`], which DFS's undo to a
/// frame's checkpoint mirrors: the kernel undoes without events.
#[derive(Default)]
pub(super) struct Trail(Vec<Undo>);

/// A point of the [`Trail`] to undo to.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mark(usize);

/// One change to undo, with the value it overwrote.
enum Undo {
    Delta {
        set: usize,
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
    Cancelled {
        node: NodeId,
        old: i128,
    },
    Entry {
        set: usize,
        index: usize,
        old: i128,
    },
    Death {
        node: NodeId,
        option: usize,
    },
    EntryDeath {
        set: usize,
        row: usize,
        col: usize,
    },
    Fold {
        node: NodeId,
    },
}

impl Trail {
    pub(super) fn mark(&self) -> Mark {
        Mark(self.0.len())
    }

    /// Undoes every change since `mark`, latest first.
    pub(super) fn undo_to(&mut self, mark: Mark, residuals: &mut Residuals, deaths: &mut Deaths, folds: &mut Folds) {
        for undo in self.0.drain(mark.0..).rev() {
            match undo {
                Undo::Delta { set, side, option, old } => residuals.sets[set].deltas[side][option] = old,
                Undo::Option { node, option, old } => residuals.options[node.index()][option] = old,
                Undo::Projected { node, old } => residuals.projected[node] = old,
                Undo::Cancelled { node, old } => residuals.cancelled[node.index()] = old,
                Undo::Entry { set, index, old } => residuals.sets[set].entries[index] = Some(old),
                Undo::Death { node, option } => deaths.options[node.index()][option] = None,
                Undo::EntryDeath { set, row, col } => {
                    deaths.entries.remove(&(set, row, col));
                }
                Undo::Fold { node } => {
                    let fold = folds.parents[node.index()].take().expect("an undone fold was recorded");
                    let folded = folds.children[fold.parent.index()].pop();
                    debug_assert_eq!(folded, Some(node), "folds are undone latest first");
                }
            }
        }
    }
}
