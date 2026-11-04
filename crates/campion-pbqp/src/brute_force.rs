//! The exhaustive solver, which is also the family's oracle.
//!
//! [`solve`] tries every assignment, so other solvers and the checker can be
//! compared with it on small instances:
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_pbqp::{Instance, brute_force};
//!
//! let mut builder = Instance::<i64>::builder();
//! builder.add_node(vec![4, -1])?;
//! let instance = builder.build()?;
//!
//! let report = brute_force::solve(&instance, Limits::default())?;
//! assert_eq!(report.outcome.status(), Status::Optimal);
//! assert_eq!(report.outcome.solution().unwrap().assignment(), &[1]);
//! assert_eq!(report.outcome.solution().unwrap().cost(), -1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;
use std::time::Instant;

use campion_core::{Cost, Limits, Outcome, Report, Solution, Statistics};

use crate::model::{Assignment, Instance};

/// The most assignments [`solve`] agrees to enumerate. At this size a solve
/// takes minutes, not hours.
pub const MAX_ASSIGNMENTS: u64 = 1 << 30;

/// Finds an assignment of lowest cost by trying every assignment.
///
/// Costs are sums over the original tables, nodes first and then edges, each
/// in id order, so the reported cost is in the caller's scale. Among equal
/// costs the solver keeps the assignment that comes first in lexicographic
/// order. Each assignment tried counts as one search node.
///
/// If `limits` stop the solve before the last assignment, the outcome is
/// [`Outcome::Feasible`] with the best assignment so far, or
/// [`Outcome::Unknown`] if none had a finite cost.
///
/// Returns [`TooManyAssignments`] without searching if the instance has more
/// than [`MAX_ASSIGNMENTS`] assignments.
pub fn solve<C: Cost>(instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, TooManyAssignments> {
    let domain_sizes: Vec<usize> = instance
        .nodes()
        .iter()
        .map(|node| instance.vector(node.original_costs()).len())
        .collect();
    refuse_too_many_assignments(&domain_sizes)?;

    let start = Instant::now();
    let mut statistics = Statistics::default();
    let mut options = vec![0; domain_sizes.len()];
    let mut best_options = options.clone();
    let mut best_cost = C::INFINITY;
    let tried_all = loop {
        statistics.elapsed = start.elapsed();
        if limits.is_reached_by(&statistics) {
            break false;
        }
        let cost = total_cost(instance, &options);
        statistics.nodes += 1;
        if cost < best_cost {
            best_cost = cost;
            best_options.clone_from(&options);
        }
        if !advance(&mut options, &domain_sizes) {
            break true;
        }
    };
    statistics.elapsed = start.elapsed();

    let outcome = match (Solution::new(best_options, best_cost), tried_all) {
        (Some(solution), true) => Outcome::Optimal(solution),
        (None, true) => Outcome::Infeasible,
        (Some(solution), false) => Outcome::Feasible {
            solution,
            lower_bound: None,
        },
        (None, false) => Outcome::Unknown { lower_bound: None },
    };
    Ok(Report { outcome, statistics })
}

/// The instance has more than [`MAX_ASSIGNMENTS`] assignments, so [`solve`]
/// refused it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyAssignments;

impl Display for TooManyAssignments {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the instance has more than {MAX_ASSIGNMENTS} assignments to enumerate"
        )
    }
}

impl Error for TooManyAssignments {}

fn refuse_too_many_assignments(domain_sizes: &[usize]) -> Result<(), TooManyAssignments> {
    let mut assignments: u64 = 1;
    for &size in domain_sizes {
        assignments = assignments
            .checked_mul(size as u64)
            .filter(|&product| product <= MAX_ASSIGNMENTS)
            .ok_or(TooManyAssignments)?;
    }
    Ok(())
}

/// Returns the cost of a complete assignment, which is infinite if it makes a
/// forbidden choice.
///
/// The checker recomputes this sum with its own code, on purpose. Both add in
/// the same order, so that an `f64` cost passes its exact comparison.
fn total_cost<C: Cost>(instance: &Instance<C>, options: &[usize]) -> C {
    let node_total = zip(instance.nodes(), options).fold(C::ZERO, |total, (node, &option)| {
        total.plus(instance.vector(node.original_costs())[option])
    });
    instance.edges().iter().fold(node_total, |total, edge| {
        let row = options[edge.first().index()];
        let col = options[edge.second().index()];
        total.plus(instance.matrix(edge.original_matrix()).cost(row, col))
    })
}

/// Moves `options` to the next assignment in lexicographic order. Returns
/// false, with every option back at zero, after the last assignment.
fn advance(options: &mut [usize], domain_sizes: &[usize]) -> bool {
    for (option, &size) in zip(options, domain_sizes).rev() {
        *option += 1;
        if *option < size {
            return true;
        }
        *option = 0;
    }
    false
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use campion_core::{SolutionChecker, Status};

    use super::*;
    use crate::BuildError;

    const FORBIDDEN: i64 = i64::MAX;

    /// Two nodes joined by one edge, with a unique optimum at options 1 and 0.
    /// A node pair's total is the sum of its vector costs and its matrix cost.
    fn two_nodes() -> Result<Instance<i64>, BuildError> {
        let mut builder = Instance::builder();
        let first = builder.add_node(vec![5, -3, 1])?;
        let second = builder.add_node(vec![-2, 4])?;
        let matrix = builder.add_matrix(3, 2, vec![0, 1, -1, FORBIDDEN, 2, 2])?;
        builder.add_edge(first, second, matrix)?;
        builder.build()
    }

    fn nodes_with_two_options(count: usize) -> Instance<i64> {
        let mut builder = Instance::builder();
        for _ in 0..count {
            builder.add_node(vec![0, 1]).unwrap();
        }
        builder.build().unwrap()
    }

    fn limited_to(nodes: u64) -> Limits {
        Limits {
            nodes: Some(nodes),
            ..Limits::default()
        }
    }

    #[test]
    fn finds_the_hand_computed_optimum_with_negative_and_infinite_costs() {
        let instance = two_nodes().unwrap();
        let report = solve(&instance, Limits::default()).unwrap();
        // Option pairs in order cost 3, 10, -6, forbidden, 1 and 7.
        let solution = Solution::new(vec![1, 0], -6).unwrap();
        assert_eq!(report.outcome, Outcome::Optimal(solution));
        assert_eq!(report.statistics.nodes, 6);
    }

    #[test]
    fn avoids_a_cheap_but_forbidden_option() {
        let mut builder = Instance::<f64>::builder();
        let first = builder.add_node(vec![-100.0, 2.5]).unwrap();
        let second = builder.add_node(vec![-100.0, 0.25]).unwrap();
        let inf = f64::INFINITY;
        let matrix = builder.add_matrix(2, 2, vec![inf, inf, inf, 0.5]).unwrap();
        builder.add_edge(first, second, matrix).unwrap();
        let instance = builder.build().unwrap();

        let report = solve(&instance, Limits::default()).unwrap();
        let solution = Solution::new(vec![1, 1], 3.25).unwrap();
        assert_eq!(report.outcome, Outcome::Optimal(solution));
    }

    #[test]
    fn reports_costs_in_the_original_scale() {
        let instance = two_nodes().unwrap();
        assert!(instance.offset() < 0);
        let report = solve(&instance, Limits::default()).unwrap();
        instance.check(report.outcome.solution().unwrap()).unwrap();
    }

    #[test]
    fn keeps_the_first_of_equal_assignments() {
        let mut builder = Instance::<i64>::builder();
        builder.add_node(vec![1, 0, 0]).unwrap();
        builder.add_node(vec![0, 0]).unwrap();
        let instance = builder.build().unwrap();
        let report = solve(&instance, Limits::default()).unwrap();
        assert_eq!(report.outcome.solution().unwrap().assignment(), &[1, 0]);
    }

    #[test]
    fn solves_an_instance_without_nodes() {
        let instance = Instance::<i64>::builder().build().unwrap();
        let report = solve(&instance, Limits::default()).unwrap();
        assert_eq!(report.outcome, Outcome::Optimal(Solution::new(vec![], 0).unwrap()));
    }

    #[test]
    fn reports_infeasible_when_every_assignment_costs_infinity() {
        let mut builder = Instance::<i64>::builder();
        let first = builder.add_node(vec![1, FORBIDDEN]).unwrap();
        let second = builder.add_node(vec![1, 2]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![FORBIDDEN, FORBIDDEN, 0, 0]).unwrap();
        builder.add_edge(first, second, matrix).unwrap();
        let instance = builder.build().unwrap();

        let report = solve(&instance, Limits::default()).unwrap();
        assert_eq!(report.outcome, Outcome::Infeasible);
        assert_eq!(report.statistics.nodes, 4);
    }

    #[test]
    fn refuses_an_instance_above_the_enumeration_limit() {
        assert_eq!(MAX_ASSIGNMENTS, 1 << 30);
        let instance = nodes_with_two_options(31);
        assert_eq!(solve(&instance, Limits::default()), Err(TooManyAssignments));
        assert_eq!(
            TooManyAssignments.to_string(),
            "the instance has more than 1073741824 assignments to enumerate"
        );
    }

    #[test]
    fn refuses_an_instance_whose_assignment_count_overflows() {
        let instance = nodes_with_two_options(70);
        assert_eq!(solve(&instance, limited_to(1)), Err(TooManyAssignments));
    }

    #[test]
    fn accepts_an_instance_at_the_enumeration_limit() {
        let instance = nodes_with_two_options(30);
        let report = solve(&instance, limited_to(1)).unwrap();
        assert_eq!(report.outcome.status(), Status::Feasible);
    }

    #[test]
    fn stopping_before_the_first_assignment_is_unknown() {
        let instance = two_nodes().unwrap();
        let report = solve(&instance, limited_to(0)).unwrap();
        assert_eq!(report.outcome, Outcome::Unknown { lower_bound: None });
        assert_eq!(report.statistics.nodes, 0);
    }

    #[test]
    fn stopping_on_the_time_limit_is_unknown() {
        let instance = two_nodes().unwrap();
        let limits = Limits {
            time: Some(Duration::ZERO),
            ..Limits::default()
        };
        let report = solve(&instance, limits).unwrap();
        assert_eq!(report.outcome.status(), Status::Unknown);
    }

    #[test]
    fn stopping_with_a_solution_is_feasible_with_the_best_so_far() {
        let instance = two_nodes().unwrap();
        let report = solve(&instance, limited_to(2)).unwrap();
        let solution = Solution::new(vec![0, 0], 3).unwrap();
        let outcome = Outcome::Feasible {
            solution,
            lower_bound: None,
        };
        assert_eq!(report.outcome, outcome);
        assert_eq!(report.statistics.nodes, 2);
    }

    #[test]
    fn stopping_at_the_optimum_is_still_only_feasible() {
        let instance = two_nodes().unwrap();
        let report = solve(&instance, limited_to(3)).unwrap();
        assert_eq!(report.outcome.status(), Status::Feasible);
        assert_eq!(report.outcome.solution().unwrap().cost(), -6);
    }

    #[test]
    fn stopping_among_forbidden_assignments_is_not_infeasible() {
        let mut builder = Instance::<i64>::builder();
        builder.add_node(vec![FORBIDDEN, FORBIDDEN, 1]).unwrap();
        let instance = builder.build().unwrap();
        let report = solve(&instance, limited_to(2)).unwrap();
        assert_eq!(report.outcome.status(), Status::Unknown);
    }

    #[test]
    fn a_limit_that_the_full_search_reaches_keeps_the_proof() {
        let instance = two_nodes().unwrap();
        let report = solve(&instance, limited_to(6)).unwrap();
        assert_eq!(report.outcome.status(), Status::Optimal);

        let mut builder = Instance::<i64>::builder();
        builder.add_node(vec![FORBIDDEN, FORBIDDEN]).unwrap();
        let instance = builder.build().unwrap();
        let report = solve(&instance, limited_to(2)).unwrap();
        assert_eq!(report.outcome, Outcome::Infeasible);
    }
}
