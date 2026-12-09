//! Folding [`Lex`] costs into one exact `i128` cost, for solvers and formats
//! that hold one number per cost.
//!
//! [`fold`] weights each component by one more than the most that the lower
//! components can change a folded total, so the folded instance orders and
//! ties complete assignments as the lexicographic one does:
//!
//! ```
//! use campion_core::Lex;
//! use campion_pbqp::Instance;
//! use campion_pbqp::lex::{self, Fold};
//!
//! let mut builder = Instance::<Lex<2>>::builder();
//! builder.add_node(vec![Lex::new([0, 7]), Lex::new([1, -3])])?;
//! builder.add_node(vec![Lex::new([0, 2]), Lex::new([0, 0])])?;
//! let instance = builder.build()?;
//!
//! let folded = lex::fold(&instance)?;
//! assert_eq!(folded.vector(folded.nodes()[0].original_costs()), &[7, 10]);
//! assert_eq!(Fold::of(&instance)?.cost(Lex::new([1, -1]))?, 12);
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```
//!
//! Proofs of lexicographic solves fold their costs in the same way, but with
//! weights of their own, which can be larger than [`fold`]'s, as the
//! documentation of the `proof` module describes.

use campion_core::{Cost, Lex};

use crate::builder::BuildError;
use crate::model::Instance;

/// Returns `instance` with every cost folded to `i128`, as the
/// [module documentation](self) and [`Fold`] describe, with its labels.
///
/// # Errors
///
/// Returns [`BuildError::CostRange`] if a weight, a folded cost or a sum of
/// folded costs leaves `i128`.
pub fn fold<const K: usize>(instance: &Instance<Lex<K>>) -> Result<Instance<i128>, BuildError> {
    Fold::of(instance)?.instance(instance)
}

/// The weights of a fold of `K`-component lexicographic costs into one
/// `i128`.
///
/// The spread of component k is the sum, over every node vector and every
/// edge's matrix, a shared matrix counting once per edge, of the difference
/// between the table's largest and smallest finite component k. The last
/// component weighs 1, and component k weighs one more than the sum of each
/// later component's weight times its spread. The folded cost is the
/// weighted sum of the components, and ∞ stays ∞.
///
/// Two complete assignments' totals differ in component k by at most its
/// spread, so the lower components together change a folded total by less
/// than the weight of k: the folded totals order and tie as the
/// lexicographic totals do, negative components included. The fold is
/// linear, so the folded optimum is the fold of the lexicographic optimum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold<const K: usize> {
    weights: [i128; K],
}

impl<const K: usize> Fold<K> {
    /// Returns the fold of `instance`'s costs.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::CostRange`] if a weight leaves `i128`.
    pub fn of(instance: &Instance<Lex<K>>) -> Result<Self, BuildError> {
        Self::with_spreads(spreads(instance, false))
    }

    /// Returns the fold of `instance`'s costs whose spreads count each
    /// table's range together with 0: from the lower of its smallest finite
    /// component and 0 to the higher of its largest and 0. A table's entries
    /// then differ from 0 by no more than the spread, as they differ from each
    /// other, so an entry that is lexicographically above 0 folds above 0.
    ///
    /// Proofs of lexicographic solves use this fold, so that every
    /// normalised cost folds to at least 0: their model's costs and their
    /// bounds are its folds. Its weights are at least those of [`of`](Self::of).
    ///
    /// ```
    /// use campion_core::Lex;
    /// use campion_pbqp::Instance;
    /// use campion_pbqp::lex::Fold;
    ///
    /// // Both entries are above 0, but [1, -9] folds below 0 under weights
    /// // that cover only the table's own range.
    /// let mut builder = Instance::<Lex<2>>::builder();
    /// builder.add_node(vec![Lex::new([1, -9]), Lex::new([1, -7])])?;
    /// let instance = builder.build()?;
    ///
    /// assert_eq!(Fold::of(&instance)?.cost(Lex::new([1, -9]))?, -6);
    /// assert_eq!(Fold::covering(&instance)?.cost(Lex::new([1, -9]))?, 1);
    /// # Ok::<(), campion_pbqp::BuildError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::CostRange`] if a weight leaves `i128`.
    #[cfg(feature = "proof")]
    pub fn covering(instance: &Instance<Lex<K>>) -> Result<Self, BuildError> {
        Self::with_spreads(spreads(instance, true))
    }

    /// Returns the fold whose component k has spread `spreads[k]`.
    fn with_spreads(spreads: [i128; K]) -> Result<Self, BuildError> {
        let mut weights = [0; K];
        let mut lower: i128 = 0;
        for (weight, &spread) in weights.iter_mut().zip(&spreads).rev() {
            *weight = lower.checked_add(1).ok_or(BuildError::CostRange)?;
            let reach = weight.checked_mul(spread).ok_or(BuildError::CostRange)?;
            lower = lower.checked_add(reach).ok_or(BuildError::CostRange)?;
        }
        Ok(Self { weights })
    }

    /// Returns `cost` folded, with ∞ as `i128::MAX`.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::CostRange`] if the folded cost leaves the
    /// finite range of `i128`.
    pub fn cost(&self, cost: Lex<K>) -> Result<i128, BuildError> {
        if cost.is_infinite() {
            return Ok(i128::INFINITY);
        }
        let mut total: i128 = 0;
        for (&weight, component) in self.weights.iter().zip(cost.to_array()) {
            let term = weight.checked_mul(i128::from(component)).ok_or(BuildError::CostRange)?;
            total = total.checked_add(term).ok_or(BuildError::CostRange)?;
        }
        Some(total)
            .filter(|total| !total.is_infinite())
            .ok_or(BuildError::CostRange)
    }

    /// Returns `instance` with every cost folded, with its labels.
    ///
    /// # Errors
    ///
    /// As for [`fold`].
    pub fn instance(&self, instance: &Instance<Lex<K>>) -> Result<Instance<i128>, BuildError> {
        let folded = |costs: &[Lex<K>]| costs.iter().map(|&cost| self.cost(cost)).collect::<Result<Vec<_>, _>>();
        let mut builder = Instance::builder();
        for node in instance.nodes() {
            let id = builder.add_node(folded(instance.vector(node.original_costs()))?)?;
            if let Some(label) = node.label() {
                builder.label_node(id, label.to_owned())?;
            }
            if let Some(labels) = node.option_labels() {
                builder.label_options(id, labels.to_vec())?;
            }
        }
        for edge in instance.edges() {
            let matrix = instance.matrix(edge.original_matrix());
            let costs = folded(matrix.costs())?;
            let id = builder.add_matrix(matrix.rows(), matrix.cols(), costs)?;
            builder.add_edge(edge.first(), edge.second(), id)?;
        }
        builder.build()
    }
}

/// Returns the spread of each component of `instance`, as [`Fold`] defines
/// it, with each table's range widened to include 0 if `includes_zero`. Each
/// term is below 2⁶⁴, so the sums stay far inside `i128`.
fn spreads<const K: usize>(instance: &Instance<Lex<K>>, includes_zero: bool) -> [i128; K] {
    let vectors = instance
        .nodes()
        .iter()
        .map(|node| instance.vector(node.original_costs()));
    let matrices = (instance.edges().iter()).map(|edge| instance.matrix(edge.original_matrix()).costs());
    let mut spreads = [0; K];
    for table in vectors.chain(matrices) {
        let mut finite = table
            .iter()
            .filter(|cost| !cost.is_infinite())
            .map(|cost| cost.to_array());
        let Some(first) = finite.next() else {
            continue;
        };
        let seed = if includes_zero { [0; K] } else { first };
        let (lowest, highest) = std::iter::once(first)
            .chain(finite)
            .fold((seed, seed), |(lowest, highest), cost| {
                (
                    std::array::from_fn(|k| lowest[k].min(cost[k])),
                    std::array::from_fn(|k| highest[k].max(cost[k])),
                )
            });
        for (spread, (low, high)) in spreads.iter_mut().zip(lowest.into_iter().zip(highest)) {
            *spread += i128::from(high) - i128::from(low);
        }
    }
    spreads
}
