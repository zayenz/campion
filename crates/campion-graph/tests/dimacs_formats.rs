//! The public behaviour of the DIMACS `p asn`, `p max`, `p min` and `p sp` readers and
//! writers, and of the reader that follows the `p` line.

use campion_graph::formats::asn::{self, Assignment};
use campion_graph::formats::max::{self, FlowNetwork};
use campion_graph::formats::min::{self, CostNetwork};
use campion_graph::formats::sp::{self, WeightedDigraph};
use campion_graph::formats::{self, Instance, ReadError, ReadErrorKind, WriteError, edge};
use campion_graph::generators::{directed_gnm, fill_weights, random_bipartite};
use campion_graph::{Digraph, EdgeId, Graph, NodeId, Sides};
use campion_testkit::property_config;
use proptest::prelude::*;

fn digraph_ends(graph: &Digraph) -> Vec<(usize, usize)> {
    let edges = graph.edges().iter();
    edges.map(|[tail, head]| (tail.index(), head.index())).collect()
}

fn weights(count: u32, range: std::ops::RangeInclusive<i64>, seed: u64) -> Vec<i64> {
    let mut weights = vec![0; count as usize];
    fill_weights(&mut weights, range, seed).unwrap();
    weights
}

fn written_sp(instance: &WeightedDigraph) -> Vec<u8> {
    let mut out = Vec::new();
    sp::write(&instance.graph, &instance.weights, &mut out).unwrap();
    out
}

fn written_max(network: &FlowNetwork) -> Vec<u8> {
    let mut out = Vec::new();
    max::write(
        &network.graph,
        &network.capacities,
        network.source,
        network.sink,
        &mut out,
    )
    .unwrap();
    out
}

fn written_asn(instance: &Assignment) -> Vec<u8> {
    let mut out = Vec::new();
    asn::write(&instance.graph, &instance.sides, &instance.costs, &mut out).unwrap();
    out
}

fn written_min(network: &CostNetwork) -> Vec<u8> {
    let mut out = Vec::new();
    min::write(network, &mut out).unwrap();
    out
}

fn sp_line(input: &str) -> Option<usize> {
    sp::read(input.as_bytes()).unwrap_err().line
}

fn max_line(input: &str) -> Option<usize> {
    max::read(input.as_bytes()).unwrap_err().line
}

fn asn_line(input: &str) -> Option<usize> {
    asn::read(input.as_bytes()).unwrap_err().line
}

fn min_line(input: &str) -> Option<usize> {
    min::read(input.as_bytes()).unwrap_err().line
}

#[test]
fn the_sp_fixture_reads_to_its_graph_and_weights() {
    let read = sp::read(include_bytes!("fixtures/tiny-sp.dimacs")).unwrap();

    assert_eq!(read.graph.node_count(), 3);
    assert_eq!(digraph_ends(&read.graph), [(0, 1), (0, 1), (2, 2), (1, 0)]);
    assert_eq!(read.weights, [7, -3, 0, i64::MAX]);
}

#[test]
fn the_max_fixture_reads_to_its_network() {
    let read = max::read(include_bytes!("fixtures/tiny-max.dimacs")).unwrap();

    assert_eq!(read.graph.node_count(), 4);
    assert_eq!(digraph_ends(&read.graph), [(1, 0), (0, 3), (1, 3), (1, 3)]);
    assert_eq!(read.capacities, [3, 0, i64::MAX, 1]);
    assert_eq!((read.source, read.sink), (NodeId::new(1), NodeId::new(3)));
}

#[test]
fn the_asn_fixture_reads_to_its_graph_sides_and_costs() {
    let read = asn::read(include_bytes!("fixtures/tiny-asn.dimacs")).unwrap();

    let expected = Graph::from_edges(4, &[1, 3, 3], &[0, 2, 2]).unwrap();
    assert_eq!(read.graph, expected);
    assert_eq!(
        read.sides,
        Sides::new(&expected, vec![true, false, true, false]).unwrap()
    );
    assert_eq!(read.costs, [5, -2, 0]);
}

#[test]
fn the_min_fixture_reads_to_its_network() {
    let read = min::read(include_bytes!("fixtures/tiny-min.dimacs")).unwrap();

    assert_eq!(read.graph.node_count(), 3);
    assert_eq!(digraph_ends(&read.graph), [(0, 1), (1, 2), (0, 2), (0, 2)]);
    assert_eq!(read.supplies, [3, 0, -3]);
    assert_eq!(read.lower_bounds, [1, 0, 0, 0]);
    assert_eq!(read.capacities, [2, i64::MAX, 0, 5]);
    assert_eq!(read.costs, [4, -2, 7, 6]);
}

#[test]
fn min_n_lines_may_follow_arcs_and_nodes_without_one_have_no_supply() {
    let read = min::read(b"p min 3 1\na 1 2 0 1 1\nn 2 -4\n").unwrap();

    assert_eq!(read.supplies, [0, -4, 0]);
}

#[test]
fn asn_n_lines_may_follow_arcs_and_arcs_keep_their_order() {
    let read = asn::read(b"p asn 4 2\nn 1\na 1 3 5\nn 2\na 2 4 6\n").unwrap();

    assert_eq!(read, asn::read(b"p asn 4 2\nn 1\nn 2\na 1 3 5\na 2 4 6\n").unwrap());
}

#[test]
fn instances_can_be_empty() {
    assert_eq!(sp::read(b"p sp 0 0\n").unwrap().graph.node_count(), 0);
    assert_eq!(asn::read(b"p asn 0 0\n").unwrap().graph.node_count(), 0);
    assert_eq!(max::read(b"p max 2 0\nn 1 s\nn 2 t\n").unwrap().graph.edge_count(), 0);
    assert_eq!(min::read(b"p min 0 0\n").unwrap().graph.node_count(), 0);
}

#[test]
fn a_missing_terminal_is_reported_where_it_should_be() {
    for (input, line) in [
        ("p max 3 1\nn 1 s\na 1 2 3\n", 3),
        ("p max 3 1\nn 3 t\n\na 1 2 3\n", 4),
        ("p max 3 1\na 1 2 3\n", 2),
        ("c header\np max 3 0\nn 1 s\n", 4),
        ("p max 3 0\n", 2),
    ] {
        assert_eq!(max_line(input), Some(line), "{input}");
    }
}

#[test]
fn terminals_must_be_one_source_and_one_sink_on_different_nodes() {
    assert_eq!(max_line("p max 3 0\nn 1 s\nn 2 s\n"), Some(3));
    assert_eq!(max_line("p max 3 0\nn 1 t\nn 2 t\n"), Some(3));
    assert_eq!(max_line("p max 3 0\nn 1 x\nn 2 t\n"), Some(2));
    assert_eq!(max_line("p max 3 0\nn 1 s\nn 2 t\nn 3 t\n"), Some(4));
    assert_eq!(max_line("p max 3 0\nn 2 s\nn 2 t\n"), Some(3));
}

#[test]
fn a_wrong_arc_count_is_reported_at_the_p_line() {
    let wrong_count = |declared, found| ReadError {
        line: Some(2),
        kind: ReadErrorKind::EdgeCount { declared, found },
    };

    assert_eq!(sp::read(b"c header\np sp 2 2\na 1 2 3\n"), Err(wrong_count(2, 1)));
    assert_eq!(
        max::read(b"c header\np max 2 0\nn 1 s\nn 2 t\na 1 2 3\n"),
        Err(wrong_count(0, 1))
    );
    assert_eq!(
        asn::read(b"c header\np asn 2 2\nn 1\na 1 2 3\n"),
        Err(wrong_count(2, 1))
    );
    assert_eq!(
        min::read(b"c header\np min 2 2\nn 1 1\nn 2 -1\na 1 2 0 1 3\n"),
        Err(wrong_count(2, 1))
    );
}

#[test]
fn node_ids_out_of_range_are_reported_at_their_line() {
    for (input, line) in [
        ("p sp 3 2\na 1 2 1\na 1 4 1\n", 3),
        ("p sp 3 1\n\na 0 1 1\n", 3),
        ("p max 3 0\nn 4 s\nn 1 t\n", 2),
        ("p max 3 0\nn 1 s\nn 0 t\n", 3),
        ("p max 3 1\nn 1 s\nn 2 t\na 1 4 1\n", 4),
        ("p asn 3 0\nn 4\n", 2),
        ("p asn 3 1\nn 1\na 1 4 1\n", 3),
        ("p min 3 0\nn 4 1\n", 2),
        ("p min 3 1\nn 1 0\na 1 4 0 1 1\n", 3),
        ("p min 3 1\n\na 0 1 0 1 1\n", 3),
    ] {
        let line = Some(line);
        let found = match &input[..5] {
            "p sp " => sp_line(input),
            "p max" => max_line(input),
            "p min" => min_line(input),
            _ => asn_line(input),
        };
        assert_eq!(found, line, "{input}");
    }
}

#[test]
fn a_capacity_below_zero_is_reported_at_its_line() {
    assert_eq!(max_line("p max 2 1\nn 1 s\nn 2 t\na 1 2 -1\n"), Some(4));
}

#[test]
fn malformed_min_lines_are_reported_at_their_line() {
    for (input, line) in [
        ("p min 2 0\nn 1\n", 2),
        ("p min 2 0\nn 1 2 3\n", 2),
        ("p min 2 0\nn 1 x\n", 2),
        ("p min 2 1\nc comment\na 1 2 0 1\n", 3),
        ("p min 2 1\na 1 2 0 1 1 1\n", 2),
        ("p min 2 1\na 1 2 -1 1 1\n", 2),
        ("p min 2 1\na 1 2 0 -1 1\n", 2),
        ("p min 2 1\na 1 2 0 1 x\n", 2),
        ("p min 2 1\ne 1 2 0 1 1\n", 2),
    ] {
        assert_eq!(min_line(input), Some(line), "{input}");
    }
}

#[test]
fn a_repeated_min_node_is_reported_at_its_line() {
    assert_eq!(min_line("p min 2 0\nn 1 1\nc comment\nn 1 -1\n"), Some(4));
}

#[test]
fn asn_arcs_must_run_from_the_left_side_to_the_right() {
    assert_eq!(asn_line("c header\np asn 2 1\nn 1\n\na 2 1 5\n"), Some(5));
    assert_eq!(asn_line("p asn 3 1\nn 1\nn 2\na 1 2 5\n"), Some(4));
    assert_eq!(asn_line("p asn 2 1\na 1 2 5\n"), Some(2));
    assert_eq!(asn_line("p asn 2 1\nn 1\na 1 1 5\n"), Some(3));
}

#[test]
fn a_repeated_asn_node_is_reported_at_its_line() {
    assert_eq!(asn_line("p asn 2 0\nn 1\nc comment\nn 1\n"), Some(4));
}

#[test]
fn each_reader_refuses_the_other_forms_and_wrong_arc_fields() {
    assert_eq!(sp_line("p max 2 0\n"), Some(1));
    assert_eq!(max_line("p sp 2 0\n"), Some(1));
    assert_eq!(asn_line("p edge 2 0\n"), Some(1));
    assert_eq!(sp_line("p sp 2 1\na 1 2\n"), Some(2));
    assert_eq!(sp_line("p sp 2 1\na 1 2 3 4\n"), Some(2));
    assert_eq!(asn_line("p asn 2 1\nn 1\ne 1 2 3\n"), Some(3));
}

#[test]
fn counts_beyond_the_limits_are_refused() {
    assert_eq!(sp_line("p sp 268435457 0\n"), Some(1));
    assert_eq!(max_line("p max 268435457 0\nn 1 s\nn 2 t\n"), Some(1));
    assert_eq!(asn_line("p asn 268435457 0\n"), Some(1));
    assert_eq!(sp_line("p sp 3 2147483648\n"), Some(1));
    assert_eq!(max_line("p max 3 2147483648\nn 1 s\nn 2 t\n"), Some(1));
    assert_eq!(asn_line("p asn 3 2147483648\n"), Some(1));
}

#[test]
fn huge_declared_counts_fail_the_count_check() {
    let huge = ReadErrorKind::EdgeCount {
        declared: 2147483647,
        found: 0,
    };

    assert_eq!(sp::read(b"p sp 268435456 2147483647\n").unwrap_err().kind, huge);
    assert_eq!(asn::read(b"p asn 268435456 2147483647\n").unwrap_err().kind, huge);
}

#[test]
fn read_follows_the_p_line() {
    let read = |input: &[u8]| formats::read(input).unwrap();

    assert!(matches!(read(b"c header\n\n p  edge 2 1\ne 1 2\n"), Instance::Edge(_)));
    assert!(matches!(read(b"p col 2 1\ne 1 2\n"), Instance::Edge(_)));
    assert!(matches!(read(b"p\tasn 2 1\nn 1\na 1 2 3\n"), Instance::Assignment(_)));
    assert!(matches!(read(b"p max 2 0\nn 1 s\nn 2 t\n"), Instance::MaxFlow(_)));
    assert!(matches!(read(b"p min 2 0\n"), Instance::MinCostFlow(_)));
    assert!(matches!(read(b"p sp 2 1\na 1 2 3\n"), Instance::ShortestPath(_)));
}

#[test]
fn read_returns_what_the_named_reader_returns() {
    let file = include_bytes!("fixtures/tiny-edge.dimacs");
    assert_eq!(formats::read(file).unwrap(), Instance::Edge(edge::read(file).unwrap()));

    let wrong = b"p sp 2 2\na 1 2 3\n";
    assert_eq!(formats::read(wrong), sp::read(wrong).map(Instance::ShortestPath));
}

#[test]
fn read_refuses_a_file_with_no_known_p_line() {
    for (input, line) in [
        ("", 1),
        ("c only a comment\n", 2),
        ("c header\n\np cut 3 2\n", 3),
        ("p\n", 1),
        ("a 1 2 3\n", 1),
    ] {
        let error = formats::read(input.as_bytes()).unwrap_err();
        assert_eq!(error.line, Some(line), "{input}");
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{input}");
    }
}

#[test]
fn writers_use_one_based_ids_and_the_form_of_their_p_line() {
    let digraph = Digraph::from_edges(3, &[2, 0], &[0, 0]).unwrap();

    let sp_file = written_sp(&WeightedDigraph {
        graph: digraph.clone(),
        weights: vec![5, -1],
    });
    assert_eq!(String::from_utf8(sp_file).unwrap(), "p sp 3 2\na 3 1 5\na 1 1 -1\n");

    let max_file = written_max(&FlowNetwork {
        graph: digraph.clone(),
        capacities: vec![5, 0],
        source: NodeId::new(2),
        sink: NodeId::new(1),
    });
    assert_eq!(
        String::from_utf8(max_file).unwrap(),
        "p max 3 2\nn 3 s\nn 2 t\na 3 1 5\na 1 1 0\n"
    );

    let min_file = written_min(&CostNetwork {
        graph: digraph.clone(),
        supplies: vec![-2, 0, 2],
        lower_bounds: vec![1, 0],
        capacities: vec![i64::MAX, 3],
        costs: vec![-5, 0],
    });
    assert_eq!(
        String::from_utf8(min_file).unwrap(),
        "p min 3 2\nn 1 -2\nn 3 2\na 3 1 1 9223372036854775807 -5\na 1 1 0 3 0\n"
    );

    let graph = Graph::from_edges(3, &[1], &[2]).unwrap();
    let asn_file = written_asn(&Assignment {
        sides: Sides::new(&graph, vec![false, false, true]).unwrap(),
        graph,
        costs: vec![-4],
    });
    assert_eq!(String::from_utf8(asn_file).unwrap(), "p asn 3 1\nn 1\nn 2\na 2 3 -4\n");
}

#[test]
fn writers_refuse_the_wrong_number_of_weights_and_write_nothing() {
    let digraph = Digraph::from_edges(2, &[0], &[1]).unwrap();
    let graph = Graph::from_edges(2, &[0], &[1]).unwrap();
    let sides = Sides::new(&graph, vec![false, true]).unwrap();
    let (source, sink) = (NodeId::new(0), NodeId::new(1));
    let mut out = Vec::new();

    let errors = [
        sp::write(&digraph, &[], &mut out),
        max::write(&digraph, &[1, 2], source, sink, &mut out),
        asn::write(&graph, &sides, &[], &mut out),
    ];

    for error in errors {
        assert!(matches!(error, Err(WriteError::WeightCount { edges: 1, .. })));
    }
    assert!(out.is_empty());
}

#[test]
fn max_write_refuses_what_a_read_would_refuse_and_writes_nothing() {
    let graph = Digraph::from_edges(2, &[0, 1], &[1, 0]).unwrap();
    let (first, second, absent) = (NodeId::new(0), NodeId::new(1), NodeId::new(2));
    let mut out = Vec::new();

    for (source, sink) in [(first, first), (first, absent), (absent, second)] {
        let error = max::write(&graph, &[1, 1], source, sink, &mut out).unwrap_err();
        assert!(matches!(error, WriteError::Terminals { .. }));
    }
    let error = max::write(&graph, &[1, -1], first, second, &mut out).unwrap_err();
    assert!(matches!(error, WriteError::NegativeCapacity { edge } if edge == EdgeId::new(1)));
    assert!(out.is_empty());
}

#[test]
fn min_write_refuses_what_a_read_would_refuse_and_writes_nothing() {
    let network = CostNetwork {
        graph: Digraph::from_edges(2, &[0, 1], &[1, 0]).unwrap(),
        supplies: vec![0, 0],
        lower_bounds: vec![0, 0],
        capacities: vec![1, 1],
        costs: vec![0, 0],
    };
    let mut out = Vec::new();

    let short_supplies = CostNetwork {
        supplies: vec![0],
        ..network.clone()
    };
    let error = min::write(&short_supplies, &mut out).unwrap_err();
    assert!(matches!(error, WriteError::SupplyCount { nodes: 2, supplies: 1 }));
    let short_costs = CostNetwork {
        costs: vec![0],
        ..network.clone()
    };
    let error = min::write(&short_costs, &mut out).unwrap_err();
    assert!(matches!(error, WriteError::WeightCount { edges: 2, weights: 1 }));
    let negative_lower = CostNetwork {
        lower_bounds: vec![0, -1],
        ..network.clone()
    };
    let error = min::write(&negative_lower, &mut out).unwrap_err();
    assert!(matches!(error, WriteError::NegativeLowerBound { edge } if edge == EdgeId::new(1)));
    let negative_capacity = CostNetwork {
        capacities: vec![-1, 1],
        ..network
    };
    let error = min::write(&negative_capacity, &mut out).unwrap_err();
    assert!(matches!(error, WriteError::NegativeCapacity { edge } if edge == EdgeId::new(0)));
    assert!(out.is_empty());
}

#[test]
fn asn_write_refuses_edges_that_do_not_run_left_to_right_and_writes_nothing() {
    let is_right = vec![false, true];
    let mut out = Vec::new();

    for (sources, targets) in [([0, 1], [1, 0]), ([0, 0], [1, 0])] {
        let graph = Graph::from_edges(2, &sources, &targets).unwrap();
        let sides = Sides::new(&graph, is_right.clone()).unwrap();

        let error = asn::write(&graph, &sides, &[1, 2], &mut out).unwrap_err();

        assert!(matches!(error, WriteError::EdgeDirection { edge } if edge == EdgeId::new(1)));
    }
    assert!(out.is_empty());
}

#[test]
fn generated_instances_survive_a_round_trip() {
    let graph = directed_gnm(40, 150, 1).unwrap();
    let weighted = WeightedDigraph {
        weights: weights(graph.edge_count(), -1000..=1000, 2),
        graph,
    };
    assert_eq!(sp::read(&written_sp(&weighted)).unwrap(), weighted);

    let network = FlowNetwork {
        capacities: weights(weighted.graph.edge_count(), 0..=1000, 3),
        graph: weighted.graph,
        source: NodeId::new(39),
        sink: NodeId::new(0),
    };
    assert_eq!(max::read(&written_max(&network)).unwrap(), network);

    let bipartite = random_bipartite(12, 20, 100, 4).unwrap();
    let assignment = Assignment {
        costs: weights(bipartite.graph.edge_count(), -1000..=1000, 5),
        graph: bipartite.graph,
        sides: bipartite.sides,
    };
    assert_eq!(asn::read(&written_asn(&assignment)).unwrap(), assignment);
}

/// A directed multigraph with two nodes or more, with weights from `weight`.
fn digraphs(weight: impl Strategy<Value = i64> + Clone) -> impl Strategy<Value = WeightedDigraph> {
    (2..12_u32)
        .prop_flat_map(move |nodes| {
            let arc = (0..nodes, 0..nodes, weight.clone());
            (Just(nodes), prop::collection::vec(arc, 0..40))
        })
        .prop_map(|(nodes, arcs)| {
            let tails: Vec<u32> = arcs.iter().map(|arc| arc.0).collect();
            let heads: Vec<u32> = arcs.iter().map(|arc| arc.1).collect();
            WeightedDigraph {
                graph: Digraph::from_edges(nodes, &tails, &heads).unwrap(),
                weights: arcs.iter().map(|arc| arc.2).collect(),
            }
        })
}

/// A bipartite multigraph whose sides interleave, with its costs.
fn assignments() -> impl Strategy<Value = Assignment> {
    prop::collection::vec(any::<bool>(), 2..12)
        .prop_flat_map(|is_right| {
            let lefts: Vec<u32> = (0..is_right.len() as u32)
                .filter(|&node| !is_right[node as usize])
                .collect();
            let rights: Vec<u32> = (0..is_right.len() as u32)
                .filter(|&node| is_right[node as usize])
                .collect();
            let arc_count = if lefts.is_empty() || rights.is_empty() { 0 } else { 30 };
            let arc = (0..lefts.len().max(1), 0..rights.len().max(1), any::<i64>());
            (
                Just(is_right),
                Just(lefts),
                Just(rights),
                prop::collection::vec(arc, 0..=arc_count),
            )
        })
        .prop_map(|(is_right, lefts, rights, arcs)| {
            let sources: Vec<u32> = arcs.iter().map(|arc| lefts[arc.0]).collect();
            let targets: Vec<u32> = arcs.iter().map(|arc| rights[arc.1]).collect();
            let graph = Graph::from_edges(is_right.len() as u32, &sources, &targets).unwrap();
            Assignment {
                sides: Sides::new(&graph, is_right).unwrap(),
                graph,
                costs: arcs.iter().map(|arc| arc.2).collect(),
            }
        })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn written_digraphs_read_back_equal(original in digraphs(any::<i64>())) {
        prop_assert_eq!(sp::read(&written_sp(&original)).unwrap(), original);
    }

    #[test]
    fn written_networks_read_back_equal(original in digraphs(0..=i64::MAX)) {
        let network = FlowNetwork {
            source: NodeId::new(original.graph.node_count() - 1),
            sink: NodeId::new(0),
            graph: original.graph,
            capacities: original.weights,
        };

        prop_assert_eq!(max::read(&written_max(&network)).unwrap(), network);
    }

    #[test]
    fn written_cost_networks_read_back_equal(
        original in digraphs(0..=i64::MAX),
        seed in any::<u64>(),
    ) {
        let edges = original.graph.edge_count();
        let mut supplies = weights(original.graph.node_count(), i64::MIN..=i64::MAX, seed);
        // A node with no supply has no `n` line.
        supplies[0] = 0;
        let network = CostNetwork {
            supplies,
            lower_bounds: original.weights.iter().map(|capacity| capacity / 2).collect(),
            costs: weights(edges, i64::MIN..=i64::MAX, seed ^ 1),
            capacities: original.weights,
            graph: original.graph,
        };

        prop_assert_eq!(min::read(&written_min(&network)).unwrap(), network);
    }

    #[test]
    fn written_assignments_read_back_equal(original in assignments()) {
        prop_assert_eq!(asn::read(&written_asn(&original)).unwrap(), original);
    }

    #[test]
    fn malformed_text_gives_an_error_rather_than_a_panic(
        input in "(p sp |p max |p min |p asn |n |a |s |t |c |[0-9]{1,22} |-|\n| ){0,30}",
    ) {
        let _ = formats::read(input.as_bytes());
    }

    #[test]
    fn arbitrary_bytes_give_an_error_rather_than_a_panic(input in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = formats::read(&input);
    }
}
