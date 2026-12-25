use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Cost, Direction, SolutionChecker};

use crate::model::{Assignment, EdgeId, Instance, NodeId};

/// Recomputes costs from the original tables alone. This code shares nothing
/// with the solvers, so that a mistake in a solver cannot hide here too.
///
/// The sum takes the nodes and then the edges, each in id order. An `f64`
/// solver must add in the same order to claim a cost that passes the exact
/// comparison in [`SolutionChecker::check`].
impl<C: Cost> SolutionChecker for Instance<C> {
    type Cost = C;
    type Assignment = Assignment;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, assignment: &Assignment) -> Result<C, Violation> {
        if assignment.len() != self.node_count() {
            return Err(Violation::WrongLength {
                expected: self.node_count(),
                found: assignment.len(),
            });
        }

        let mut total = C::ZERO;
        for (index, node) in self.nodes().iter().enumerate() {
            let option = assignment[index];
            let id = NodeId::new(index);
            let cost = self
                .vector(node.original_costs())
                .get(option)
                .ok_or(Violation::OutOfDomain { node: id, option })?;
            if cost.is_infinite() {
                return Err(Violation::ForbiddenOption { node: id, option });
            }
            total = total.plus(cost.clone());
        }

        for (index, edge) in self.edges().iter().enumerate() {
            let first_option = assignment[edge.first().index()];
            let second_option = assignment[edge.second().index()];
            let cost = self.matrix(edge.original_matrix()).cost(first_option, second_option);
            if cost.is_infinite() {
                return Err(Violation::ForbiddenPair {
                    edge: EdgeId(index),
                    first_option,
                    second_option,
                });
            }
            total = total.plus(cost);
        }
        Ok(total)
    }
}

/// The reason an assignment is not a solution of an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The assignment does not have exactly one option per node.
    WrongLength { expected: usize, found: usize },
    /// The node has no such option.
    OutOfDomain { node: NodeId, option: usize },
    /// The node's cost vector forbids this option.
    ForbiddenOption { node: NodeId, option: usize },
    /// The edge's matrix forbids this pair of options.
    ForbiddenPair {
        edge: EdgeId,
        first_option: usize,
        second_option: usize,
    },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLength { expected, found } => {
                write!(formatter, "the assignment needs {expected} options but has {found}")
            }
            Self::OutOfDomain { node, option } => {
                write!(formatter, "node {} has no option {option}", node.index())
            }
            Self::ForbiddenOption { node, option } => {
                write!(formatter, "option {option} of node {} is forbidden", node.index())
            }
            Self::ForbiddenPair {
                edge,
                first_option,
                second_option,
            } => write!(
                formatter,
                "edge {} forbids options {first_option} and {second_option}",
                edge.index()
            ),
        }
    }
}

impl Error for Violation {}

#[cfg(test)]
mod tests {
    use campion_core::{CheckError, Solution};

    use super::*;

    const FORBIDDEN: i64 = i64::MAX;

    /// Two nodes joined by one edge, given with the endpoints swapped so that
    /// the instance stores the transpose of the matrix below.
    fn instance() -> Instance<i64> {
        let mut builder = Instance::builder();
        let first = builder.add_node(vec![-2, 3, FORBIDDEN]).unwrap();
        let second = builder.add_node(vec![1, 4]).unwrap();
        let matrix = builder.add_matrix(2, 3, vec![10, FORBIDDEN, 0, 20, 30, 0]).unwrap();
        builder.add_edge(second, first, matrix).unwrap();
        builder.build().unwrap()
    }

    fn violation(assignment: Assignment) -> Violation {
        instance().recompute_cost(&assignment).unwrap_err()
    }

    #[test]
    fn recomputes_the_cost_from_the_original_tables() {
        assert_eq!(instance().recompute_cost(&vec![0, 0]), Ok(9));
        assert_eq!(instance().recompute_cost(&vec![0, 1]), Ok(22));
        assert_eq!(instance().recompute_cost(&vec![1, 1]), Ok(37));
    }

    #[test]
    fn recomputes_the_empty_sum_of_an_instance_without_nodes() {
        let instance = Instance::<i64>::builder().build().unwrap();
        assert_eq!(instance.recompute_cost(&vec![]), Ok(0));
    }

    #[test]
    fn accepts_a_correct_claim() {
        let claimed = Solution::new(vec![0, 0], 9).unwrap();
        assert_eq!(instance().check(&claimed), Ok(()));
    }

    #[test]
    fn rejects_a_wrong_claimed_cost() {
        let claimed = Solution::new(vec![0, 0], 8).unwrap();
        assert_eq!(
            instance().check(&claimed),
            Err(CheckError::WrongCost {
                claimed: 8,
                recomputed: 9
            })
        );
    }

    #[test]
    fn a_normalised_cost_is_a_wrong_claim() {
        // The normalised tables give 0 + 1 + 10 for this assignment.
        let claimed = Solution::new(vec![0, 0], 11).unwrap();
        assert!(matches!(instance().check(&claimed), Err(CheckError::WrongCost { .. })));
    }

    #[test]
    fn rejects_a_violating_claim() {
        let claimed = Solution::new(vec![0], 0).unwrap();
        assert!(matches!(instance().check(&claimed), Err(CheckError::Violation(_))));
    }

    #[test]
    fn rejects_an_incomplete_assignment() {
        let expected = Violation::WrongLength { expected: 2, found: 1 };
        assert_eq!(violation(vec![0]), expected);
        assert_eq!(expected.to_string(), "the assignment needs 2 options but has 1");
    }

    #[test]
    fn rejects_an_assignment_with_too_many_options() {
        assert_eq!(
            violation(vec![0, 0, 0]),
            Violation::WrongLength { expected: 2, found: 3 }
        );
    }

    #[test]
    fn rejects_an_out_of_domain_option() {
        let expected = Violation::OutOfDomain {
            node: NodeId::new(1),
            option: 2,
        };
        assert_eq!(violation(vec![0, 2]), expected);
        assert_eq!(expected.to_string(), "node 1 has no option 2");
    }

    #[test]
    fn rejects_a_forbidden_option() {
        let expected = Violation::ForbiddenOption {
            node: NodeId::new(0),
            option: 2,
        };
        assert_eq!(violation(vec![2, 0]), expected);
        assert_eq!(expected.to_string(), "option 2 of node 0 is forbidden");
    }

    #[test]
    fn rejects_a_forbidden_pair() {
        let expected = Violation::ForbiddenPair {
            edge: EdgeId(0),
            first_option: 1,
            second_option: 0,
        };
        assert_eq!(violation(vec![1, 0]), expected);
        assert_eq!(expected.to_string(), "edge 0 forbids options 1 and 0");
    }

    #[test]
    fn rejects_forbidden_choices_in_f64() {
        let mut builder = Instance::<f64>::builder();
        builder.add_node(vec![f64::INFINITY, -0.5]).unwrap();
        let instance = builder.build().unwrap();
        assert_eq!(instance.recompute_cost(&vec![1]), Ok(-0.5));
        assert_eq!(
            instance.recompute_cost(&vec![0]),
            Err(Violation::ForbiddenOption {
                node: NodeId::new(0),
                option: 0
            })
        );
    }
}
