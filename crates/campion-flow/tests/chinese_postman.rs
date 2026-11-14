//! The Chinese postman problem against a brute-force oracle on small generated graphs and
//! digraphs, with every walk checked from the input and every certificate by its check.

use campion_flow::chinese_postman::{
    Certificate, ClosedSet, Instance, InstanceError, Overflow, Pairing, PostmanOutcome, Tour, Violation, solve,
};
use campion_graph::{ArcId, Digraph, EdgeId, Graph};
use proptest::prelude::*;

/// The ends and weight of each edge of a small generated graph.
type Edges = Vec<(u32, u32, i64)>;

fn instance(directed: bool, nodes: u32, edges: &Edges) -> Instance {
    let firsts: Vec<u32> = edges.iter().map(|&(first, _, _)| first).collect();
    let seconds: Vec<u32> = edges.iter().map(|&(_, second, _)| second).collect();
    let weights = edges.iter().map(|&(_, _, weight)| weight).collect();
    if directed {
        Instance::directed(Digraph::from_edges(nodes, &firsts, &seconds).unwrap(), weights).unwrap()
    } else {
        Instance::undirected(Graph::from_edges(nodes, &firsts, &seconds).unwrap(), weights).unwrap()
    }
}

/// Small graphs with parallel edges, self-loops and disconnected parts.
fn small_graphs(max_nodes: u32, max_edges: usize) -> impl Strategy<Value = (u32, Edges)> {
    (1..=max_nodes).prop_flat_map(move |nodes| {
        let edge = (0..nodes, 0..nodes, 0_i64..=9);
        (Just(nodes), proptest::collection::vec(edge, 0..=max_edges))
    })
}

/// Small digraphs that a cycle through every node makes strongly connected, with a few
/// more edges that unbalance the nodes.
fn strongly_connected_digraphs() -> impl Strategy<Value = (u32, Edges)> {
    (2_u32..=4).prop_flat_map(|nodes| {
        let cycle_weights = proptest::collection::vec(0_i64..=9, nodes as usize);
        let extra = proptest::collection::vec((0..nodes, 0..nodes, 0_i64..=9), 0..=3);
        (cycle_weights, extra).prop_map(move |(cycle_weights, mut edges)| {
            let cycle = cycle_weights
                .iter()
                .zip(0..)
                .map(|(&weight, node)| (node, (node + 1) % nodes, weight));
            edges.extend(cycle);
            (nodes, edges)
        })
    })
}

/// Returns the least weight of a closed walk over every edge, by trying every number of
/// extra traversals per edge, or `None` if there is no such walk.
///
/// A graph needs at most one extra traversal per edge, because removing two keeps every
/// degree's parity. A digraph needs at most D, the total by which edges in exceed edges out
/// over the nodes, because some optimal flow of extra traversals is D paths of one unit.
fn oracle(directed: bool, nodes: u32, edges: &Edges) -> Option<i64> {
    if !are_edges_connected(directed, nodes, edges) {
        return None;
    }
    let mut balance = vec![0_i64; nodes as usize];
    for &(first, second, _) in edges {
        balance[first as usize] -= 1;
        balance[second as usize] += 1;
    }
    let most_extra = if directed {
        balance.iter().filter(|&&excess| excess > 0).sum()
    } else {
        1
    };

    let mut extras = vec![0_i64; edges.len()];
    let mut best = None;
    loop {
        let is_balanced = if directed {
            let mut balance = balance.clone();
            for (&(first, second, _), &extra) in edges.iter().zip(&extras) {
                balance[first as usize] -= extra;
                balance[second as usize] += extra;
            }
            balance.iter().all(|&excess| excess == 0)
        } else {
            let mut degree = vec![0_i64; nodes as usize];
            for (&(first, second, _), &extra) in edges.iter().zip(&extras) {
                degree[first as usize] += 1 + extra;
                degree[second as usize] += 1 + extra;
            }
            degree.iter().all(|&degree| degree % 2 == 0)
        };
        if is_balanced {
            let weight = edges
                .iter()
                .zip(&extras)
                .map(|(&(_, _, weight), &extra)| weight * (1 + extra))
                .sum();
            best = Some(best.map_or(weight, |best: i64| best.min(weight)));
        }
        // The next vector of extras, counting in base most_extra + 1.
        let Some(position) = extras.iter().position(|&extra| extra < most_extra) else {
            return best;
        };
        extras[..position].fill(0);
        extras[position] += 1;
    }
}

/// Returns whether every node with an edge reaches every other, along edges only forward
/// on a digraph.
fn are_edges_connected(directed: bool, nodes: u32, edges: &Edges) -> bool {
    let nodes = nodes as usize;
    let mut reaches = vec![vec![false; nodes]; nodes];
    for (node, row) in reaches.iter_mut().enumerate() {
        row[node] = true;
    }
    for &(first, second, _) in edges {
        reaches[first as usize][second as usize] = true;
        if !directed {
            reaches[second as usize][first as usize] = true;
        }
    }
    for via in 0..nodes {
        for from in 0..nodes {
            for to in 0..nodes {
                if reaches[from][via] && reaches[via][to] {
                    reaches[from][to] = true;
                }
            }
        }
    }
    let ends: Vec<usize> = edges
        .iter()
        .flat_map(|&(first, second, _)| [first as usize, second as usize])
        .collect();
    ends.iter().all(|&from| ends.iter().all(|&to| reaches[from][to]))
}

/// Confirms from the input alone that `walk` is closed, takes every edge, follows edge
/// directions on a digraph and weighs `weight`.
fn assert_walk_covers_every_edge(directed: bool, edges: &Edges, walk: &[ArcId], weight: i64) {
    let ends = |arc: ArcId| {
        let (first, second, _) = edges[arc.edge().index()];
        if arc.is_forward() {
            (first, second)
        } else {
            (second, first)
        }
    };
    for pair in walk.windows(2) {
        assert_eq!(ends(pair[0]).1, ends(pair[1]).0, "{walk:?} breaks");
    }
    if let (Some(&first), Some(&last)) = (walk.first(), walk.last()) {
        assert_eq!(ends(last).1, ends(first).0, "{walk:?} is open");
    }
    if directed {
        assert!(walk.iter().all(|arc| arc.is_forward()), "{walk:?} runs against an edge");
    }
    for edge in 0..edges.len() {
        assert!(
            walk.iter().any(|arc| arc.edge().index() == edge),
            "{walk:?} misses edge {edge}"
        );
    }
    let total: i64 = walk.iter().map(|arc| edges[arc.edge().index()].2).sum();
    assert_eq!(total, weight);
}

/// Solves the generated graph, checks the outcome, and returns the tour's weight or `None`
/// if it is infeasible.
fn checked_weight(directed: bool, nodes: u32, edges: &Edges) -> Option<i64> {
    let instance = instance(directed, nodes, edges);
    match solve(&instance).unwrap() {
        PostmanOutcome::Optimal(tour) => {
            assert_walk_covers_every_edge(directed, edges, &tour.walk, tour.weight);
            assert_eq!(instance.check_tour(&tour), Ok(tour.weight));
            let is_directed_certificate = matches!(tour.certificate, Certificate::Directed(_));
            assert_eq!(is_directed_certificate, directed);
            Some(tour.weight)
        }
        PostmanOutcome::Infeasible(set) => {
            assert_eq!(instance.check_infeasible(&set), Ok(()));
            None
        }
    }
}

proptest! {
    #[test]
    fn graphs_agree_with_the_oracle((nodes, edges) in small_graphs(5, 6)) {
        prop_assert_eq!(checked_weight(false, nodes, &edges), oracle(false, nodes, &edges));
    }

    #[test]
    fn digraphs_agree_with_the_oracle((nodes, edges) in small_graphs(3, 6)) {
        prop_assert_eq!(checked_weight(true, nodes, &edges), oracle(true, nodes, &edges));
    }

    #[test]
    fn strongly_connected_digraphs_agree_with_the_oracle((nodes, edges) in strongly_connected_digraphs()) {
        prop_assert_eq!(checked_weight(true, nodes, &edges), oracle(true, nodes, &edges));
    }

    #[test]
    fn permuting_the_edges_leaves_the_weight((nodes, edges) in small_graphs(5, 8), seed in any::<u64>(), directed in any::<bool>()) {
        let mut permuted = edges.clone();
        // A Fisher-Yates shuffle from a splitmix sequence.
        let mut state = seed;
        for index in (1..permuted.len()).rev() {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let other = (state >> 33) as usize % (index + 1);
            permuted.swap(index, other);
        }
        prop_assert_eq!(checked_weight(directed, nodes, &permuted), checked_weight(directed, nodes, &edges));
    }
}

#[test]
fn every_outcome_occurs_on_small_graphs() {
    let edges_of = |pairs: &[(u32, u32)]| pairs.iter().map(|&(first, second)| (first, second, 1)).collect();
    let triangle: Edges = edges_of(&[(0, 1), (1, 2), (2, 0)]);
    assert_eq!(checked_weight(true, 3, &triangle), Some(3));
    assert_eq!(checked_weight(false, 3, &triangle), Some(3));
    let path: Edges = edges_of(&[(0, 1), (1, 2)]);
    assert_eq!(checked_weight(true, 3, &path), None);
    assert_eq!(checked_weight(false, 3, &path), Some(4));
}

#[test]
fn a_disconnected_graph_is_infeasible_with_its_component_as_witness() {
    // An isolated node 2 plays no part, but the edge 3-4 is apart from 0-1.
    let graph = Graph::from_edges(5, &[0, 3], &[1, 4]).unwrap();
    let instance = Instance::undirected(graph, vec![1, 1]).unwrap();

    let PostmanOutcome::Infeasible(set) = solve(&instance).unwrap() else {
        panic!("the edges are apart");
    };
    assert_eq!(set.inside, [true, true, false, false, false]);
    assert_eq!(instance.check_infeasible(&set), Ok(()));
}

#[test]
fn a_digraph_that_is_not_strongly_connected_is_infeasible() {
    // A cycle 0-1 enters the cycle 2-3, which has no way back.
    let entering = Digraph::from_edges(4, &[0, 1, 1, 2, 3], &[1, 0, 2, 3, 2]).unwrap();
    let instance = Instance::directed(entering, vec![1; 5]).unwrap();
    let PostmanOutcome::Infeasible(set) = solve(&instance).unwrap() else {
        panic!("nothing leads back from node 2");
    };
    assert_eq!(set.inside, [false, false, true, true]);
    assert_eq!(instance.check_infeasible(&set), Ok(()));

    // Two balanced cycles apart need no extra traversal, but no walk joins them.
    let apart = Digraph::from_edges(4, &[0, 1, 2, 3], &[1, 0, 3, 2]).unwrap();
    let instance = Instance::directed(apart, vec![1; 4]).unwrap();
    let PostmanOutcome::Infeasible(set) = solve(&instance).unwrap() else {
        panic!("the cycles are apart");
    };
    assert_eq!(instance.check_infeasible(&set), Ok(()));
}

#[test]
fn the_infeasibility_check_refuses_wrong_sets() {
    let graph = Digraph::from_edges(3, &[0, 1, 1], &[1, 0, 2]).unwrap();
    let instance = Instance::directed(graph, vec![1; 3]).unwrap();
    let set = |inside: [bool; 3]| ClosedSet {
        inside: inside.to_vec(),
    };

    assert_eq!(instance.check_infeasible(&set([false, false, true])), Ok(()));
    let leaving = Violation::EdgeLeaves { edge: EdgeId::new(2) };
    assert_eq!(instance.check_infeasible(&set([true, true, false])), Err(leaving));
    assert_eq!(
        instance.check_infeasible(&set([false; 3])),
        Err(Violation::NoEdgeInside)
    );
    let short = ClosedSet { inside: vec![true] };
    assert_eq!(
        instance.check_infeasible(&short),
        Err(Violation::SetSize { nodes: 3, flags: 1 })
    );
}

/// A graph whose optimal tour doubles the edge to the pendant node 3, and its digraph
/// counterpart, with each tour.
fn tours() -> [(Instance, Tour); 2] {
    let solved = |instance: Instance| {
        let PostmanOutcome::Optimal(tour) = solve(&instance).unwrap() else {
            panic!("the edges are connected");
        };
        (instance, tour)
    };
    let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3]).unwrap();
    let digraph = Digraph::from_edges(3, &[0, 1, 1, 2], &[1, 0, 2, 0]).unwrap();
    [
        solved(Instance::undirected(graph, vec![1, 2, 3, 4]).unwrap()),
        solved(Instance::directed(digraph, vec![1, 2, 3, 4]).unwrap()),
    ]
}

#[test]
fn tours_double_what_balances_the_nodes() {
    let [(graph, graph_tour), (digraph, digraph_tour)] = tours();

    assert_eq!(graph.check_tour(&graph_tour), Ok(14));
    let Certificate::Undirected(pairing) = &graph_tour.certificate else {
        panic!("a graph's tour has a pairing");
    };
    assert_eq!(pairing.matching.weight, 4);
    // Node 0 must be left once more, along the edge to node 1.
    assert_eq!(digraph.check_tour(&digraph_tour), Ok(11));
}

#[test]
fn the_tour_check_refuses_wrong_tours() {
    for (instance, tour) in tours() {
        let mut wrong = tour.clone();
        wrong.weight += 1;
        assert_eq!(instance.check_tour(&wrong), Err(Violation::ClaimedWeight));

        let mut missing = tour.clone();
        missing.walk.clear();
        missing.weight = 0;
        let missed = Violation::MissedEdge { edge: EdgeId::new(0) };
        assert_eq!(instance.check_tour(&missing), Err(missed));
    }

    let [(graph, graph_tour), (digraph, mut digraph_tour)] = tours();
    // Going there and back along the first arc once more keeps the walk closed.
    let mut longer = graph_tour.clone();
    let first = longer.walk[0];
    longer.walk.extend([first, first.rev()]);
    longer.weight += 2 * graph.weights()[first.edge().index()];
    let violation = Violation::NotShortest {
        weight: longer.weight,
        optimum: graph_tour.weight,
    };
    assert_eq!(graph.check_tour(&longer), Err(violation));

    let mismatched = Tour {
        certificate: digraph_tour.certificate.clone(),
        ..graph_tour
    };
    assert_eq!(graph.check_tour(&mismatched), Err(Violation::CertificateKind));

    let Certificate::Directed(flow) = &mut digraph_tour.certificate else {
        panic!("a digraph's tour has a flow");
    };
    flow.potentials.iter_mut().for_each(|potential| *potential = 0);
    assert!(matches!(digraph.check_tour(&digraph_tour), Err(Violation::Flow(_))));

    let mut backward = tours()[1].1.clone();
    backward.walk[0] = backward.walk[0].rev();
    assert!(matches!(
        digraph.check_tour(&backward),
        Err(Violation::BackwardArc { .. })
    ));
}

#[test]
fn the_tour_check_refuses_wrong_pairings() {
    fn pairing(tour: &mut Tour) -> &mut Pairing {
        match &mut tour.certificate {
            Certificate::Undirected(pairing) => pairing,
            Certificate::Directed(_) => panic!("a graph's tour has a pairing"),
        }
    }

    let [(graph, tour), _] = tours();

    let mut wrong_paths = tour.clone();
    pairing(&mut wrong_paths).paths[0].distances[1] += 1;
    assert!(matches!(graph.check_tour(&wrong_paths), Err(Violation::Path { .. })));

    let mut wrong_matching = tour.clone();
    pairing(&mut wrong_matching).matching.duals.doubled_nodes[0] += 2;
    assert!(matches!(graph.check_tour(&wrong_matching), Err(Violation::Matching(_))));

    let mut wrong_nodes = tour;
    pairing(&mut wrong_nodes).odd_nodes.reverse();
    assert_eq!(graph.check_tour(&wrong_nodes), Err(Violation::OddNodes));
}

#[test]
fn no_edges_give_the_empty_walk() {
    let instance = Instance::undirected(Graph::from_edges(2, &[], &[]).unwrap(), vec![]).unwrap();
    let PostmanOutcome::Optimal(tour) = solve(&instance).unwrap() else {
        panic!("no edges need no walk");
    };
    assert!(tour.walk.is_empty());
    assert_eq!(instance.check_tour(&tour), Ok(0));
}

#[test]
fn a_negative_weight_is_an_error() {
    let graph = Digraph::from_edges(2, &[0, 1], &[1, 0]).unwrap();
    let error = Instance::directed(graph.clone(), vec![1, -1]).unwrap_err();
    assert_eq!(error, InstanceError::NegativeWeight { edge: EdgeId::new(1) });
    let error = Instance::directed(graph, vec![1]).unwrap_err();
    assert_eq!(error, InstanceError::WeightCount { edges: 2, weights: 1 });
}

#[test]
fn weights_out_of_range_are_an_overflow() {
    let graph = Graph::from_edges(2, &[0], &[1]).unwrap();
    for weight in [i64::MAX, i64::MAX / 4] {
        let instance = Instance::undirected(graph.clone(), vec![weight]).unwrap();
        assert_eq!(solve(&instance), Err(Overflow));
    }
    let digraph = Digraph::from_edges(2, &[0, 1], &[1, 0]).unwrap();
    let instance = Instance::directed(digraph, vec![i64::MAX - 1, 1]).unwrap();
    assert_eq!(solve(&instance), Err(Overflow));
}
