//! Successive shortest paths against the oracle and the checks, on generated and
//! hand-built networks, warm and cold, re-solved over borrowed data, on `i64` and `f64`.

use campion_flow::brute_force;
use campion_flow::generators::{Netgen, small_network};
use campion_flow::ssp::{SspOutcome, SspWorkspace, solve};
use campion_flow::{Arc, FlowCost, FlowOutcome, INFINITE_CAPACITY, InfeasibleCut, Network, NetworkError, NetworkView};
use campion_graph::Digraph;
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

fn arc(lower: i64, capacity: i64, cost: i64) -> Arc<i64> {
    Arc { lower, capacity, cost }
}

fn network(nodes: u32, ends: &[(u32, u32)], supplies: Vec<i64>, arcs: Vec<Arc<i64>>) -> Network<i64> {
    let tails: Vec<u32> = ends.iter().map(|&(tail, _)| tail).collect();
    let heads: Vec<u32> = ends.iter().map(|&(_, head)| head).collect();
    Network::new(Digraph::from_edges(nodes, &tails, &heads).unwrap(), supplies, arcs).unwrap()
}

/// The small network of a seed, from 0 to 5 nodes and up to 9 edges, as the oracle's tests
/// draw them.
fn small(seed: u64) -> Network<i64> {
    let nodes = (seed % 6) as u32;
    let edges = if nodes == 0 { 0 } else { (seed / 6 % 10) as u32 };
    small_network(nodes, edges, seed).unwrap()
}

/// Confirms `outcome` by its check, and returns the optimal cost, or `None` for another
/// outcome.
fn checked_cost<C: FlowCost>(network: &Network<C>, outcome: &FlowOutcome<C>) -> Option<C> {
    let checked = match outcome {
        FlowOutcome::Optimal(optimal) => return Some(network.check_optimal(optimal).unwrap()),
        FlowOutcome::Infeasible(cut) => network.check_infeasible(cut),
        FlowOutcome::Unbounded(unbounded) => network.check_unbounded(unbounded),
    };
    assert_eq!(checked, Ok(()), "{network:?} gave {outcome:?}");
    None
}

/// The kind of an outcome, with the optimal cost of an optimal one.
#[derive(Debug, PartialEq)]
enum Kind {
    Optimal(i64),
    Infeasible,
    Unbounded,
}

fn checked_kind(network: &Network<i64>, outcome: &FlowOutcome<i64>) -> Kind {
    match (outcome, checked_cost(network, outcome)) {
        (FlowOutcome::Optimal(_), Some(cost)) => Kind::Optimal(cost),
        (FlowOutcome::Infeasible(_), _) => Kind::Infeasible,
        (FlowOutcome::Unbounded(_), _) => Kind::Unbounded,
        (FlowOutcome::Optimal(_), None) => unreachable!("an optimal outcome has a cost"),
    }
}

#[test]
fn every_result_on_small_networks_agrees_with_the_oracle_and_passes_its_check() {
    let mut kinds = Vec::new();
    for seed in 0..600 {
        let network = small(seed);
        let kind = checked_kind(&network, &solve(&network).unwrap());
        let oracle = checked_kind(&network, &brute_force::solve(&network).unwrap());
        assert_eq!(kind, oracle, "seed {seed}: {network:?}");
        kinds.push(kind);
    }

    assert!(kinds.iter().any(|kind| matches!(kind, Kind::Optimal(_))));
    assert!(kinds.contains(&Kind::Infeasible));
    assert!(kinds.contains(&Kind::Unbounded));
}

#[test]
fn flow_goes_round_a_negative_cycle_of_finite_edges_without_supplies() {
    // A circulation round nodes 0 and 1 earns 2 a unit, up to the capacity of 3 of edge 0,
    // and a self-loop of negative cost fills up on its own.
    let network = network(
        2,
        &[(0, 1), (1, 0), (1, 1)],
        vec![0, 0],
        vec![arc(0, 3, -3), arc(0, INFINITE_CAPACITY, 1), arc(1, 4, -1)],
    );

    let FlowOutcome::Optimal(optimal) = solve(&network).unwrap() else {
        panic!("the network is feasible and bounded")
    };

    assert_eq!(optimal.flows, [3, 3, 4]);
    assert_eq!(network.check_optimal(&optimal), Ok(-10));
}

#[test]
fn a_negative_infinite_edge_against_a_finite_one_gives_a_bounded_optimum() {
    let network = network(
        2,
        &[(0, 1), (1, 0)],
        vec![0, 0],
        vec![arc(0, INFINITE_CAPACITY, -2), arc(0, 1, 1)],
    );

    let FlowOutcome::Optimal(optimal) = solve(&network).unwrap() else {
        panic!("the network is feasible and bounded")
    };

    assert_eq!(optimal.flows, [1, 1]);
    assert_eq!(network.check_optimal(&optimal), Ok(-1));
}

#[test]
fn disconnected_components_each_solve() {
    // Nodes 0 to 2 send along the cheaper of two routes, nodes 3 and 4 along their only
    // edge, and node 5 is alone.
    let network = network(
        6,
        &[(0, 1), (1, 2), (0, 2), (3, 4)],
        vec![2, 0, -2, 1, -1, 0],
        vec![arc(0, 2, 1), arc(0, 2, 1), arc(0, 2, 5), arc(0, 1, 7)],
    );

    let FlowOutcome::Optimal(optimal) = solve(&network).unwrap() else {
        panic!("the network is feasible")
    };

    assert_eq!(optimal.flows, [2, 2, 0, 1]);
    assert_eq!(network.check_optimal(&optimal), Ok(11));
}

#[test]
fn a_negative_cycle_of_infinite_edges_in_an_infeasible_network_gives_infeasible() {
    // Node 2 demands 3 units through an edge of capacity 2, beside a cycle that would earn
    // without limit.
    let network = network(
        3,
        &[(0, 1), (1, 0), (0, 2)],
        vec![3, 0, -3],
        vec![
            arc(0, INFINITE_CAPACITY, -2),
            arc(0, INFINITE_CAPACITY, 1),
            arc(0, 2, 1),
        ],
    );

    let outcome = solve(&network).unwrap();

    assert_eq!(
        outcome,
        FlowOutcome::Infeasible(InfeasibleCut {
            inside: vec![false, false, true]
        })
    );
    assert_eq!(checked_cost(&network, &outcome), None);
}

/// Returns `network` with its edges in the order of `order`, which lists an edge's old
/// position at its new one.
fn permuted(network: &Network<i64>, order: &[usize]) -> Network<i64> {
    let ends: Vec<(u32, u32)> = order
        .iter()
        .map(|&position| {
            let [tail, head] = network.graph().edges()[position];
            (tail.index() as u32, head.index() as u32)
        })
        .collect();
    let arcs = order.iter().map(|&position| network.arcs()[position]).collect();
    self::network(network.graph().node_count(), &ends, network.supplies().to_vec(), arcs)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn permuting_the_edges_keeps_the_outcome_and_the_optimal_cost(seed in 0_u64..10_000, salt: u64) {
        let network = small(seed);
        let order = shuffled(network.arcs().len(), salt);
        let shuffled = permuted(&network, &order);

        let kind = checked_kind(&network, &solve(&network).unwrap());
        let shuffled_kind = checked_kind(&shuffled, &solve(&shuffled).unwrap());

        prop_assert_eq!(kind, shuffled_kind);
    }
}

/// A NETGEN-like network with every second cost negative and every fifth capacity
/// infinite, so that a solve saturates, fits potentials and augments.
fn mixed_netgen(seed: u64) -> Network<i64> {
    let netgen = Netgen {
        nodes: 40,
        arcs: 160,
        sources: 4,
        sinks: 5,
        supply: 60,
        min_cost: 1,
        max_cost: 30,
        max_capacity: 12,
    };
    let base = netgen.generate(seed).unwrap();
    let arcs = base
        .arcs()
        .iter()
        .enumerate()
        .map(|(index, &terms)| Arc {
            lower: if index % 7 == 3 { 1.min(terms.capacity) } else { 0 },
            capacity: if index % 5 == 0 {
                INFINITE_CAPACITY
            } else {
                terms.capacity
            },
            // An infinite edge keeps a positive cost, so that no cycle of them is negative.
            cost: if index % 2 == 1 && index % 5 != 0 {
                -terms.cost
            } else {
                terms.cost
            },
        })
        .collect();
    Network::new(base.graph().clone(), base.supplies().to_vec(), arcs).unwrap()
}

/// Returns `network` with some costs, capacities and supplies moved, as `salt` chooses.
fn changed(network: &Network<i64>, salt: u64) -> Network<i64> {
    let draw = |index: usize, span: u64| scrambled(salt, index) % span;
    let arcs = network
        .arcs()
        .iter()
        .enumerate()
        .map(|(index, &terms)| {
            let mut terms = terms;
            if draw(index, 3) == 0 {
                terms.cost += draw(index + 1000, 21) as i64 - 10;
            }
            if !terms.is_infinite() && draw(index + 2000, 4) == 0 {
                terms.capacity = terms.lower + draw(index + 3000, 15) as i64;
            }
            terms
        })
        .collect();
    let mut supplies = network.supplies().to_vec();
    let last = supplies.len() - 1;
    let moved = draw(4000, 5) as i64;
    supplies[0] += moved;
    supplies[last] -= moved;
    Network::new(network.graph().clone(), supplies, arcs).unwrap()
}

fn cold_kind(network: &Network<i64>) -> Kind {
    checked_kind(network, &solve(network).unwrap())
}

#[test]
fn a_warm_solve_after_a_change_matches_a_cold_one() {
    let mut workspace = SspWorkspace::new();
    let mut warm_optima = 0;
    for seed in 0..20 {
        let first = mixed_netgen(seed);
        let first_kind = checked_kind(&first, &workspace.solve(&first).unwrap().to_outcome());
        assert_eq!(first_kind, cold_kind(&first));
        for salt in 0..5 {
            let next = changed(&first, seed * 100 + salt);
            let warm = workspace.solve_warm(&next).unwrap().to_outcome();
            let kind = checked_kind(&next, &warm);
            assert_eq!(kind, cold_kind(&next), "seed {seed}, salt {salt}");
            warm_optima += usize::from(matches!(kind, Kind::Optimal(_)));
        }
    }
    assert!(warm_optima > 50);
}

#[test]
fn a_warm_solve_on_small_networks_matches_a_cold_one() {
    let mut workspace = SspWorkspace::new();
    for seed in 0..600 {
        let network = small(seed);
        let warm = workspace.solve_warm(&network).unwrap().to_outcome();
        assert_eq!(checked_kind(&network, &warm), cold_kind(&network), "seed {seed}");
    }
}

#[test]
fn a_warm_solve_from_wrong_potentials_matches_a_cold_one() {
    let network = mixed_netgen(7);
    let nodes = network.supplies().len();
    let cold = cold_kind(&network);
    assert!(matches!(cold, Kind::Optimal(_)));
    let path_bound = 30 * (nodes as i64 - 1);
    let wrong: Vec<Vec<i64>> = vec![
        // In range, but unrelated to the network.
        (0..nodes).map(|node| -((scrambled(1, node) % 400) as i64)).collect(),
        (0..nodes)
            .map(|node| if node % 2 == 0 { -path_bound } else { 0 })
            .collect(),
        // Too few, too many, positive and too low.
        vec![0; nodes - 1],
        vec![0; nodes + 1],
        vec![5; nodes],
        vec![-path_bound - 1; nodes],
        vec![i64::MIN; nodes],
    ];
    let mut workspace = SspWorkspace::new();
    for potentials in &wrong {
        workspace.set_potentials(potentials);
        let warm = workspace.solve_warm(&network).unwrap().to_outcome();
        assert_eq!(checked_kind(&network, &warm), cold, "{potentials:?}");
    }
}

#[test]
fn potentials_stay_within_range_near_its_edge() {
    // With 6 nodes, k is 32, so costs up to (2⁶³ − 1) / 32 are accepted. A chain of four
    // edges of the largest negative cost, closed by an infinite edge into a finite negative
    // cycle, an infinite negative edge against a finite positive one, three units sent
    // along several routes and an isolated node push the potentials as far as the range
    // allows, while the total cost stays within i64.
    let large = i64::MAX / 32;
    let network = network(
        6,
        &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 0), (2, 3), (3, 2), (0, 4), (1, 3)],
        vec![3, 0, 0, 0, -3, 0],
        vec![
            arc(0, 1, -large),
            arc(0, 1, -large),
            arc(0, 1, -large),
            arc(0, 1, -large),
            arc(0, INFINITE_CAPACITY, large),
            arc(0, INFINITE_CAPACITY, -large),
            arc(0, 1, large),
            arc(0, 3, large - 1),
            arc(0, 2, 1),
        ],
    );
    assert_eq!(
        Network::new(
            network.graph().clone(),
            network.supplies().to_vec(),
            vec![arc(0, 1, large + 1); 9]
        ),
        Err(NetworkError::CostRange)
    );

    let mut workspace = SspWorkspace::new();
    let cold = workspace.solve(&network).unwrap().to_outcome();
    let cold_cost = checked_cost(&network, &cold);
    let warm = workspace.solve_warm(&network).unwrap().to_outcome();

    assert!(cold_cost.is_some());
    assert_eq!(checked_cost(&network, &warm), cold_cost);
    assert_eq!(cold, solve(&network).unwrap());
    assert_eq!(
        checked_kind(&network, &brute_force::solve(&network).unwrap()),
        Kind::Optimal(cold_cost.unwrap())
    );
}

fn as_f64(network: &Network<i64>) -> Result<Network<f64>, NetworkError> {
    let arcs = network
        .arcs()
        .iter()
        .map(|terms| Arc {
            lower: terms.lower,
            capacity: terms.capacity,
            cost: terms.cost as f64,
        })
        .collect();
    Network::new(network.graph().clone(), network.supplies().to_vec(), arcs)
}

#[test]
fn integer_f64_costs_give_the_integer_optimum() {
    let mut optima = 0;
    for seed in (0..600).chain(1000..1020) {
        let network = if seed < 1000 { small(seed) } else { mixed_netgen(seed) };
        let float = as_f64(&network).unwrap();
        let outcome = solve(&float).unwrap();
        let kind = match (&outcome, checked_cost(&float, &outcome)) {
            (FlowOutcome::Optimal(_), Some(cost)) => {
                optima += 1;
                Kind::Optimal(cost as i64)
            }
            (FlowOutcome::Infeasible(_), _) => Kind::Infeasible,
            (FlowOutcome::Unbounded(_), _) => Kind::Unbounded,
            (FlowOutcome::Optimal(_), None) => unreachable!("an optimal outcome has a cost"),
        };
        assert_eq!(kind, cold_kind(&network), "seed {seed}");
    }
    assert!(optima > 0);
}

#[test]
fn f64_costs_outside_the_range_are_refused() {
    // With 2 nodes, k is 8.
    let graph = Digraph::from_edges(2, &[0], &[1]).unwrap();
    let terms = |cost| Arc {
        lower: 0,
        capacity: 1,
        cost,
    };

    let at_edge = Network::new(graph.clone(), vec![1, -1], vec![terms(-f64::MAX / 8.0)]).unwrap();
    let FlowOutcome::Optimal(optimal) = solve(&at_edge).unwrap() else {
        panic!("the network is feasible")
    };
    assert_eq!(at_edge.check_optimal(&optimal), Ok(-f64::MAX / 8.0));
    assert_eq!(
        Network::new(graph, vec![1, -1], vec![terms(f64::MAX / 4.0)]),
        Err(NetworkError::CostRange)
    );
}

#[test]
fn the_workspace_view_matches_the_owned_outcome() {
    let network = mixed_netgen(3);
    let mut workspace = SspWorkspace::new();

    let SspOutcome::Optimal { flows, potentials } = workspace.solve(&network).unwrap() else {
        panic!("the network is feasible and bounded")
    };
    let FlowOutcome::Optimal(optimal) = solve(&network).unwrap() else {
        panic!("the network is feasible and bounded")
    };

    assert_eq!(flows, optimal.flows);
    assert_eq!(potentials, optimal.potentials);
}

/// A network as columns that a test changes in place, for re-solves over borrowed data.
struct Columns {
    graph: Digraph,
    supplies: Vec<i64>,
    lower_bounds: Vec<i64>,
    capacities: Vec<i64>,
    costs: Vec<i64>,
}

impl Columns {
    fn of(network: &Network<i64>) -> Self {
        let column = |value: fn(&Arc<i64>) -> i64| network.arcs().iter().map(value).collect();
        Self {
            graph: network.graph().clone(),
            supplies: network.supplies().to_vec(),
            lower_bounds: column(|arc| arc.lower),
            capacities: column(|arc| arc.capacity),
            costs: column(|arc| arc.cost),
        }
    }

    fn view(&self) -> NetworkView<'_, i64> {
        NetworkView::new(
            &self.graph,
            &self.supplies,
            &self.lower_bounds,
            &self.capacities,
            &self.costs,
        )
        .unwrap()
    }

    /// Returns an owned network of copies of the columns, for the checks.
    fn to_network(&self) -> Network<i64> {
        let arcs = (0..self.costs.len())
            .map(|edge| arc(self.lower_bounds[edge], self.capacities[edge], self.costs[edge]))
            .collect();
        Network::new(self.graph.clone(), self.supplies.clone(), arcs).unwrap()
    }

    /// Lowers or raises the capacity, or changes the cost, of one to three edges, as `salt`
    /// draws. A capacity falls to between the lower bound and itself, and rises by up to 6
    /// or to infinity. A cost becomes one from −10 to 10.
    fn change(&mut self, salt: u64) {
        let edges = self.costs.len();
        if edges == 0 {
            return;
        }
        let draw = |index: usize, span: u64| scrambled(salt, index) % span;
        for step in 0..=draw(0, 3) as usize {
            let edge = draw(4 * step + 1, edges as u64) as usize;
            let lower = self.lower_bounds[edge];
            let capacity = &mut self.capacities[edge];
            let amount = draw(4 * step + 3, 7) as i64;
            match draw(4 * step + 2, 3) {
                0 if *capacity == INFINITE_CAPACITY => *capacity = lower + amount,
                0 => *capacity = lower + amount.min(*capacity - lower),
                1 if amount == 0 => *capacity = INFINITE_CAPACITY,
                1 if *capacity != INFINITE_CAPACITY => *capacity += amount,
                1 => {}
                _ => self.costs[edge] = draw(4 * step + 4, 21) as i64 - 10,
            }
        }
    }
}

#[test]
fn a_re_solve_after_each_change_matches_a_solve_from_scratch() {
    let networks = (0..300).map(small).chain((0..20).map(mixed_netgen));
    let mut workspace = SspWorkspace::new();
    let mut kinds = [0; 3];
    let mut after_unbounded = 0;
    let mut after_infeasible = 0;
    for (index, network) in networks.enumerate() {
        let mut columns = Columns::of(&network);
        // The first re-solve carries the flow of another network, or none.
        let mut previous = None;
        for change in 0..10 {
            if change > 0 {
                columns.change(index as u64 * 100 + change);
            }
            let outcome = workspace.reoptimise(&columns.view()).unwrap().to_outcome();
            let network = columns.to_network();
            let kind = checked_kind(&network, &outcome);
            assert_eq!(kind, cold_kind(&network), "network {index}, change {change}");
            match previous {
                Some(Kind::Unbounded) => after_unbounded += 1,
                Some(Kind::Infeasible) => after_infeasible += 1,
                _ => {}
            }
            kinds[match kind {
                Kind::Optimal(_) => 0,
                Kind::Infeasible => 1,
                Kind::Unbounded => 2,
            }] += 1;
            previous = Some(kind);
        }
    }

    assert!(kinds.iter().all(|&count| count > 0), "{kinds:?}");
    assert!(after_unbounded > 0 && after_infeasible > 0);
}

#[test]
fn a_re_solve_after_one_arc_closes_sends_fewer_paths_than_a_solve_from_scratch() {
    let mut columns = Columns::of(&mixed_netgen(5));
    let mut workspace = SspWorkspace::new();
    let SspOutcome::Optimal { flows, .. } = workspace.solve_view(&columns.view()).unwrap() else {
        panic!("the network is feasible and bounded")
    };
    let edge = flows
        .iter()
        .zip(&columns.lower_bounds)
        .position(|(flow, lower)| flow > lower)
        .unwrap();
    columns.capacities[edge] = columns.lower_bounds[edge];

    let outcome = workspace.reoptimise(&columns.view()).unwrap().to_outcome();
    let re_solve_paths = workspace.augmentations();
    workspace.solve_view(&columns.view()).unwrap();
    let scratch_paths = workspace.augmentations();

    let network = columns.to_network();
    assert_eq!(checked_kind(&network, &outcome), cold_kind(&network));
    assert!(re_solve_paths < scratch_paths, "{re_solve_paths} >= {scratch_paths}");
}

#[test]
fn rounding_cannot_leave_a_negative_residual_cost_in_an_optimum() {
    let graph = Digraph::from_edges(3, &[0, 1], &[1, 2]).unwrap();
    let arcs = [0.1, 0.2].map(|cost| Arc {
        lower: 0,
        capacity: 2,
        cost,
    });
    let network = Network::new(graph, vec![1, 0, -1], arcs.to_vec()).unwrap();
    assert!(matches!(solve(&network), Err(campion_flow::ssp::Rounding)));
}

#[test]
fn opposite_arc_costs_cancel_before_narrowing() {
    let graph = Digraph::from_edges(2, &[0, 1], &[1, 0]).unwrap();
    let flow = 10_000_000_000;
    let arcs = [1_000_000_000, -1_000_000_000].map(|cost| arc(flow, flow, cost));
    let network = Network::new(graph, vec![0, 0], arcs.to_vec()).unwrap();
    assert_eq!(network.check_flow(&[flow, flow]), Ok(0));
}
