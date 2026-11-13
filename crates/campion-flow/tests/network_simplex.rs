//! The network simplex method against the oracle, successive shortest paths and the
//! checks, on generated and hand-built networks.

use campion_flow::generators::{Netgen, small_network};
use campion_flow::network_simplex::solve;
use campion_flow::{Arc, FlowOutcome, INFINITE_CAPACITY, InfeasibleCut, Network, NetworkError, brute_force, ssp};
use campion_graph::{Digraph, EdgeId};
use campion_testkit::{property_config, shuffled};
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

/// The kind of an outcome, with the optimal cost of an optimal one.
#[derive(Debug, PartialEq)]
enum Kind {
    Optimal(i64),
    Infeasible,
    Unbounded,
}

/// Confirms `outcome` by its check, and returns its kind.
fn checked_kind(network: &Network<i64>, outcome: &FlowOutcome<i64>) -> Kind {
    match outcome {
        FlowOutcome::Optimal(optimal) => Kind::Optimal(network.check_optimal(optimal).unwrap()),
        FlowOutcome::Infeasible(cut) => {
            assert_eq!(network.check_infeasible(cut), Ok(()), "{network:?} gave {outcome:?}");
            Kind::Infeasible
        }
        FlowOutcome::Unbounded(unbounded) => {
            assert_eq!(
                network.check_unbounded(unbounded),
                Ok(()),
                "{network:?} gave {outcome:?}"
            );
            Kind::Unbounded
        }
    }
}

fn ssp_kind(network: &Network<i64>) -> Kind {
    checked_kind(network, &ssp::solve(network).unwrap())
}

#[test]
fn every_result_on_small_networks_agrees_with_the_oracle_and_passes_its_check() {
    let mut kinds = Vec::new();
    for seed in 0..600 {
        let network = small(seed);
        let kind = checked_kind(&network, &solve(&network));
        let oracle = checked_kind(&network, &brute_force::solve(&network).unwrap());
        assert_eq!(kind, oracle, "seed {seed}: {network:?}");
        kinds.push(kind);
    }

    assert!(kinds.iter().any(|kind| matches!(kind, Kind::Optimal(_))));
    assert!(kinds.contains(&Kind::Infeasible));
    assert!(kinds.contains(&Kind::Unbounded));
}

/// A NETGEN-like network with every second cost negative, every fifth capacity infinite
/// and every seventh edge with a lower bound, so that a solve meets every kind of edge.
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

#[test]
fn networks_too_large_for_the_oracle_agree_with_ssp() {
    let dense = Netgen {
        nodes: 60,
        arcs: 1500,
        sources: 6,
        sinks: 6,
        supply: 300,
        min_cost: 1,
        max_cost: 100,
        max_capacity: 20,
    };
    let sparse = Netgen {
        nodes: 400,
        arcs: 2000,
        sources: 10,
        sinks: 10,
        supply: 200,
        min_cost: 1,
        max_cost: 100,
        max_capacity: 30,
    };
    let networks = (0..20)
        .map(mixed_netgen)
        .chain((0..5).map(|seed| dense.generate(seed).unwrap()))
        .chain((0..2).map(|seed| sparse.generate(seed).unwrap()));
    let mut optima = 0;
    for network in networks {
        let kind = checked_kind(&network, &solve(&network));
        assert_eq!(kind, ssp_kind(&network));
        optima += usize::from(matches!(kind, Kind::Optimal(_)));
    }
    assert!(optima >= 20);
}

#[test]
fn degenerate_networks_solve_without_cycling() {
    // Equal costs make many pivots move no flow, and so do circulations, where every
    // supply is zero, among negative costs that make flow worth sending round.
    for seed in 0..30 {
        let equal = Netgen {
            nodes: 50,
            arcs: 400,
            sources: 5,
            sinks: 5,
            supply: 100,
            min_cost: 7,
            max_cost: 7,
            max_capacity: 10,
        }
        .generate(seed)
        .unwrap();
        let negative: Vec<Arc<i64>> = equal
            .arcs()
            .iter()
            .enumerate()
            .map(|(index, &terms)| Arc {
                cost: if index % 3 == 0 { -2 } else { 2 },
                ..terms
            })
            .collect();
        let circulation = Network::new(equal.graph().clone(), vec![0; 50], negative).unwrap();
        for network in [&equal, &circulation] {
            let kind = checked_kind(network, &solve(network));
            assert!(matches!(kind, Kind::Optimal(_)));
            assert_eq!(kind, ssp_kind(network), "seed {seed}");
        }
    }
    for seed in 0..300 {
        let network = small_network(5, 9, seed).unwrap();
        let equal: Vec<Arc<i64>> = network.arcs().iter().map(|&terms| Arc { cost: -1, ..terms }).collect();
        let equal = Network::new(network.graph().clone(), vec![0; 5], equal).unwrap();
        let oracle = checked_kind(&equal, &brute_force::solve(&equal).unwrap());
        assert_eq!(checked_kind(&equal, &solve(&equal)), oracle, "seed {seed}");
    }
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
        let network = if seed % 10 == 0 { mixed_netgen(seed) } else { small(seed) };
        let order = shuffled(network.arcs().len(), salt);
        let shuffled = permuted(&network, &order);

        let kind = checked_kind(&network, &solve(&network));
        let shuffled_kind = checked_kind(&shuffled, &solve(&shuffled));

        prop_assert_eq!(kind, shuffled_kind);
    }
}

#[test]
fn input_past_the_range_is_refused_and_input_at_its_edge_solves() {
    // With 6 nodes, k is 32, so costs up to (2⁶³ − 1) / 32 are accepted. A chain of four
    // edges of the largest negative cost, closed by an infinite edge into a finite negative
    // cycle, an infinite negative edge against a finite positive one, three units sent
    // along several routes and an isolated node push the potentials as far as the range
    // allows, while the total cost stays within i64.
    let large = i64::MAX / 32;
    let ends = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0), (2, 3), (3, 2), (0, 4), (1, 3)];
    let at_edge = network(
        6,
        &ends,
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
            at_edge.graph().clone(),
            at_edge.supplies().to_vec(),
            vec![arc(0, 1, large + 1); 9]
        ),
        Err(NetworkError::CostRange)
    );

    let kind = checked_kind(&at_edge, &solve(&at_edge));
    assert!(matches!(kind, Kind::Optimal(_)));
    assert_eq!(kind, checked_kind(&at_edge, &brute_force::solve(&at_edge).unwrap()));

    // 4B must stay below 2⁶³ − 1, so B, the supplies' magnitudes plus the capacity, can be
    // 2⁶¹ − 1 at most.
    let amount = ((1_i64 << 61) - 1) / 3;
    let graph = Digraph::from_edges(2, &[0], &[1]).unwrap();
    let largest = Network::new(graph.clone(), vec![amount, -amount], vec![arc(0, amount, 1)]).unwrap();
    assert_eq!(checked_kind(&largest, &solve(&largest)), Kind::Optimal(amount));
    assert_eq!(
        Network::new(graph, vec![amount, -amount], vec![arc(0, amount + 2, 1)]),
        Err(NetworkError::AmountRange)
    );
}

#[test]
fn a_negative_infinite_edge_against_a_finite_one_gives_a_bounded_optimum() {
    let network = network(
        2,
        &[(0, 1), (1, 0)],
        vec![0, 0],
        vec![arc(0, INFINITE_CAPACITY, -2), arc(0, 1, 1)],
    );

    let FlowOutcome::Optimal(optimal) = solve(&network) else {
        panic!("the network is feasible and bounded")
    };

    assert_eq!(optimal.flows, [1, 1]);
    assert_eq!(network.check_optimal(&optimal), Ok(-1));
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

    let outcome = solve(&network);

    assert_eq!(
        outcome,
        FlowOutcome::Infeasible(InfeasibleCut {
            inside: vec![false, false, true]
        })
    );
    assert_eq!(checked_kind(&network, &outcome), Kind::Infeasible);
}

#[test]
fn a_negative_self_loop_fills_up_or_is_unbounded() {
    let finite = network(1, &[(0, 0)], vec![0], vec![arc(1, 4, -3)]);
    let FlowOutcome::Optimal(optimal) = solve(&finite) else {
        panic!("a finite self-loop is bounded")
    };
    assert_eq!(optimal.flows, [4]);
    assert_eq!(finite.check_optimal(&optimal), Ok(-12));

    // The infinite self-loop is scanned first, so the solve finds it while node 0 still
    // sends to the root, and looks for a feasible flow before it returns the cycle.
    let infinite = network(
        2,
        &[(1, 1), (0, 1)],
        vec![1, -1],
        vec![arc(0, INFINITE_CAPACITY, -1), arc(0, 1, 1)],
    );
    let FlowOutcome::Unbounded(unbounded) = solve(&infinite) else {
        panic!("an infinite negative self-loop is unbounded")
    };
    assert_eq!(unbounded.flows, [0, 1]);
    assert_eq!(unbounded.cycle, [EdgeId::new(0)]);
    assert_eq!(infinite.check_unbounded(&unbounded), Ok(()));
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

    let FlowOutcome::Optimal(optimal) = solve(&network) else {
        panic!("the network is feasible")
    };

    assert_eq!(optimal.flows, [2, 2, 0, 1]);
    assert_eq!(network.check_optimal(&optimal), Ok(11));
}

#[test]
fn a_network_of_no_nodes_has_the_empty_optimal_flow() {
    let network = network(0, &[], vec![], vec![]);

    assert_eq!(checked_kind(&network, &solve(&network)), Kind::Optimal(0));
}
