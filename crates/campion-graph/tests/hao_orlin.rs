//! The public behaviour of Hao and Orlin's global minimum cut, its network checker and
//! its oracle.

use campion_core::{CheckError, Solution, SolutionChecker};
use campion_graph::brute_force::{self, BruteForceError, MAX_CUT_NODES};
use campion_graph::cut::{self, CutError, CutOutcome, GlobalCut, Network, Violation, hao_orlin};
use campion_graph::flow::{self, FlowOutcome};
use campion_graph::generators::{directed_gnm, fill_weights, gnm, ring_of_cliques};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// The largest total of finite capacities that `i64` accepts with no infinite edge.
const LARGEST_TOTAL: i64 = (1 << 61) - 1;

fn edge(id: u32) -> EdgeId {
    EdgeId::new(id)
}

fn digraph(node_count: u32, ends: &[(u32, u32)]) -> Digraph {
    let (tails, heads): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Digraph::from_edges(node_count, &tails, &heads).unwrap()
}

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

fn solve(graph: &Digraph, capacities: &[i64]) -> CutOutcome<i64> {
    hao_orlin(&Network::directed(graph, capacities).unwrap())
}

fn optimal(graph: &Digraph, capacities: &[i64]) -> GlobalCut<i64> {
    match solve(graph, capacities) {
        CutOutcome::Optimal(found) => found,
        CutOutcome::Infeasible { edges } => panic!("infeasible with edges {edges:?}"),
    }
}

fn value_of(outcome: CutOutcome<i64>) -> Option<i64> {
    match outcome {
        CutOutcome::Optimal(found) => Some(found.value),
        CutOutcome::Infeasible { .. } => None,
    }
}

/// Returns the least s-t cut from Dinic from node 0 to every other node and back, or
/// `None` if an infinite path joins each such pair one way or the other. Every cut
/// separates node 0 from some node, one way or the other, so this is the global minimum.
fn least_cut_from_first_node_and_back(graph: &Digraph, capacities: &[i64]) -> Option<i64> {
    let first = NodeId::new(0);
    let mut least = None;
    for other in (1..graph.node_count()).map(NodeId::new) {
        for (source, sink) in [(first, other), (other, first)] {
            let instance = flow::Instance::directed(graph, capacities, source, sink).unwrap();
            if let FlowOutcome::Optimal(found) = flow::maximum_flow(&instance) {
                least = Some(least.map_or(found.value, |lowest: i64| lowest.min(found.value)));
            }
        }
    }
    least
}

/// A small directed multigraph with self-loops, zero capacities and infinite capacities.
#[derive(Debug, Clone)]
struct Case {
    graph: Digraph,
    capacities: Vec<i64>,
}

impl Case {
    fn network(&self) -> Network<'_, i64> {
        Network::directed(&self.graph, &self.capacities).unwrap()
    }

    fn permuted(&self, salt: u64) -> Self {
        let order = shuffled(self.capacities.len(), salt);
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&position| {
                let [tail, head] = self.graph.edges()[position];
                (tail.index() as u32, head.index() as u32)
            })
            .collect();
        Self {
            graph: digraph(self.graph.node_count(), &ends),
            capacities: order.iter().map(|&position| self.capacities[position]).collect(),
        }
    }
}

fn edge_lists() -> impl Strategy<Value = (u32, Vec<(u32, u32)>, Vec<i64>)> {
    (2u32..=7).prop_flat_map(|nodes| {
        let capacity = prop_oneof![8 => 0..=9i64, 1 => Just(INFINITE)];
        prop::collection::vec((0..nodes, 0..nodes, capacity), 0..=16).prop_map(move |edges| {
            let ends = edges.iter().map(|&(tail, head, _)| (tail, head)).collect();
            let capacities = edges.iter().map(|&(_, _, capacity)| capacity).collect();
            (nodes, ends, capacities)
        })
    })
}

fn cases() -> impl Strategy<Value = Case> {
    edge_lists().prop_map(|(nodes, ends, capacities)| Case {
        graph: digraph(nodes, &ends),
        capacities,
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_value_agrees_with_the_oracle(case in cases()) {
        let network = case.network();

        prop_assert_eq!(
            value_of(hao_orlin(&network)),
            brute_force::directed_global_minimum_cut(&network).unwrap()
        );
    }

    #[test]
    fn every_result_passes_its_check(case in cases()) {
        let network = case.network();

        match hao_orlin(&network) {
            CutOutcome::Optimal(found) => {
                let claimed = Solution::new(found.side, found.value).unwrap();
                prop_assert_eq!(network.check(&claimed), Ok(()));
            }
            CutOutcome::Infeasible { edges } => {
                prop_assert!(edges.is_sorted());
                prop_assert_eq!(network.check_infinite_edges(&edges), Ok(()));
            }
        }
    }

    #[test]
    fn permuting_the_edges_keeps_the_value(case in cases(), salt in any::<u64>()) {
        let permuted = case.permuted(salt);

        prop_assert_eq!(value_of(hao_orlin(&case.network())), value_of(hao_orlin(&permuted.network())));
    }

    #[test]
    fn an_undirected_network_has_stoer_and_wagners_value((nodes, ends, capacities) in edge_lists()) {
        let graph = graph(nodes, &ends);
        let network = Network::undirected(&graph, &capacities).unwrap();
        let instance = cut::Instance::new(&graph, &capacities).unwrap();

        let outcome = hao_orlin(&network);

        if let CutOutcome::Optimal(found) = &outcome {
            prop_assert!(!found.side[0]);
            let claimed = Solution::new(found.side.clone(), found.value).unwrap();
            prop_assert_eq!(network.check(&claimed), Ok(()));
        }
        prop_assert_eq!(value_of(outcome), value_of(cut::global_minimum_cut(&instance)));
    }
}

#[test]
fn generated_digraphs_agree_with_dinic_from_the_first_node_and_back() {
    for (nodes, edges) in [(12, 40), (30, 120), (80, 400)] {
        for seed in 0..4 {
            let graph = directed_gnm(nodes, edges, seed).unwrap();
            let mut capacities = vec![0; graph.edge_count() as usize];
            fill_weights(&mut capacities, 0..=50, seed + 100).unwrap();
            let network = Network::directed(&graph, &capacities).unwrap();

            let found = optimal(&graph, &capacities);

            assert_eq!(
                Some(found.value),
                least_cut_from_first_node_and_back(&graph, &capacities)
            );
            assert_eq!(network.check(&Solution::new(found.side, found.value).unwrap()), Ok(()));
        }
    }
}

#[test]
fn generated_graphs_have_stoer_and_wagners_value() {
    let mut graphs: Vec<Graph> = (0..4).map(|seed| gnm(40, 160, seed).unwrap()).collect();
    graphs.push(ring_of_cliques(6, 8, 2, 3).unwrap());
    for (seed, graph) in (0..).zip(&graphs) {
        let mut capacities = vec![0; graph.edge_count() as usize];
        fill_weights(&mut capacities, 1..=100, seed + 200).unwrap();
        let network = Network::undirected(graph, &capacities).unwrap();
        let instance = cut::Instance::new(graph, &capacities).unwrap();

        assert_eq!(
            value_of(hao_orlin(&network)),
            value_of(cut::global_minimum_cut(&instance))
        );
    }
}

#[test]
fn a_cut_can_need_node_zero_on_the_side_it_enters() {
    // Strong arcs from node 0 round a cycle, and weak arcs back into node 0.
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 0), (1, 0)]);

    let found = optimal(&graph, &[5, 5, 1, 3]);

    assert_eq!(found.value, 1);
    assert_eq!(found.side, [true, true, false]);
}

#[test]
fn the_cuts_out_of_and_into_a_set_differ() {
    // Two triangles of heavy arcs. The arcs from the first to the second weigh 2 and 3,
    // and the one back weighs 4, so the lightest cut enters the first triangle.
    let ends = [(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (0, 3), (1, 4), (5, 2)];
    let capacities = [20, 20, 20, 20, 20, 20, 2, 3, 4];

    let found = optimal(&digraph(6, &ends), &capacities);

    assert_eq!(found.value, 4);
    assert_eq!(found.side, [true, true, true, false, false, false]);
}

#[test]
fn parallel_arcs_add_up() {
    // Two arcs of 3 and one of 1 enter node 2, which outweighs the arc of 5 into node 1.
    let graph = digraph(3, &[(0, 1), (1, 2), (1, 2), (2, 0), (1, 0), (0, 2)]);

    let found = optimal(&graph, &[5, 3, 3, 9, 9, 1]);

    assert_eq!(found.value, 5);
    assert_eq!(found.side, [false, true, false]);
}

#[test]
fn a_set_that_no_arc_leaves_has_a_cut_of_zero() {
    // Nothing leaves nodes 2 and 3.
    let graph = digraph(4, &[(0, 1), (1, 0), (1, 2), (2, 3), (3, 2)]);

    let found = optimal(&graph, &[7, 7, 7, 7, 7]);

    assert_eq!(found.value, 0);
    let network = Network::directed(&graph, &[7_i64, 7, 7, 7, 7]).unwrap();
    assert_eq!(network.check(&Solution::new(found.side, 0_i64).unwrap()), Ok(()));
}

#[test]
fn a_self_loop_is_inert_whatever_its_capacity() {
    let graph = digraph(2, &[(0, 0), (0, 1), (1, 0), (1, 1)]);

    assert_eq!(optimal(&graph, &[100, 3, 4, INFINITE]).value, 3);
}

#[test]
fn an_infinite_arc_is_never_cut() {
    // Only the infinite arc and the arc of 1 enter node 1, so the lightest cut takes
    // node 0 along with it.
    let graph = digraph(3, &[(0, 1), (1, 0), (0, 2), (2, 0), (1, 2), (2, 1)]);
    let capacities = [INFINITE, 4, 5, 6, 7, 1];

    let found = optimal(&graph, &capacities);

    assert_eq!(found.value, 7);
    assert_eq!(found.side, [true, true, false]);
}

#[test]
fn infinite_arcs_that_reach_one_way_leave_a_finite_cut() {
    // Infinite arcs lead from node 0 to every node, but none leads back, so the cut
    // enters node 0.
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 0), (1, 0)]);

    let found = optimal(&graph, &[INFINITE, INFINITE, 2, 5]);

    assert_eq!(found.value, 2);
    assert_eq!(found.side, [true, true, false]);
}

#[test]
fn zero_finite_capacities_give_the_set_that_infinite_arcs_reach() {
    let graph = digraph(3, &[(0, 1), (1, 0), (1, 2), (2, 1)]);

    let found = optimal(&graph, &[INFINITE, INFINITE, 0, 0]);

    assert_eq!(found.value, 0);
    assert_eq!(found.side, [false, false, true]);
}

#[test]
fn a_cycle_of_infinite_arcs_through_every_node_is_infeasible() {
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 0), (0, 2)]);

    let outcome = solve(&graph, &[INFINITE, INFINITE, INFINITE, 4]);

    assert_eq!(
        outcome,
        CutOutcome::Infeasible {
            edges: vec![edge(0), edge(1), edge(2)]
        }
    );
}

#[test]
fn infinite_undirected_edges_that_connect_every_node_are_infeasible() {
    let graph = graph(3, &[(0, 1), (1, 2), (0, 2)]);
    let capacities = [INFINITE, INFINITE, 4];
    let network = Network::undirected(&graph, &capacities).unwrap();

    let outcome = hao_orlin(&network);

    assert_eq!(
        outcome,
        CutOutcome::Infeasible {
            edges: vec![edge(0), edge(1)]
        }
    );
}

#[test]
fn f64_accepts_infinite_and_fractional_capacities() {
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 0)]);
    let capacities = [f64::INFINITY, 0.5, 2.0];
    let network = Network::directed(&graph, &capacities).unwrap();

    let CutOutcome::Optimal(found) = hao_orlin(&network) else {
        panic!("a finite cut exists");
    };

    assert_eq!(found.value, 0.5);
    assert_eq!(found.side, [false, false, true]);
}

#[test]
fn integer_f64_capacities_give_the_i64_value() {
    for seed in 0..4 {
        let graph = directed_gnm(20, 80, seed).unwrap();
        let mut capacities = vec![0; graph.edge_count() as usize];
        fill_weights(&mut capacities, 0..=1000, seed + 300).unwrap();
        let floats: Vec<f64> = capacities.iter().map(|&capacity| capacity as f64).collect();

        let CutOutcome::Optimal(found) = hao_orlin(&Network::directed(&graph, &floats).unwrap()) else {
            panic!("every capacity is finite");
        };

        assert_eq!(found.value, optimal(&graph, &capacities).value as f64);
    }
}

#[test]
fn a_network_of_fewer_than_two_nodes_has_no_cut() {
    for nodes in 0..2 {
        let graph = Digraph::from_edges(nodes, &[], &[]).unwrap();

        assert_eq!(
            Network::<i64>::directed(&graph, &[]).unwrap_err(),
            CutError::TooFewNodes { nodes }
        );
    }
}

#[test]
fn entry_refuses_a_wrong_number_or_a_negative_capacity() {
    let graph = digraph(2, &[(0, 1)]);

    assert_eq!(
        Network::directed(&graph, &[1_i64, 2]).unwrap_err(),
        CutError::WeightCount {
            expected: 1,
            weights: 2
        }
    );
    assert_eq!(
        Network::directed(&graph, &[-1_i64]).unwrap_err(),
        CutError::InvalidWeight { edge: edge(0) }
    );
    assert_eq!(
        Network::directed(&graph, &[f64::NAN]).unwrap_err(),
        CutError::InvalidWeight { edge: edge(0) }
    );
}

#[test]
fn entry_refuses_capacities_past_the_range() {
    let graph = digraph(3, &[(0, 1), (1, 0), (1, 2)]);

    assert!(Network::directed(&graph, &[LARGEST_TOTAL - 1, 1, 0]).is_ok());
    assert_eq!(
        Network::directed(&graph, &[LARGEST_TOTAL, 1, 0]).unwrap_err(),
        CutError::Overflow
    );
    // An infinite edge counts as twice the finite total.
    let third = LARGEST_TOTAL / 3;
    assert!(Network::directed(&graph, &[third / 2, third / 2, INFINITE]).is_ok());
    assert!(Network::directed(&graph, &[third, third, 0]).is_ok());
    assert_eq!(
        Network::directed(&graph, &[third, third, INFINITE]).unwrap_err(),
        CutError::Overflow
    );
    // A self-loop counts for nothing, whatever its capacity.
    let looped = digraph(2, &[(0, 1), (1, 1)]);
    assert!(Network::directed(&looped, &[LARGEST_TOTAL, INFINITE]).is_ok());
}

#[test]
fn entry_refuses_lexicographic_capacities_whose_trailing_components_could_overflow() {
    let m = (1_i64 << 62) + 1;
    let graph = digraph(2, &[(0, 1), (0, 1), (1, 0)]);
    let capacities = [[0, m], [0, m], [1, -m]].map(campion_core::Lex::new);
    assert_eq!(Network::directed(&graph, &capacities).unwrap_err(), CutError::Overflow);
}

#[test]
fn the_largest_total_solves_without_saturating() {
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 0), (2, 1)]);
    let capacities = [LARGEST_TOTAL - 10, 6, 3, 1];

    let found = optimal(&graph, &capacities);

    assert_eq!(found.value, 3);
    assert_eq!(found.side, [true, false, false]);
}

#[test]
fn the_checker_recomputes_the_capacity_that_enters_the_side() {
    let graph = digraph(3, &[(0, 1), (1, 0), (1, 2), (2, 2)]);
    let network = Network::directed(&graph, &[4_i64, 5, 6, 7]).unwrap();

    assert_eq!(network.recompute_cost(&vec![false, true, false]), Ok(4));
    assert_eq!(network.recompute_cost(&vec![true, false, true]), Ok(11));
}

#[test]
fn the_checker_counts_either_way_on_an_undirected_network() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let network = Network::undirected(&graph, &[4_i64, 6]).unwrap();

    assert_eq!(network.recompute_cost(&vec![false, true, false]), Ok(10));
    assert_eq!(network.recompute_cost(&vec![true, false, true]), Ok(10));
}

#[test]
fn the_checker_refuses_a_wrong_value() {
    let graph = digraph(2, &[(0, 1), (1, 0)]);
    let network = Network::directed(&graph, &[4_i64, 5]).unwrap();

    let claimed = Solution::new(vec![false, true], 5_i64).unwrap();

    assert_eq!(
        network.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 5,
            recomputed: 4
        })
    );
}

#[test]
fn the_checker_refuses_what_is_not_a_cut() {
    let graph = digraph(2, &[(0, 1), (1, 0)]);
    let network = Network::directed(&graph, &[INFINITE, 5]).unwrap();

    assert_eq!(network.recompute_cost(&vec![false, false]), Err(Violation::EmptySide));
    assert_eq!(network.recompute_cost(&vec![true, true]), Err(Violation::EmptySide));
    assert_eq!(
        network.recompute_cost(&vec![false]),
        Err(Violation::SideCount { nodes: 2, flags: 1 })
    );
    assert_eq!(
        network.recompute_cost(&vec![false, true]),
        Err(Violation::InfiniteCut { edge: edge(0) })
    );
    assert_eq!(network.recompute_cost(&vec![true, false]), Ok(5));
}

#[test]
fn the_infinite_edge_check_refuses_a_false_proof() {
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 0), (1, 0)]);
    let network = Network::directed(&graph, &[INFINITE, INFINITE, 3, INFINITE]).unwrap();

    assert_eq!(
        network.check_infinite_edges(&[edge(4)]),
        Err(Violation::UnknownEdge { edge: edge(4) })
    );
    assert_eq!(
        network.check_infinite_edges(&[edge(0), edge(1), edge(2)]),
        Err(Violation::FiniteEdge { edge: edge(2) })
    );
    // Node 2 is reached, but reaches nothing back.
    assert_eq!(
        network.check_infinite_edges(&[edge(0), edge(1), edge(3)]),
        Err(Violation::NotConnected)
    );
}

#[test]
fn the_oracle_refuses_too_many_nodes() {
    let nodes = MAX_CUT_NODES + 1;
    let graph = Digraph::from_edges(nodes, &[], &[]).unwrap();
    let network = Network::<i64>::directed(&graph, &[]).unwrap();

    assert_eq!(
        brute_force::directed_global_minimum_cut(&network),
        Err(BruteForceError::TooManyCutNodes { nodes })
    );
}
