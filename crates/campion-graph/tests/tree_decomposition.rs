//! Min-fill, min-degree and MCS-M tree decompositions against the brute-force treewidth
//! and chordal families, MCS-M fill for minimality, their elimination graph against
//! recounts, the minor-min-width bound against the treewidth, and the checkers against
//! wrong decompositions and bounds.

use campion_graph::generators::{grid, k_tree, partial_k_tree, random_chordal, series_parallel};
use campion_graph::tree_decomposition::{
    Contraction, Elimination, Instance, MinorMinWidth, MinorViolation, TreeDecomposition, Violation, mcs_m, min_degree,
    min_fill, min_fill_until, minor_min_width,
};
use campion_graph::{EliminationGraph, Graph, NodeId, brute_force, chordal};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn decomposition(bags: &[&[u32]], edges: &[[usize; 2]]) -> TreeDecomposition {
    TreeDecomposition {
        bags: bags.iter().map(|bag| nodes(bag)).collect(),
        edges: edges.to_vec(),
    }
}

/// Multigraphs with self-loops and parallel edges, small enough for the treewidth oracle.
fn multigraphs() -> impl Strategy<Value = Graph> {
    (1..=10_u32).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=24).prop_map(move |pairs| graph(nodes, &pairs))
    })
}

/// Random chordal graphs with their nodes relabelled, so that ids give no elimination
/// order.
fn chordal_graphs() -> impl Strategy<Value = Graph> {
    (1..=12_u32, 0..=5_u32, any::<u64>(), any::<u64>())
        .prop_map(|(nodes, width, seed, salt)| relabelled(&random_chordal(nodes, width, seed).unwrap(), salt))
}

fn relabelled(graph: &Graph, salt: u64) -> Graph {
    let labels = shuffled(graph.node_count() as usize, salt);
    let pairs: Vec<(u32, u32)> = graph
        .edges()
        .iter()
        .map(|&[first, second]| (labels[first.index()] as u32, labels[second.index()] as u32))
        .collect();
    self::graph(graph.node_count(), &pairs)
}

/// Checks the decomposition of `elimination` against `graph`, its bags against the order,
/// and that the order is a perfect elimination order of the graph with its fill edges.
fn check_elimination(graph: &Graph, elimination: &Elimination) {
    let decomposition = &elimination.decomposition;
    assert_eq!(Instance::new(graph).check_tree_decomposition(decomposition), Ok(()));
    assert_eq!(decomposition.bags.len(), graph.node_count() as usize);
    for (node, bag) in elimination.order.iter().zip(&decomposition.bags) {
        assert!(bag.contains(node));
    }

    let filled = filled_without(graph, elimination, None);
    assert_eq!(
        chordal::Instance::new(&filled).check_elimination_order(&elimination.order),
        Ok(())
    );
}

/// Returns `graph` with the fill edges of `elimination` added, except `left_out`.
fn filled_without(graph: &Graph, elimination: &Elimination, left_out: Option<usize>) -> Graph {
    let mut pairs: Vec<(u32, u32)> = graph
        .edges()
        .iter()
        .chain(
            elimination
                .fill_edges
                .iter()
                .enumerate()
                .filter(|&(index, _)| Some(index) != left_out)
                .map(|(_, edge)| edge),
        )
        .map(|&[first, second]| (first.index() as u32, second.index() as u32))
        .collect();
    pairs.sort_unstable();
    self::graph(graph.node_count(), &pairs)
}

/// The largest clique of a chordal graph, minus one, which is its treewidth.
fn chordal_treewidth(graph: &Graph) -> u32 {
    let order = chordal::recognise(graph).expect("the graph is chordal");
    order.maximum_clique().len().saturating_sub(1) as u32
}

/// A path 0-1-2 with a self-loop at 2, and a decomposition of two bags.
fn path() -> Graph {
    graph(3, &[(0, 1), (1, 2), (2, 2)])
}

#[test]
fn the_checker_accepts_a_tree_decomposition() {
    let path = path();
    let instance = Instance::new(&path);

    assert_eq!(
        instance.check_tree_decomposition(&decomposition(&[&[0, 1], &[2, 1]], &[[0, 1]])),
        Ok(())
    );
    assert_eq!(
        Instance::new(&graph(0, &[])).check_tree_decomposition(&TreeDecomposition::default()),
        Ok(())
    );
}

#[test]
fn the_checker_refuses_a_missing_node_or_edge() {
    let path = path();
    let instance = Instance::new(&path);

    assert_eq!(
        instance.check_tree_decomposition(&decomposition(&[&[0, 1]], &[])),
        Err(Violation::MissingNode { node: NodeId::new(2) })
    );
    assert_eq!(
        instance.check_tree_decomposition(&decomposition(&[&[0, 1], &[2]], &[[0, 1]])),
        Err(Violation::UncoveredEdge {
            first: NodeId::new(1),
            second: NodeId::new(2)
        })
    );
}

#[test]
fn the_checker_refuses_a_node_whose_bags_are_split() {
    let path = path();
    let instance = Instance::new(&path);

    // Bags 0 and 2 hold node 1, but bag 1 between them does not.
    let split = decomposition(&[&[0, 1], &[0], &[1, 2]], &[[0, 1], [1, 2]]);
    assert_eq!(
        instance.check_tree_decomposition(&split),
        Err(Violation::SplitNode { node: NodeId::new(1) })
    );
}

#[test]
fn the_checker_refuses_bags_that_do_not_form_a_tree() {
    let path = path();
    let instance = Instance::new(&path);
    let bags: &[&[u32]] = &[&[0, 1], &[1, 2], &[1]];

    assert_eq!(
        instance.check_tree_decomposition(&decomposition(bags, &[[0, 1]])),
        Err(Violation::EdgeCount { bags: 3, edges: 1 })
    );
    assert_eq!(
        instance.check_tree_decomposition(&decomposition(bags, &[[0, 1], [0, 1], [1, 2]])),
        Err(Violation::EdgeCount { bags: 3, edges: 3 })
    );
    assert_eq!(
        instance.check_tree_decomposition(&decomposition(bags, &[[0, 1], [1, 0]])),
        Err(Violation::UnreachedBag { bag: 2 })
    );
    assert_eq!(
        instance.check_tree_decomposition(&decomposition(bags, &[[0, 1], [1, 3]])),
        Err(Violation::UnknownBag { bag: 3 })
    );
}

#[test]
fn the_checker_refuses_unknown_and_repeated_nodes() {
    let path = path();
    let instance = Instance::new(&path);

    assert_eq!(
        instance.check_tree_decomposition(&decomposition(&[&[0, 1, 2, 3]], &[])),
        Err(Violation::UnknownNode { node: NodeId::new(3) })
    );
    assert_eq!(
        instance.check_tree_decomposition(&decomposition(&[&[0, 1, 2, 1]], &[])),
        Err(Violation::RepeatedNode {
            bag: 0,
            node: NodeId::new(1)
        })
    );
}

/// Min-fill takes the lowest id of the nodes that need no fill, and then of those of
/// lowest fill: node 0 of a four-cycle, joining 1 and 3.
#[test]
fn ties_go_to_the_lowest_id() {
    let square = graph(4, &[(0, 1), (1, 2), (2, 3), (3, 0)]);

    let elimination = min_fill(&square);

    assert_eq!(elimination.order, nodes(&[0, 1, 2, 3]));
    assert_eq!(elimination.fill_edges, [[NodeId::new(1), NodeId::new(3)]]);
    assert_eq!(
        elimination.decomposition.bags,
        [nodes(&[0, 1, 3]), nodes(&[1, 2, 3]), nodes(&[2, 3]), nodes(&[3])]
    );
    assert_eq!(elimination.decomposition.edges, [[0, 1], [1, 2], [2, 3]]);
    assert_eq!(min_degree(&square).order, nodes(&[0, 1, 2, 3]));
}

/// A stop asked for after two of the three eliminations of a path gives no elimination;
/// one never asked for gives min-fill's.
#[test]
fn min_fill_until_stops_partway_and_otherwise_matches_min_fill() {
    let path = path();
    let mut calls = 0;
    let stopped = min_fill_until(&path, || {
        calls += 1;
        calls > 3
    });
    assert_eq!(stopped, None);
    // One call before scoring, one before each of the two eliminations, and the
    // fourth stops before the third.
    assert_eq!(calls, 4);

    assert_eq!(min_fill_until(&path, || false), Some(min_fill(&path)));
}

/// Each bag with no later member joins the last bag, so separate components still form
/// one tree.
#[test]
fn components_join_through_the_last_bag() {
    let two_edges = graph(4, &[(0, 1), (2, 3)]);

    let elimination = min_degree(&two_edges);

    check_elimination(&two_edges, &elimination);
    assert_eq!(elimination.decomposition.edges, [[0, 1], [1, 3], [2, 3]]);
    assert_eq!(elimination.decomposition.width(), 1);
}

/// Two four-node cliques joined through node 8, of degree two. Min-degree eliminates node
/// 8 first and joins its neighbours, although the graph is chordal, while min-fill adds
/// nothing. Both reach width 3.
#[test]
fn min_degree_can_add_fill_on_a_chordal_graph() {
    let mut pairs = Vec::new();
    for clique in [[0, 1, 2, 3], [4, 5, 6, 7]] {
        for (place, &first) in clique.iter().enumerate() {
            pairs.extend(clique[place + 1..].iter().map(|&second| (first, second)));
        }
    }
    pairs.extend([(3, 8), (8, 4)]);
    let graph = graph(9, &pairs);

    let degree = min_degree(&graph);
    let fill = min_fill(&graph);

    check_elimination(&graph, &degree);
    check_elimination(&graph, &fill);
    assert_eq!(degree.fill_edges, [[NodeId::new(3), NodeId::new(4)]]);
    assert!(fill.fill_edges.is_empty());
    assert_eq!(degree.decomposition.width(), 3);
    assert_eq!(fill.decomposition.width(), 3);
}

#[test]
fn min_fill_is_exact_on_generated_k_trees_and_chordal_graphs() {
    for seed in 0..4 {
        for width in [1, 3, 6] {
            let tree = k_tree(200, width, seed).unwrap();
            let fill = min_fill(&tree);
            check_elimination(&tree, &fill);
            assert!(fill.fill_edges.is_empty());
            assert_eq!(fill.decomposition.width(), width);
            // Every node of a k-tree with k neighbours is simplicial, so min-degree is
            // exact there too.
            assert_eq!(min_degree(&tree).decomposition.width(), width);

            let chordal = relabelled(&random_chordal(300, width, seed).unwrap(), seed);
            let fill = min_fill(&chordal);
            check_elimination(&chordal, &fill);
            assert!(fill.fill_edges.is_empty());
            assert_eq!(fill.decomposition.width(), chordal_treewidth(&chordal));
            let degree = min_degree(&chordal);
            check_elimination(&chordal, &degree);
            assert!(degree.decomposition.width() >= fill.decomposition.width());
        }
    }
}

#[test]
fn both_orders_decompose_generated_graphs_of_bounded_width() {
    let graphs = [
        partial_k_tree(150, 4, 300, 1).unwrap(),
        series_parallel(150, 2).unwrap(),
        grid(6, 7).unwrap(),
    ];
    for graph in &graphs {
        for elimination in [min_fill(graph), min_degree(graph)] {
            check_elimination(graph, &elimination);
        }
    }
    // A graph of treewidth at most 2 has a node of degree at most 2, and eliminating it
    // keeps the treewidth at most 2, so min-degree is exact on series-parallel graphs.
    assert!(min_degree(&graphs[1]).decomposition.width() <= 2);
}

/// Of a six-cycle, MCS-M visits node 0, then its neighbours 1 and 5, and fills the cycle
/// with chords from those visits only, three fill edges in all.
#[test]
fn mcs_m_fills_a_cycle_minimally() {
    let hexagon = graph(6, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0)]);

    let elimination = mcs_m(&hexagon);

    check_elimination(&hexagon, &elimination);
    assert_eq!(elimination.fill_edges.len(), 3);
    assert_eq!(elimination.order.last(), Some(&NodeId::new(0)));
    assert_eq!(elimination.decomposition.width(), 2);
}

#[test]
fn mcs_m_decomposes_generated_graphs() {
    let graphs = [
        partial_k_tree(150, 4, 300, 1).unwrap(),
        series_parallel(150, 2).unwrap(),
        grid(6, 7).unwrap(),
        k_tree(200, 3, 0).unwrap(),
        relabelled(&random_chordal(300, 5, 2).unwrap(), 2),
    ];
    for graph in &graphs {
        check_elimination(graph, &mcs_m(graph));
    }
    assert!(mcs_m(&graphs[3]).fill_edges.is_empty());
    assert!(mcs_m(&graphs[4]).fill_edges.is_empty());
}

#[test]
fn the_elimination_graph_reports_the_neighbours_and_fill_of_each_step() {
    // A star with centre 0 and leaves 1, 2 and 3, of which 1 and 2 are joined.
    let star = graph(4, &[(0, 1), (0, 2), (0, 3), (1, 2)]);
    let mut remaining = EliminationGraph::new(&star);
    assert_eq!(remaining.fill_count(NodeId::new(0)), 2);
    assert_eq!(remaining.fill_count(NodeId::new(1)), 0);

    let step = remaining.eliminate(NodeId::new(0));

    assert_eq!(step.neighbours, nodes(&[1, 2, 3]));
    assert_eq!(
        step.fill_edges,
        [[NodeId::new(1), NodeId::new(3)], [NodeId::new(2), NodeId::new(3)]]
    );
    assert_eq!(step.updated, nodes(&[1, 2, 3]));
    assert!(remaining.is_eliminated(NodeId::new(0)));
    assert_eq!(remaining.neighbours(NodeId::new(3)), nodes(&[1, 2]));
    assert_eq!(remaining.fill_count(NodeId::new(3)), 0);
}

#[test]
fn minor_min_width_meets_the_width_of_generated_k_trees() {
    for seed in 0..4 {
        for width in [1, 3, 6] {
            let tree = k_tree(200, width, seed).unwrap();

            let bound = minor_min_width(&tree);

            assert_eq!(bound.bound, width);
            assert_eq!(Instance::new(&tree).check_minor_min_width(&bound), Ok(()));
        }
    }
}

/// Contracting a corner of a three-by-three grid leaves a minor of least degree 3, the
/// treewidth, which the degeneracy of 2 does not reach.
#[test]
fn minor_min_width_contracts_past_the_degeneracy_of_a_grid() {
    let grid = grid(3, 3).unwrap();

    let bound = minor_min_width(&grid);

    assert_eq!(bound.bound, 3);
    assert!(bound.step > 0);
    assert_eq!(Instance::new(&grid).check_minor_min_width(&bound), Ok(()));
}

#[test]
fn the_checker_refuses_a_contracted_non_edge_or_a_larger_bound() {
    // A triangle 0-1-2 with a pendant node 3 on node 2.
    let graph = graph(4, &[(0, 1), (1, 2), (2, 0), (2, 3)]);
    let instance = Instance::new(&graph);
    let contraction = |node, into| Contraction {
        node: NodeId::new(node),
        into: NodeId::new(into),
    };
    let pendant_contracted = MinorMinWidth {
        bound: 2,
        contractions: vec![contraction(3, 2)],
        step: 1,
    };
    assert_eq!(instance.check_minor_min_width(&pendant_contracted), Ok(()));

    let non_edge = MinorMinWidth {
        contractions: vec![contraction(3, 0)],
        ..pendant_contracted.clone()
    };
    assert_eq!(
        instance.check_minor_min_width(&non_edge),
        Err(MinorViolation::NotAdjacent {
            node: NodeId::new(3),
            into: NodeId::new(0)
        })
    );

    let larger = MinorMinWidth {
        bound: 3,
        ..pendant_contracted.clone()
    };
    assert_eq!(
        instance.check_minor_min_width(&larger),
        Err(MinorViolation::MinimumDegree { claimed: 3, found: 2 })
    );

    let before_the_contraction = MinorMinWidth {
        step: 0,
        ..pendant_contracted
    };
    assert_eq!(
        instance.check_minor_min_width(&before_the_contraction),
        Err(MinorViolation::MinimumDegree { claimed: 2, found: 1 })
    );
}

/// Returns the pairs of neighbours of `node` that are not joined, from the neighbour lists.
fn recounted_fill(remaining: &EliminationGraph, node: NodeId) -> u64 {
    let neighbours = remaining.neighbours(node);
    let mut count = 0;
    for (place, &first) in neighbours.iter().enumerate() {
        for &second in &neighbours[place + 1..] {
            count += u64::from(!remaining.neighbours(first).contains(&second));
        }
    }
    count
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn both_orders_give_valid_decompositions_no_narrower_than_the_treewidth(graph in multigraphs()) {
        let treewidth = brute_force::treewidth(&graph).unwrap();

        for elimination in [min_fill(&graph), min_degree(&graph)] {
            check_elimination(&graph, &elimination);
            prop_assert!(elimination.decomposition.width() >= treewidth);
        }
    }

    #[test]
    fn minor_min_width_is_a_checked_bound_no_wider_than_the_treewidth(graph in multigraphs()) {
        let bound = minor_min_width(&graph);

        prop_assert_eq!(Instance::new(&graph).check_minor_min_width(&bound), Ok(()));
        prop_assert!(bound.bound <= brute_force::treewidth(&graph).unwrap());
    }

    #[test]
    fn mcs_m_gives_a_minimal_triangulation(graph in multigraphs()) {
        let elimination = mcs_m(&graph);

        check_elimination(&graph, &elimination);
        prop_assert!(elimination.decomposition.width() >= brute_force::treewidth(&graph).unwrap());
        for left_out in 0..elimination.fill_edges.len() {
            let filled = filled_without(&graph, &elimination, Some(left_out));
            prop_assert!(chordal::recognise(&filled).is_err(), "fill edge {left_out} is not needed");
        }
    }

    #[test]
    fn on_chordal_graphs_mcs_m_adds_no_fill(graph in chordal_graphs()) {
        let elimination = mcs_m(&graph);

        check_elimination(&graph, &elimination);
        prop_assert!(elimination.fill_edges.is_empty());
        prop_assert_eq!(elimination.decomposition.width(), chordal_treewidth(&graph));
    }

    #[test]
    fn on_chordal_graphs_min_fill_adds_no_fill_and_meets_the_treewidth(graph in chordal_graphs()) {
        let fill = min_fill(&graph);
        let degree = min_degree(&graph);

        check_elimination(&graph, &fill);
        check_elimination(&graph, &degree);
        prop_assert!(fill.fill_edges.is_empty());
        let treewidth = brute_force::treewidth(&graph).unwrap();
        prop_assert_eq!(fill.decomposition.width(), treewidth);
        prop_assert_eq!(chordal_treewidth(&graph), treewidth);
        prop_assert!(degree.decomposition.width() >= treewidth);
    }

    #[test]
    fn the_elimination_graph_keeps_degrees_and_fill_counts_current(graph in multigraphs(), salt in any::<u64>()) {
        let mut remaining = EliminationGraph::new(&graph);
        let order = shuffled(graph.node_count() as usize, salt);
        let all = || (0..graph.node_count()).map(NodeId::new);
        for &next in &order {
            let before: Vec<(u32, u64)> = all().map(|node| (remaining.degree(node), remaining.fill_count(node))).collect();
            let step = remaining.eliminate(NodeId::new(next as u32));
            for node in all().filter(|&node| !remaining.is_eliminated(node)) {
                prop_assert_eq!(remaining.degree(node) as usize, remaining.neighbours(node).len());
                prop_assert_eq!(remaining.fill_count(node), recounted_fill(&remaining, node));
                let unchanged = (remaining.degree(node), remaining.fill_count(node)) == before[node.index()];
                prop_assert!(unchanged || step.updated.contains(&node));
                for &neighbour in remaining.neighbours(node) {
                    prop_assert!(remaining.neighbours(neighbour).contains(&node));
                }
            }
        }
    }

    #[test]
    fn permuting_the_edges_changes_neither_order_nor_width(graph in multigraphs(), salt in any::<u64>()) {
        let pairs: Vec<(u32, u32)> = graph
            .edges()
            .iter()
            .map(|&[first, second]| (first.index() as u32, second.index() as u32))
            .collect();
        // Each edge may also be written from its other end.
        let permuted: Vec<(u32, u32)> = shuffled(pairs.len(), salt)
            .iter()
            .map(|&edge| {
                let (first, second) = pairs[edge];
                if edge % 2 == 0 { (first, second) } else { (second, first) }
            })
            .collect();
        let permuted = self::graph(graph.node_count(), &permuted);

        for heuristic in [min_fill, min_degree, mcs_m] {
            let (original, shuffled) = (heuristic(&graph), heuristic(&permuted));
            prop_assert_eq!(&shuffled.order, &original.order);
            prop_assert_eq!(shuffled.decomposition.width(), original.decomposition.width());
        }
    }
}
