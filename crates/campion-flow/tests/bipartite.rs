//! The bipartite builders against the oracle, exhaustive search, minimum-cost assignment
//! and the checks, on generated and hand-made problems.

use campion_flow::bipartite::{BMatching, BipartiteOutcome, BuildError, Link, Quota, SemiAssignment, Transportation};
use campion_flow::{FlowOutcome, Network, brute_force};
use campion_graph::assignment::{AssignmentOutcome, minimum_assignment};
use campion_graph::{Graph, Sides};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

fn link(row: u32, column: u32, cost: i64) -> Link<i64> {
    Link { row, column, cost }
}

/// A stream of small random numbers from one seed.
struct Draws {
    seed: u64,
    index: usize,
}

impl Draws {
    fn new(seed: u64) -> Self {
        Self { seed, index: 0 }
    }

    /// Returns a number in `low..=high`.
    fn between(&mut self, low: i64, high: i64) -> i64 {
        self.index += 1;
        low + (scrambled(self.seed, self.index) % (high - low + 1) as u64) as i64
    }

    fn chance(&mut self, numerator: i64, denominator: i64) -> bool {
        self.between(1, denominator) <= numerator
    }
}

/// Links between some of the pairs of `rows` and `columns`, each kept with chance
/// `keep` in 4, with costs in −3..=5.
fn random_links(draws: &mut Draws, rows: u32, columns: u32, keep: i64) -> Vec<Link<i64>> {
    let mut links = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            if draws.chance(keep, 4) {
                let cost = draws.between(-3, 5);
                links.push(Link { row, column, cost });
            }
        }
    }
    links
}

#[derive(Debug, Clone)]
struct TransportationProblem {
    supplies: Vec<i64>,
    demands: Vec<i64>,
    links: Vec<Link<i64>>,
}

impl TransportationProblem {
    fn random(seed: u64) -> Self {
        let mut draws = Draws::new(seed);
        let rows = draws.between(1, 3) as u32;
        let columns = draws.between(1, 3) as u32;
        let supplies: Vec<i64> = (0..rows).map(|_| draws.between(0, 3)).collect();
        let mut demands = vec![0; columns as usize];
        for _ in 0..supplies.iter().sum::<i64>() {
            demands[draws.between(0, i64::from(columns) - 1) as usize] += 1;
        }
        let links = random_links(&mut draws, rows, columns, 3);
        Self {
            supplies,
            demands,
            links,
        }
    }

    fn build(&self) -> Transportation<i64> {
        Transportation::new(&self.supplies, &self.demands, &self.links).unwrap()
    }
}

#[derive(Debug, Clone)]
struct BMatchingProblem {
    row_degrees: Vec<i64>,
    column_degrees: Vec<i64>,
    links: Vec<Link<i64>>,
}

impl BMatchingProblem {
    fn random(seed: u64) -> Self {
        let mut draws = Draws::new(seed);
        let rows = draws.between(0, 3) as u32;
        let columns = draws.between(0, 3) as u32;
        let row_degrees = (0..rows).map(|_| draws.between(0, 2)).collect();
        let column_degrees = (0..columns).map(|_| draws.between(0, 2)).collect();
        let links = random_links(&mut draws, rows, columns, 3);
        Self {
            row_degrees,
            column_degrees,
            links,
        }
    }

    fn build(&self) -> BMatching<i64> {
        BMatching::new(&self.row_degrees, &self.column_degrees, &self.links).unwrap()
    }

    /// Returns the least cost of a perfect b-matching, by trying every set of links.
    fn exhaustive_cost(&self) -> Option<i64> {
        (0..1_u32 << self.links.len())
            .filter_map(|set| {
                let chosen: Vec<usize> = (0..self.links.len()).filter(|&link| set >> link & 1 == 1).collect();
                self.chosen_cost(&chosen)
            })
            .min()
    }

    /// Returns the cost of `chosen` links if they form a perfect b-matching.
    fn chosen_cost(&self, chosen: &[usize]) -> Option<i64> {
        let mut row_degrees = vec![0; self.row_degrees.len()];
        let mut column_degrees = vec![0; self.column_degrees.len()];
        for &link in chosen {
            row_degrees[self.links[link].row as usize] += 1;
            column_degrees[self.links[link].column as usize] += 1;
        }
        let is_perfect = row_degrees == self.row_degrees && column_degrees == self.column_degrees;
        is_perfect.then(|| chosen.iter().map(|&link| self.links[link].cost).sum())
    }
}

#[derive(Debug, Clone)]
struct SemiAssignmentProblem {
    rows: u32,
    quotas: Vec<Quota>,
    links: Vec<Link<i64>>,
}

impl SemiAssignmentProblem {
    fn random(seed: u64) -> Self {
        let mut draws = Draws::new(seed);
        let rows = draws.between(0, 4) as u32;
        let columns = draws.between(1, 3) as u32;
        let quotas = (0..columns)
            .map(|_| {
                let lower = draws.between(0, 1);
                Quota {
                    lower,
                    upper: lower + draws.between(0, 2),
                }
            })
            .collect();
        let links = random_links(&mut draws, rows, columns, 3);
        Self { rows, quotas, links }
    }

    fn build(&self) -> SemiAssignment<i64> {
        SemiAssignment::new(self.rows, &self.quotas, &self.links).unwrap()
    }

    /// Returns the least cost of a semi-assignment, by trying every column per row.
    fn exhaustive_cost(&self) -> Option<i64> {
        let columns = self.quotas.len() as u32;
        (0..columns.pow(self.rows))
            .filter_map(|code| {
                let assigned: Vec<u32> = (0..self.rows).map(|row| code / columns.pow(row) % columns).collect();
                self.assigned_cost(&assigned)
            })
            .min()
    }

    /// Returns the cost of assigning each row its column in `assigned`, if every row has a
    /// link to its column and every column's count meets its quota.
    fn assigned_cost(&self, assigned: &[u32]) -> Option<i64> {
        let mut counts = vec![0; self.quotas.len()];
        let mut cost = 0;
        for (row, &column) in assigned.iter().enumerate() {
            let pair = |link: &&Link<i64>| link.row == row as u32 && link.column == column;
            cost += self.links.iter().find(pair)?.cost;
            counts[column as usize] += 1;
        }
        let meets_quotas = counts
            .iter()
            .zip(&self.quotas)
            .all(|(&count, quota)| quota.lower <= count && count <= quota.upper);
        meets_quotas.then_some(cost)
    }
}

/// Confirms `outcome` by the network's checks, and returns its solution and cost, or
/// `None` if it is infeasible.
fn checked<S>(network: &Network<i64>, outcome: BipartiteOutcome<S, i64>) -> Option<(S, i64)> {
    match outcome {
        BipartiteOutcome::Optimal { solution, cost, flow } => {
            assert_eq!(network.check_optimal(&flow), Ok(cost));
            Some((solution, cost))
        }
        BipartiteOutcome::Infeasible(cut) => {
            assert_eq!(network.check_infeasible(&cut), Ok(()));
            None
        }
    }
}

/// Returns the optimal cost that the oracle finds for `network`, or `None` if it is
/// infeasible.
fn oracle_cost(network: &Network<i64>) -> Option<i64> {
    match brute_force::solve(network).unwrap() {
        FlowOutcome::Optimal(optimal) => Some(network.check_optimal(&optimal).unwrap()),
        FlowOutcome::Infeasible(_) => None,
        FlowOutcome::Unbounded(_) => panic!("a builder's network is never unbounded"),
    }
}

#[test]
fn transportation_agrees_with_the_oracle_and_its_shipments_meet_the_problem() {
    let mut feasible = 0;
    for seed in 0..300 {
        let problem = TransportationProblem::random(seed);
        let transportation = problem.build();
        let network = transportation.network();
        let found = checked(network, transportation.solve().unwrap());
        assert_eq!(
            found.as_ref().map(|&(_, cost)| cost),
            oracle_cost(network),
            "seed {seed}"
        );

        let Some((shipments, cost)) = found else { continue };
        feasible += 1;
        let mut sent = vec![0; problem.supplies.len()];
        let mut received = vec![0; problem.demands.len()];
        let mut shipped_cost = 0;
        for (link, &shipment) in problem.links.iter().zip(&shipments) {
            assert!(shipment >= 0);
            sent[link.row as usize] += shipment;
            received[link.column as usize] += shipment;
            shipped_cost += shipment * link.cost;
        }
        assert_eq!((sent, received), (problem.supplies, problem.demands), "seed {seed}");
        assert_eq!(shipped_cost, cost);
    }
    assert!((1..300).contains(&feasible));
}

#[test]
fn b_matching_agrees_with_the_oracle_and_exhaustive_search_and_its_links_are_perfect() {
    let mut feasible = 0;
    for seed in 0..300 {
        let problem = BMatchingProblem::random(seed);
        let matching = problem.build();
        let network = matching.network();
        let found = checked(network, matching.solve().unwrap());
        let cost = found.as_ref().map(|&(_, cost)| cost);
        assert_eq!(cost, oracle_cost(network), "seed {seed}");
        assert_eq!(cost, problem.exhaustive_cost(), "seed {seed}: {problem:?}");

        let Some((chosen, cost)) = found else { continue };
        feasible += 1;
        assert!(chosen.is_sorted());
        assert_eq!(problem.chosen_cost(&chosen), Some(cost), "seed {seed}");
    }
    assert!((1..300).contains(&feasible));
}

#[test]
fn semi_assignment_agrees_with_the_oracle_and_exhaustive_search_and_meets_its_quotas() {
    let mut feasible = 0;
    for seed in 0..300 {
        let problem = SemiAssignmentProblem::random(seed);
        let assignment = problem.build();
        let network = assignment.network();
        let found = checked(network, assignment.solve().unwrap());
        let cost = found.as_ref().map(|&(_, cost)| cost);
        assert_eq!(cost, oracle_cost(network), "seed {seed}");
        assert_eq!(cost, problem.exhaustive_cost(), "seed {seed}: {problem:?}");

        let Some((columns, cost)) = found else { continue };
        feasible += 1;
        assert_eq!(problem.assigned_cost(&columns), Some(cost), "seed {seed}");
    }
    assert!((1..300).contains(&feasible));
}

#[test]
fn transportation_meets_a_demand_in_full_although_shipping_less_would_be_cheaper() {
    // Every shipment costs something, so shipping nothing would cost least.
    let links = [link(0, 0, 2), link(0, 1, 5), link(1, 1, 1)];
    let transportation = Transportation::new(&[3, 1], &[2, 2], &links).unwrap();

    let found = checked(transportation.network(), transportation.solve().unwrap());
    assert_eq!(found, Some((vec![2, 1, 1], 10)));
}

#[test]
fn b_matching_is_perfect_although_a_smaller_matching_would_be_cheaper() {
    // The link of cost −5 alone is the cheapest matching of degree at most 1, but it
    // leaves row 1 and column 1 unmatched.
    let links = [link(0, 0, -5), link(0, 1, 1), link(1, 0, 1)];
    let matching = BMatching::new(&[1, 1], &[1, 1], &links).unwrap();

    let found = checked(matching.network(), matching.solve().unwrap());
    assert_eq!(found, Some((vec![1, 2], 2)));
}

#[test]
fn semi_assignment_meets_a_lower_quota_at_a_higher_cost() {
    // Both rows cost nothing in column 0, but column 1 must take one of them.
    let links = [link(0, 0, 0), link(0, 1, 4), link(1, 0, 0), link(1, 1, 3)];
    let quotas = [Quota { lower: 0, upper: 2 }, Quota { lower: 1, upper: 2 }];
    let assignment = SemiAssignment::new(2, &quotas, &links).unwrap();

    let found = checked(assignment.network(), assignment.solve().unwrap());
    assert_eq!(found, Some((vec![0, 1], 3)));
}

#[test]
fn unbalanced_transportation_is_refused() {
    let links = [link(0, 0, 1)];
    assert_eq!(
        Transportation::new(&[3], &[2], &links),
        Err(BuildError::Unbalanced { supply: 3, demand: 2 })
    );
}

#[test]
fn problems_without_a_solution_give_a_cut() {
    // The degrees of the rows total 2 and those of the columns 1.
    let links = [link(0, 0, 1), link(1, 0, 1)];
    let matching = BMatching::new(&[1, 1], &[1], &links).unwrap();
    assert_eq!(checked(matching.network(), matching.solve().unwrap()), None);

    // Row 1 has no link.
    let quotas = [Quota { lower: 0, upper: 2 }];
    let assignment = SemiAssignment::new(2, &quotas, &links[..1]).unwrap();
    assert_eq!(checked(assignment.network(), assignment.solve().unwrap()), None);

    // Column 1 can only be reached from row 1, which has less to send than it demands.
    let links = [link(0, 0, 1), link(1, 1, 1)];
    let transportation = Transportation::new(&[2, 1], &[1, 2], &links).unwrap();
    assert_eq!(checked(transportation.network(), transportation.solve().unwrap()), None);
}

#[test]
fn unit_problems_on_square_instances_cost_what_minimum_assignment_does() {
    for seed in 0..200 {
        let mut draws = Draws::new(seed);
        let size = draws.between(1, 4) as u32;
        let links = random_links(&mut draws, size, size, 3);
        let rows: Vec<u32> = links.iter().map(|link| link.row).collect();
        let columns: Vec<u32> = links.iter().map(|link| size + link.column).collect();
        let costs: Vec<i64> = links.iter().map(|link| link.cost).collect();
        let graph = Graph::from_edges(2 * size, &rows, &columns).unwrap();
        let sides = Sides::new(&graph, (0..2 * size).map(|node| node >= size).collect()).unwrap();
        let expected = match minimum_assignment(&graph, &sides, &costs).unwrap() {
            AssignmentOutcome::Optimal(found) => Some(found.cost),
            AssignmentOutcome::Infeasible { .. } => None,
        };

        let units = vec![1; size as usize];
        let transportation = Transportation::new(&units, &units, &links).unwrap();
        let shipped = checked(transportation.network(), transportation.solve().unwrap());
        assert_eq!(shipped.map(|(_, cost)| cost), expected, "seed {seed}");

        let quotas = vec![Quota { lower: 0, upper: 1 }; size as usize];
        let assignment = SemiAssignment::new(size, &quotas, &links).unwrap();
        let assigned = checked(assignment.network(), assignment.solve().unwrap());
        assert_eq!(assigned.map(|(_, cost)| cost), expected, "seed {seed}");
    }
}

/// Renumbers rows and columns by `row_order` and `column_order`, which give each old
/// index its new one, and reorders the links by `link_order`.
fn permuted_links(
    links: &[Link<i64>],
    row_order: &[usize],
    column_order: &[usize],
    link_order: &[usize],
) -> Vec<Link<i64>> {
    link_order
        .iter()
        .map(|&index| {
            let link = links[index];
            Link {
                row: row_order[link.row as usize] as u32,
                column: column_order[link.column as usize] as u32,
                cost: link.cost,
            }
        })
        .collect()
}

/// Moves each value to the new index that `order` gives its old one.
fn permuted<T: Copy>(values: &[T], order: &[usize]) -> Vec<T> {
    let mut old_indices: Vec<usize> = (0..values.len()).collect();
    old_indices.sort_by_key(|&index| order[index]);
    old_indices.iter().map(|&index| values[index]).collect()
}

fn optimal_cost<S>(outcome: BipartiteOutcome<S, i64>) -> Option<i64> {
    match outcome {
        BipartiteOutcome::Optimal { cost, .. } => Some(cost),
        BipartiteOutcome::Infeasible(_) => None,
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn permuting_rows_columns_and_links_leaves_the_optimal_cost_unchanged(seed in any::<u64>(), salt in any::<u64>()) {
        let rows = |count: usize| shuffled(count, salt);
        let columns = |count: usize| shuffled(count, salt.wrapping_add(1));
        let links = |count: usize| shuffled(count, salt.wrapping_add(2));

        let problem = TransportationProblem::random(seed);
        let (row_order, column_order) = (rows(problem.supplies.len()), columns(problem.demands.len()));
        let moved = Transportation::new(
            &permuted(&problem.supplies, &row_order),
            &permuted(&problem.demands, &column_order),
            &permuted_links(&problem.links, &row_order, &column_order, &links(problem.links.len())),
        )
        .unwrap();
        prop_assert_eq!(optimal_cost(moved.solve().unwrap()), optimal_cost(problem.build().solve().unwrap()));

        let problem = BMatchingProblem::random(seed);
        let (row_order, column_order) = (rows(problem.row_degrees.len()), columns(problem.column_degrees.len()));
        let moved = BMatching::new(
            &permuted(&problem.row_degrees, &row_order),
            &permuted(&problem.column_degrees, &column_order),
            &permuted_links(&problem.links, &row_order, &column_order, &links(problem.links.len())),
        )
        .unwrap();
        prop_assert_eq!(optimal_cost(moved.solve().unwrap()), optimal_cost(problem.build().solve().unwrap()));

        let problem = SemiAssignmentProblem::random(seed);
        let (row_order, column_order) = (rows(problem.rows as usize), columns(problem.quotas.len()));
        let moved = SemiAssignment::new(
            problem.rows,
            &permuted(&problem.quotas, &column_order),
            &permuted_links(&problem.links, &row_order, &column_order, &links(problem.links.len())),
        )
        .unwrap();
        prop_assert_eq!(optimal_cost(moved.solve().unwrap()), optimal_cost(problem.build().solve().unwrap()));
    }
}
