//! Proofs of weighted interval scheduling, checked with VeriPB, and the OPB
//! model they refer to.
//!
//! [`solve`] runs [`weighted_intervals::solve`](super::solve) and also writes
//! the OPB model of the instance and a VeriPB proof that the selection is
//! optimal. The model depends on the instance alone, not on the solver's
//! result.
//!
//! # Model
//!
//! `x{i}` is true when the selection holds interval i, counting from 0. OPB
//! minimises, so the objective is minus the selection's weight:
//! `min: -w₀ x0 -w₁ x1 … ;`, leaving out intervals of weight 0. A selection of
//! weight v appears in the proof as `-v`.
//!
//! VeriPB numbers the constraints from 1, one for each distinct end e of the
//! intervals, in increasing order of e. Constraint k says that at most one
//! interval holds the time e − 1 of the k-th distinct end:
//! `1 ~x{i} 1 ~x{j} … >= m − 1 ;` over the m intervals that hold it, in
//! increasing order of id. These constraints forbid every overlap: if [s, e)
//! and [s', e') overlap with e ≤ e', both hold e − 1. The model lists each
//! interval once for each of these times that it holds, so its size is
//! quadratic in the number of intervals when all of them overlap.
//!
//! # Proof
//!
//! The solver's weighted points lie at e − 1 for distinct ends e, so each point
//! has its constraint. A proof logs, in VeriPB's format 3.0:
//!
//! - the selection as `soli`, with every interval's literal, from which VeriPB
//!   derives the objective bound: the selection's weight is at least v + 1;
//! - a `pol` that adds the objective bound and the constraint of each point,
//!   multiplied by the point's weight. The points in each interval weigh c ≥ w,
//!   its weight, so the sum holds c ~x + w x for each interval x. The `pol`
//!   also adds the axiom x ≥ 0 multiplied by c − w, for each interval with
//!   c > w, so that each interval contributes the constant c, and the result is
//!   the contradiction 0 ≥ 1. Without points the selection is empty and every
//!   weight is 0, so the objective bound itself, 0 ≥ 1, is the contradiction
//!   and the proof has no `pol`;
//! - `conclusion BOUNDS -v : id -v`, with the contradiction as the hint, which
//!   proves the selection optimal.
//!
//! This is the certificate of a dynamic program as a sum of the constraints
//! that its dual solution weighs, as in Demirović et al.
//!
//! - E. Demirović, C. McCreesh, M. J. McIlree, J. Nordström, A. Oertel and
//!   K. Sidorov, Pseudo-Boolean reasoning about states and transitions to
//!   certify dynamic programming and decision diagram algorithms, CP 2024,
//!   <https://doi.org/10.4230/LIPIcs.CP.2024.9>.
//!
//! # Example
//!
//! ```
//! use campion_machine_scheduling::intervals::{Interval, IntervalInstance};
//! use campion_machine_scheduling::weighted_intervals::proof;
//!
//! let instance = IntervalInstance::new(vec![
//!     Interval { start: 0, end: 3, weight: 2 },
//!     Interval { start: 2, end: 5, weight: 5 },
//!     Interval { start: 3, end: 6, weight: 2 },
//! ])?;
//! let (mut opb, mut log) = (Vec::new(), Vec::new());
//! let selection = proof::solve(&instance, &mut opb, &mut log)?;
//! assert_eq!(selection.value, 5);
//! assert_eq!(
//!     String::from_utf8(opb)?,
//!     "* #variable= 3 #constraint= 3\n\
//!      min: -2 x0 -5 x1 -2 x2 ;\n\
//!      1 ~x0 1 ~x1 >= 1 ;\n\
//!      1 ~x1 1 ~x2 >= 1 ;\n\
//!      1 ~x2 >= 0 ;\n"
//! );
//! // The points 2 and 4 weigh 2 and 3, and the last interval holds 3 of
//! // weight 2, so the axiom x2 makes up the difference.
//! assert_eq!(
//!     String::from_utf8(log)?,
//!     "pseudo-Boolean proof version 3.0\n\
//!      soli ~x0 x1 ~x2 : -5 ;\n\
//!      pol 4 1 2 * + 2 3 * + x2 + ;\n\
//!      output NONE ;\n\
//!      conclusion BOUNDS -5 : 5 -5 ;\n\
//!      end pseudo-Boolean proof ;\n"
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::fmt::{self, Display, Formatter};
use std::io::{self, Write};

use campion_proof::{Bound, Conclusion, ConstraintId, Literal, OpbWriter, Pol, ProofWriter};

use super::WeightedSelection;
use crate::intervals::{IntervalId, IntervalInstance, WeightedPoint};

/// [`weighted_intervals::solve`](super::solve) on the instance, which also
/// writes the OPB model of the instance to `opb` and a VeriPB proof of the
/// selection's optimality to `proof`, as the [module documentation](self)
/// describes.
///
/// # Errors
///
/// Returns the error of the first write that fails. After an error, discard
/// what the writers hold.
pub fn solve(instance: &IntervalInstance, opb: impl Write, proof: impl Write) -> io::Result<WeightedSelection> {
    let ends = distinct_ends(instance);
    write_model(instance, &ends, opb)?;
    let selection = super::solve(instance);
    write_proof(instance, &ends, &selection, proof)?;
    Ok(selection)
}

/// The variable of an interval, true when the selection holds it. Displayed as
/// `x{index}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Variable(IntervalId);

impl Display for Variable {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "x{}", self.0.index())
    }
}

/// Returns the distinct ends of the intervals in increasing order. The k-th
/// is the end of the model's constraint k + 1.
fn distinct_ends(instance: &IntervalInstance) -> Vec<i64> {
    let mut ends: Vec<i64> = instance.intervals().iter().map(|interval| interval.end).collect();
    ends.sort_unstable();
    ends.dedup();
    ends
}

/// Writes the model: the objective, then for each distinct end e the
/// at-most-one of the intervals that hold e − 1.
fn write_model(instance: &IntervalInstance, ends: &[i64], out: impl Write) -> io::Result<()> {
    let objective = instance
        .intervals()
        .iter()
        .enumerate()
        .filter(|(_, interval)| interval.weight > 0)
        .map(|(index, interval)| {
            (
                -i128::from(interval.weight),
                Literal::positive(Variable(IntervalId::new(index))),
            )
        });
    let mut opb = OpbWriter::new(out, instance.interval_count(), ends.len(), objective, 0)?;

    let mut by_start: Vec<IntervalId> = (0..instance.interval_count()).map(IntervalId::new).collect();
    by_start.sort_by_key(|&id| instance.interval(id).start);
    let mut by_start = by_start.into_iter().peekable();
    // The intervals that start before the current end and do not end before it.
    let mut holders: Vec<IntervalId> = Vec::new();
    for &end in ends {
        while let Some(id) = by_start.next_if(|&id| instance.interval(id).start < end) {
            holders.push(id);
        }
        holders.retain(|&id| instance.interval(id).end >= end);
        holders.sort_unstable();
        let degree = holders.len() as i128 - 1;
        opb.at_least(holders.iter().map(|&id| (1, Literal::negative(Variable(id)))), degree)?;
    }
    opb.finish()?;
    Ok(())
}

/// Writes the proof that `selection` is optimal.
fn write_proof(
    instance: &IntervalInstance,
    ends: &[i64],
    selection: &WeightedSelection,
    out: impl Write,
) -> io::Result<()> {
    let mut log = ProofWriter::new(out, ends.len() as u64)?;
    let mut is_selected = vec![false; instance.interval_count()];
    for id in &selection.intervals {
        is_selected[id.index()] = true;
    }
    let literals = is_selected.iter().enumerate().map(|(index, &is_selected)| Literal {
        variable: Variable(IntervalId::new(index)),
        negated: !is_selected,
    });
    let value = -i128::from(selection.value);
    let objective_bound = log.log_improving_solution(literals, value)?;
    let contradiction = if selection.points.is_empty() {
        objective_bound
    } else {
        log.pol(&dual_sum(instance, ends, &selection.points, objective_bound))?
    };
    log.finish(Conclusion::Bounds {
        lower: Bound::Value(value),
        hint: contradiction,
        upper: Bound::Value(value),
    })?;
    Ok(())
}

/// Returns the sum of the objective bound, each point's constraint multiplied
/// by its weight, and the axiom x ≥ 0 of each interval multiplied by how much
/// more the points in it weigh than it does.
///
/// # Panics
///
/// Panics if a point is not the time before an end, which [`super::solve`]
/// never returns.
fn dual_sum(instance: &IntervalInstance, ends: &[i64], points: &[WeightedPoint], objective_bound: ConstraintId) -> Pol {
    let mut sum = Pol::from(objective_bound);
    for point in points {
        let Ok(index) = ends.binary_search(&(point.time + 1)) else {
            panic!("the point {} is not the time before an end", point.time);
        };
        let constraint = ConstraintId::new(index as u64 + 1);
        sum = sum.plus(Pol::from(constraint).times(point.weight as u128));
    }

    // weight_before[k] is the weight of the first k points, which are in
    // increasing order of time.
    let weight_before: Vec<i64> = std::iter::once(0)
        .chain(points.iter().scan(0, |total, point| {
            *total += point.weight;
            Some(*total)
        }))
        .collect();
    for (index, interval) in instance.intervals().iter().enumerate() {
        let first = points.partition_point(|point| point.time < interval.start);
        let past = points.partition_point(|point| point.time < interval.end);
        let excess = weight_before[past] - weight_before[first] - interval.weight;
        if excess > 0 {
            sum = sum.plus(Pol::axiom(Literal::positive(Variable(IntervalId::new(index)))).times(excess as u128));
        }
    }
    sum
}
