//! Instances of the quadratic assignment problem from
//! [QAPLIB](https://coral.ise.lehigh.edu/data-sets/qaplib/), as `.dat` files,
//! and their `.sln` solutions:
//!
//! ```
//! use campion_core::SolutionChecker;
//! use campion_pbqp::Instance;
//! use campion_pbqp::formats::qaplib;
//!
//! // Two facilities that exchange a flow of 3, and two locations at distance 5.
//! let file = b"2
//!
//! 0 3
//! 3 0
//!
//! 0 5
//! 5 0
//! ";
//! let instance: Instance<i64> = qaplib::read(file)?;
//! assert_eq!(instance.recompute_cost(&vec![0, 1]), Ok(30));
//! assert!(instance.recompute_cost(&vec![1, 1]).is_err());
//!
//! let solution = qaplib::read_solution::<i64>(b"2 30\n1 2\n")?;
//! assert_eq!(instance.check(&solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Instances
//!
//! A `.dat` file holds the size n and then two n by n integer matrices, A and
//! B, each in row-major order. The file is a stream of tokens, and line breaks
//! mean nothing. QAPLIB states the problem as choosing a permutation p of the
//! n locations that minimises the sum over all i and j of `a_ij·b_p(i)p(j)`.
//!
//! This reader calls A the flow and B the distance: A is indexed by
//! facilities, and B by locations. QAPLIB itself does not fix the roles, and
//! in some instances A holds the distances, but the problem only depends on
//! which matrix is indexed by what.
//!
//! The instance has one node per facility, node `i` for facility `i + 1`, and
//! option `k` of every node is location `k + 1`. Then:
//!
//! - **Unary costs.** Option `k` of node `i` costs `a_ii·b_kk`.
//! - **Edges.** Every two facilities `i < j` have an edge, so the graph is
//!   complete. Its entry for locations `k ≠ l` is `a_ij·b_kl + a_ji·b_lk`, the
//!   flow both ways, and its entry for `k = l` is infinite, since two
//!   facilities cannot share a location.
//!
//! An assignment that puts every facility in its own location therefore costs
//! the QAPLIB objective of that permutation, and every other assignment is
//! infeasible.
//!
//! Costs are integers, with zero digits for an `i64` target.
//! [`CostOutOfRange`](super::ReadErrorKind::CostOutOfRange) reports an entry
//! whose cost the target cannot hold as a finite cost, and
//! [`BuildError::CostRange`](crate::BuildError::CostRange) an instance whose
//! costs could add up to infinity. Neither has a line, because a cost combines
//! entries of both matrices.
//!
//! # Solutions
//!
//! A `.sln` file holds the size n, the cost of the permutation, and then the
//! location of each facility in turn, counted from one. [`read_solution`]
//! reads it as a solution of the instance above. It does not check that the
//! locations form a permutation or that the cost is right: the instance's
//! checker does both.

use campion_core::Solution;
use gecode_iris::{Data, Params, iris};

use super::cost::{CostFormat, check_target};
use super::{FileCost, ReadError, ReadErrorKind, at, layout_error, whole_file_error, word};
use crate::{Assignment, Instance, InstanceBuilder, NodeId};

/// Reads a `.dat` instance as the [module documentation](self#instances)
/// describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read<C: FileCost>(input: &[u8]) -> Result<Instance<C>, ReadError> {
    let spec = iris!(file = "formats/qaplib.iris");
    let data = spec.read(input, "qaplib", &Params::new()).map_err(layout_error)?;
    let flow = matrix(&data, "flow");
    let distance = matrix(&data, "distance");

    check_target::<C>(CostFormat::Int)?;
    let digits = C::target_digits(CostFormat::Int, None);
    let mut builder = C::builder(digits).map_err(whole_file_error)?;
    add_nodes(&mut builder, &flow, &distance)?;
    add_edges(&mut builder, &flow, &distance)?;
    builder.build().map_err(whole_file_error)
}

/// Reads a `.sln` solution as the [module documentation](self#solutions)
/// describes.
///
/// Returns [`InvalidCost`](super::ReadErrorKind::InvalidCost) for a cost that
/// is not an integer or that no solution can have, such as infinity.
pub fn read_solution<C: FileCost>(input: &[u8]) -> Result<Solution<C, Assignment>, ReadError> {
    let spec = iris!(file = "formats/qaplib_solution.iris");
    let data = spec
        .read(input, "qaplib_solution", &Params::new())
        .map_err(layout_error)?;
    let digits = C::target_digits(CostFormat::Int, None);
    let token = word(&data, "cost", &[]);
    let cost = C::parse_finite(token, CostFormat::Int, digits).map_err(at(None))?;
    let locations = data
        .value("locations", &[])
        .and_then(|value| value.as_ints())
        .expect("the spec defines these integers");
    let assignment = locations.iter().map(|&location| location as usize - 1).collect();
    Solution::new(assignment, cost).ok_or_else(|| {
        at(None)(ReadErrorKind::InvalidCost {
            token: token.to_owned(),
        })
    })
}

/// A square matrix of the file, as rows.
type Matrix = Vec<Vec<i64>>;

fn matrix(data: &Data, name: &str) -> Matrix {
    let size = data.int("size").expect("the spec defines this integer") as usize;
    let row = |index| {
        data.value(name, &[index])
            .and_then(|value| value.as_ints())
            .expect("the spec defines every row")
            .to_vec()
    };
    (0..size).map(row).collect()
}

/// Adds the node of each facility, whose costs are its flow to itself.
fn add_nodes<C: FileCost>(builder: &mut InstanceBuilder<C>, flow: &Matrix, distance: &Matrix) -> Result<(), ReadError> {
    for (facility, flows) in flow.iter().enumerate() {
        let costs = (0..distance.len())
            .map(|location| cost(&[(flows[facility], distance[location][location])]))
            .collect::<Result<Vec<C>, _>>()
            .map_err(at(None))?;
        builder.add_node(costs).map_err(whole_file_error)?;
    }
    Ok(())
}

/// Adds an edge between every two facilities, with the flow both ways between
/// two distinct locations and infinity for a shared one.
fn add_edges<C: FileCost>(builder: &mut InstanceBuilder<C>, flow: &Matrix, distance: &Matrix) -> Result<(), ReadError> {
    let size = flow.len();
    let pairs = (0..size).flat_map(|first| (first + 1..size).map(move |second| (first, second)));
    for (first, second) in pairs {
        let mut costs = Vec::with_capacity(size * size);
        // Entry (k, l) has facility `first` at location k and `second` at l.
        for (k, distances) in distance.iter().enumerate() {
            for (l, &forward) in distances.iter().enumerate() {
                let cost = if k == l {
                    Ok(C::INFINITY)
                } else {
                    cost(&[(flow[first][second], forward), (flow[second][first], distance[l][k])])
                };
                costs.push(cost.map_err(at(None))?);
            }
        }
        let matrix = builder.add_matrix(size, size, costs).map_err(whole_file_error)?;
        builder
            .add_edge(NodeId::new(first), NodeId::new(second), matrix)
            .map_err(whole_file_error)?;
    }
    Ok(())
}

/// Converts the sum of the products of `pairs` to a finite cost of `C`, or
/// reports it as out of range. The sum goes through its decimal text so that
/// `C` applies the range check it gives every file cost.
fn cost<C: FileCost>(pairs: &[(i64, i64)]) -> Result<C, ReadErrorKind> {
    let sum = pairs.iter().try_fold(0i128, |sum, &(left, right)| {
        sum.checked_add(i128::from(left) * i128::from(right))
    });
    let Some(sum) = sum else {
        let terms: Vec<String> = pairs.iter().map(|(left, right)| format!("{left}·{right}")).collect();
        return Err(ReadErrorKind::CostOutOfRange {
            token: terms.join(" + "),
        });
    };
    C::parse_finite(&sum.to_string(), CostFormat::Int, 0)
}
