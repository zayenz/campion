//! The public behaviour of disjoint paths, vertex connectivity and their oracles.

use campion_graph::brute_force::{self, BruteForceError, MAX_CUT_NODES};
use campion_graph::connectivity::{
    Instance, Violation, directed_vertex_connectivity, edge_disjoint_paths, vertex_connectivity, vertex_disjoint_paths,
};
use campion_graph::flow::{self, FlowError, FlowOutcome};
use campion_graph::generators::{complete, cycle};
use campion_graph::{ArcId, Digraph, EdgeId, Graph, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn node(id: u32) -> NodeId {
    NodeId::new(id)
}

fn arc(id: u32) -> ArcId {
    ArcId::new(id)
}

fn unzipped(ends: &[(u32, u32)]) -> (Vec<u32>, Vec<u32>) {
    ends.iter().copied().unzip()
}

fn graph(nodes: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets) = unzipped(ends);
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn digraph(nodes: u32, ends: &[(u32, u32)]) -> Digraph {
    let (sources, targets) = unzipped(ends);
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

fn unit_flow_value(instance: flow::Instance<'_, i64>) -> i64 {
    match flow::maximum_flow(&instance) {
        FlowOutcome::Optimal(found) => found.value,
        FlowOutcome::Infeasible { .. } => panic!("every capacity is finite"),
    }
}

/// Returns the size of the smallest cut between two nodes made of inner nodes and edges
/// straight from `source` to `sink`, by trying every set of inner nodes. `arcs` holds both
/// directions of an undirected edge.
fn smallest_vertex_cut(nodes: u32, arcs: &[(u32, u32)], source: u32, sink: u32) -> u32 {
    let direct = arcs.iter().filter(|&&arc| arc == (source, sink)).count() as u32;
    let inner = ((1_u32 << nodes) - 1) & !(1 << source) & !(1 << sink);
    let separates = |removed: u32| {
        let mut seen = 1_u32 << source;
        for _ in 0..nodes {
            for &(tail, head) in arcs.iter().filter(|&&arc| arc != (source, sink)) {
                if seen >> tail & 1 == 1 && removed >> head & 1 == 0 {
                    seen |= 1 << head;
                }
            }
        }
        seen >> sink & 1 == 0
    };
    let subsets = (0..=inner).filter(|subset| subset & !inner == 0);
    direct
        + subsets
            .filter(|&set| separates(set))
            .map(u32::count_ones)
            .min()
            .unwrap()
}

/// Returns whether `paths`, given as lists of arcs of `graph`, each visit no node twice.
fn visit_each_node_once(ends: &[[NodeId; 2]], source: NodeId, paths: &[Vec<ArcId>]) -> bool {
    let head = |arc: &ArcId| ends[arc.edge().index()][usize::from(arc.is_forward())];
    paths.iter().all(|path| {
        let mut visited = vec![source];
        visited.extend(path.iter().map(head));
        let count = visited.len();
        visited.sort();
        visited.dedup();
        visited.len() == count
    })
}

/// Small multigraphs with self-loops and two terminals. The same ends make a [`Graph`]
/// and a [`Digraph`].
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    ends: Vec<(u32, u32)>,
    source: u32,
    sink: u32,
}

impl Case {
    fn graph(&self) -> Graph {
        graph(self.nodes, &self.ends)
    }

    fn digraph(&self) -> Digraph {
        digraph(self.nodes, &self.ends)
    }

    fn terminals(&self) -> (NodeId, NodeId) {
        (node(self.source), node(self.sink))
    }

    fn both_ways(&self) -> Vec<(u32, u32)> {
        let reversed = self.ends.iter().map(|&(first, second)| (second, first));
        self.ends.iter().copied().chain(reversed).collect()
    }

    fn permuted(&self, salt: u64) -> Self {
        let order = shuffled(self.ends.len(), salt);
        Self {
            ends: order.iter().map(|&position| self.ends[position]).collect(),
            ..self.clone()
        }
    }
}

fn cases() -> impl Strategy<Value = Case> {
    (2u32..=7).prop_flat_map(|nodes| {
        let ends = prop::collection::vec((0..nodes, 0..nodes), 0..=18);
        (ends, 0..nodes, 1..nodes).prop_map(move |(ends, source, offset)| Case {
            nodes,
            ends,
            source,
            sink: (source + offset) % nodes,
        })
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn edge_disjoint_paths_on_a_graph_match_a_unit_flow(case in cases()) {
        let graph = case.graph();
        let (source, sink) = case.terminals();
        let instance = Instance::undirected(&graph, source, sink).unwrap();

        let found = edge_disjoint_paths(&instance);

        prop_assert_eq!(instance.check_edge_disjoint(&found.paths, &found.source_side), Ok(()));
        prop_assert!(visit_each_node_once(graph.edges(), source, &found.paths));
        let capacities = vec![1; case.ends.len()];
        let unit = flow::Instance::undirected(&graph, &capacities, source, sink).unwrap();
        prop_assert_eq!(found.paths.len() as i64, unit_flow_value(unit));
    }

    #[test]
    fn edge_disjoint_paths_on_a_digraph_match_a_unit_flow(case in cases()) {
        let graph = case.digraph();
        let (source, sink) = case.terminals();
        let instance = Instance::directed(&graph, source, sink).unwrap();

        let found = edge_disjoint_paths(&instance);

        prop_assert_eq!(instance.check_edge_disjoint(&found.paths, &found.source_side), Ok(()));
        prop_assert!(visit_each_node_once(graph.edges(), source, &found.paths));
        let capacities = vec![1; case.ends.len()];
        let unit = flow::Instance::directed(&graph, &capacities, source, sink).unwrap();
        prop_assert_eq!(found.paths.len() as i64, unit_flow_value(unit));
    }

    #[test]
    fn vertex_disjoint_paths_on_a_graph_match_every_cut(case in cases()) {
        let graph = case.graph();
        let (source, sink) = case.terminals();
        let instance = Instance::undirected(&graph, source, sink).unwrap();

        let found = vertex_disjoint_paths(&instance);

        prop_assert_eq!(
            instance.check_vertex_disjoint(&found.paths, &found.separator, &found.direct_edges),
            Ok(())
        );
        let smallest = smallest_vertex_cut(case.nodes, &case.both_ways(), case.source, case.sink);
        prop_assert_eq!(found.paths.len() as u32, smallest);
    }

    #[test]
    fn vertex_disjoint_paths_on_a_digraph_match_every_cut(case in cases()) {
        let graph = case.digraph();
        let (source, sink) = case.terminals();
        let instance = Instance::directed(&graph, source, sink).unwrap();

        let found = vertex_disjoint_paths(&instance);

        prop_assert_eq!(
            instance.check_vertex_disjoint(&found.paths, &found.separator, &found.direct_edges),
            Ok(())
        );
        let smallest = smallest_vertex_cut(case.nodes, &case.ends, case.source, case.sink);
        prop_assert_eq!(found.paths.len() as u32, smallest);
    }

    #[test]
    fn permuting_the_edges_keeps_the_number_of_paths(case in cases(), salt in any::<u64>()) {
        let permuted = case.permuted(salt);
        let (first, second) = (case.graph(), permuted.graph());
        let (source, sink) = case.terminals();
        let instance = Instance::undirected(&first, source, sink).unwrap();
        let other = Instance::undirected(&second, source, sink).unwrap();

        prop_assert_eq!(
            edge_disjoint_paths(&instance).paths.len(),
            edge_disjoint_paths(&other).paths.len()
        );
        prop_assert_eq!(
            vertex_disjoint_paths(&instance).paths.len(),
            vertex_disjoint_paths(&other).paths.len()
        );
    }

    #[test]
    fn vertex_connectivity_agrees_with_the_oracle(case in cases()) {
        let graph = case.graph();

        prop_assert_eq!(Ok(vertex_connectivity(&graph)), brute_force::vertex_connectivity(&graph));
    }

    #[test]
    fn directed_vertex_connectivity_agrees_with_the_oracle(case in cases()) {
        let graph = case.digraph();

        prop_assert_eq!(
            Ok(directed_vertex_connectivity(&graph)),
            brute_force::directed_vertex_connectivity(&graph)
        );
    }
}

#[test]
fn parallel_edges_are_separate_paths() {
    let graph = graph(3, &[(0, 1), (0, 1), (1, 2), (1, 2)]);
    let instance = Instance::undirected(&graph, node(0), node(2)).unwrap();

    assert_eq!(edge_disjoint_paths(&instance).paths.len(), 2);
    assert_eq!(vertex_disjoint_paths(&instance).paths.len(), 1);
}

#[test]
fn an_edge_between_the_terminals_is_a_path_and_part_of_the_cut() {
    let graph = graph(3, &[(0, 2), (2, 0), (0, 1), (1, 2), (1, 1)]);
    let instance = Instance::undirected(&graph, node(0), node(2)).unwrap();

    let found = vertex_disjoint_paths(&instance);

    assert_eq!(found.paths.len(), 3);
    assert_eq!(found.separator, [node(1)]);
    assert_eq!(found.direct_edges, [EdgeId::new(0), EdgeId::new(1)]);
    assert_eq!(
        instance.check_vertex_disjoint(&found.paths, &found.separator, &found.direct_edges),
        Ok(())
    );
}

#[test]
fn a_directed_edge_only_runs_forward() {
    let graph = digraph(2, &[(1, 0)]);
    let instance = Instance::directed(&graph, node(0), node(1)).unwrap();

    assert_eq!(edge_disjoint_paths(&instance).paths, Vec::<Vec<ArcId>>::new());
    let found = vertex_disjoint_paths(&instance);
    assert_eq!(found.paths, Vec::<Vec<ArcId>>::new());
    assert_eq!(found.direct_edges, []);
}

#[test]
fn terminals_in_different_components_have_no_paths() {
    let graph = graph(4, &[(0, 1), (2, 3)]);
    let instance = Instance::undirected(&graph, node(0), node(3)).unwrap();

    let edges = edge_disjoint_paths(&instance);
    let vertices = vertex_disjoint_paths(&instance);

    assert_eq!(instance.check_edge_disjoint(&edges.paths, &edges.source_side), Ok(()));
    assert_eq!(vertices.separator, []);
    assert_eq!(instance.check_vertex_disjoint(&vertices.paths, &[], &[]), Ok(()));
}

#[test]
fn a_path_maps_back_to_arcs_of_the_input() {
    // The path runs against the order the file gives the second edge's ends.
    let graph = graph(3, &[(0, 1), (2, 1)]);
    let instance = Instance::undirected(&graph, node(0), node(2)).unwrap();

    assert_eq!(edge_disjoint_paths(&instance).paths, [[arc(0), arc(3)]]);
    assert_eq!(vertex_disjoint_paths(&instance).paths, [[arc(0), arc(3)]]);
}

#[test]
fn a_cycle_of_the_flow_stays_out_of_the_paths() {
    // Dinic sends 0-2-3-6 and then 0-4-1-3-2-5-6, so the flow runs both ways between
    // nodes 2 and 3, and a walk along it can come back to a node.
    let ends = [(2, 5), (1, 3), (3, 2), (0, 2), (0, 4), (3, 6), (2, 3), (4, 1), (5, 6)];
    let graph = digraph(7, &ends);
    let instance = Instance::directed(&graph, node(0), node(6)).unwrap();

    let found = edge_disjoint_paths(&instance);

    assert_eq!(found.paths.len(), 2);
    assert!(visit_each_node_once(graph.edges(), node(0), &found.paths));
    assert_eq!(instance.check_edge_disjoint(&found.paths, &found.source_side), Ok(()));
}

#[test]
fn terminals_must_be_two_known_nodes() {
    let graph = graph(2, &[(0, 1)]);

    assert_eq!(
        Instance::undirected(&graph, node(1), node(1)).unwrap_err(),
        FlowError::SameTerminals { node: node(1) }
    );
    assert_eq!(
        Instance::undirected(&graph, node(0), node(2)).unwrap_err(),
        FlowError::UnknownNode { node: node(2) }
    );
}

#[test]
fn edge_paths_may_not_share_an_edge() {
    let graph = digraph(2, &[(0, 1), (0, 1)]);
    let instance = Instance::directed(&graph, node(0), node(1)).unwrap();

    assert_eq!(
        instance.check_edge_disjoint(&[vec![arc(0)], vec![arc(0)]], &[true, false]),
        Err(Violation::RepeatedEdge { edge: EdgeId::new(0) })
    );
}

#[test]
fn a_cut_larger_than_the_paths_is_refused() {
    let graph = digraph(3, &[(0, 1), (0, 1), (1, 2)]);
    let instance = Instance::directed(&graph, node(0), node(2)).unwrap();

    assert_eq!(
        instance.check_edge_disjoint(&[vec![arc(0), arc(4)]], &[true, false, false]),
        Err(Violation::CutSize { paths: 1, cut: 2 })
    );
}

#[test]
fn a_cut_must_keep_the_terminals_apart() {
    let graph = digraph(2, &[(0, 1)]);
    let instance = Instance::directed(&graph, node(0), node(1)).unwrap();
    let paths = [vec![arc(0)]];

    assert_eq!(
        instance.check_edge_disjoint(&paths, &[false, false]),
        Err(Violation::SourceOutside)
    );
    assert_eq!(
        instance.check_edge_disjoint(&paths, &[true, true]),
        Err(Violation::SinkInside)
    );
    assert_eq!(
        instance.check_edge_disjoint(&paths, &[true]),
        Err(Violation::SideCount { nodes: 2, flags: 1 })
    );
}

#[test]
fn a_path_must_follow_the_graph_from_source_to_sink() {
    let graph = digraph(3, &[(0, 1), (1, 2)]);
    let instance = Instance::directed(&graph, node(0), node(2)).unwrap();
    let side = [true, false, false];

    assert_eq!(
        instance.check_edge_disjoint(&[vec![arc(9)]], &side),
        Err(Violation::UnknownArc { arc: arc(9) })
    );
    assert_eq!(
        instance.check_edge_disjoint(&[vec![arc(1)]], &side),
        Err(Violation::BackwardArc { arc: arc(1) })
    );
    assert_eq!(
        instance.check_edge_disjoint(&[vec![arc(2)]], &side),
        Err(Violation::BrokenPath { arc: arc(2) })
    );
    assert_eq!(
        instance.check_edge_disjoint(&[vec![arc(0)]], &side),
        Err(Violation::PathEnds)
    );
    assert_eq!(instance.check_edge_disjoint(&[vec![]], &side), Err(Violation::PathEnds));
}

#[test]
fn a_path_may_not_visit_a_node_twice() {
    // The walk 0, 1, 2, 3, 1, 4 reaches the sink on edges nothing else uses.
    let ends = [(0, 1), (1, 2), (2, 3), (3, 1), (1, 4)];
    let side = [true, false, false, false, false];
    let walk = [vec![arc(0), arc(2), arc(4), arc(6), arc(8)]];
    let repeated = Err(Violation::RepeatedNode { node: node(1) });

    let undirected = graph(5, &ends);
    let instance = Instance::undirected(&undirected, node(0), node(4)).unwrap();
    assert_eq!(instance.check_edge_disjoint(&walk, &side), repeated);

    let directed = digraph(5, &ends);
    let instance = Instance::directed(&directed, node(0), node(4)).unwrap();
    assert_eq!(instance.check_edge_disjoint(&walk, &side), repeated);
}

#[test]
fn vertex_paths_may_not_share_an_inner_node() {
    // Two edge-disjoint paths through node 1, for which the separator looks large enough.
    let graph = graph(4, &[(0, 1), (0, 1), (1, 3), (1, 3), (0, 2), (2, 3)]);
    let instance = Instance::undirected(&graph, node(0), node(3)).unwrap();
    let paths = [vec![arc(0), arc(4)], vec![arc(2), arc(6)]];

    assert_eq!(
        instance.check_vertex_disjoint(&paths, &[node(1), node(2)], &[]),
        Err(Violation::RepeatedNode { node: node(1) })
    );
}

#[test]
fn a_repeated_separator_node_does_not_count_twice() {
    // A set of two paths cannot exist here, so a separator of two must not pass for one.
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let instance = Instance::undirected(&graph, node(0), node(2)).unwrap();

    assert_eq!(
        instance.check_vertex_disjoint(&[vec![arc(0), arc(2)]], &[node(1), node(1)], &[]),
        Err(Violation::RepeatedNode { node: node(1) })
    );
}

#[test]
fn a_separator_must_cut_every_way_and_match_the_paths() {
    let graph = graph(4, &[(0, 1), (1, 3), (0, 2), (2, 3)]);
    let instance = Instance::undirected(&graph, node(0), node(3)).unwrap();
    let paths = [vec![arc(0), arc(2)], vec![arc(4), arc(6)]];

    assert_eq!(
        instance.check_vertex_disjoint(&paths[..1], &[node(1)], &[]),
        Err(Violation::NotSeparated)
    );
    assert_eq!(
        instance.check_vertex_disjoint(&paths[..1], &[node(1), node(2)], &[]),
        Err(Violation::CutSize { paths: 1, cut: 2 })
    );
    assert_eq!(instance.check_vertex_disjoint(&paths, &[node(1), node(2)], &[]), Ok(()));
}

#[test]
fn a_separator_holds_known_inner_nodes() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let instance = Instance::undirected(&graph, node(0), node(2)).unwrap();

    assert_eq!(
        instance.check_vertex_disjoint(&[], &[node(0)], &[]),
        Err(Violation::TerminalInCut { node: node(0) })
    );
    assert_eq!(
        instance.check_vertex_disjoint(&[], &[node(3)], &[]),
        Err(Violation::UnknownNode { node: node(3) })
    );
}

#[test]
fn direct_edges_must_be_real_and_used_once() {
    let graph = digraph(3, &[(0, 2), (2, 0), (0, 1)]);
    let instance = Instance::directed(&graph, node(0), node(2)).unwrap();

    assert_eq!(
        instance.check_vertex_disjoint(&[vec![arc(0)], vec![arc(0)]], &[], &[EdgeId::new(0)]),
        Err(Violation::RepeatedEdge { edge: EdgeId::new(0) })
    );
    assert_eq!(
        instance.check_vertex_disjoint(&[vec![arc(0)]], &[], &[EdgeId::new(0), EdgeId::new(0)]),
        Err(Violation::RepeatedEdge { edge: EdgeId::new(0) })
    );
    assert_eq!(
        instance.check_vertex_disjoint(&[vec![arc(0)]], &[], &[EdgeId::new(1)]),
        Err(Violation::NotDirect { edge: EdgeId::new(1) })
    );
    assert_eq!(
        instance.check_vertex_disjoint(&[vec![arc(0)]], &[], &[EdgeId::new(3)]),
        Err(Violation::UnknownEdge { edge: EdgeId::new(3) })
    );
}

#[test]
fn a_complete_graph_needs_all_but_one_node_gone() {
    assert_eq!(vertex_connectivity(&complete(5).unwrap()), 4);
    assert_eq!(vertex_connectivity(&complete(1).unwrap()), 0);
    assert_eq!(vertex_connectivity(&graph(0, &[])), 0);
}

#[test]
fn a_cycle_has_connectivity_two() {
    assert_eq!(vertex_connectivity(&cycle(6).unwrap()), 2);
}

#[test]
fn parallel_edges_and_self_loops_do_not_raise_connectivity() {
    let graph = graph(3, &[(0, 1), (0, 1), (1, 2), (1, 2), (0, 0)]);

    assert_eq!(vertex_connectivity(&graph), 1);
}

#[test]
fn a_disconnected_graph_has_connectivity_zero() {
    assert_eq!(vertex_connectivity(&graph(3, &[(0, 1)])), 0);
}

#[test]
fn a_digraph_needs_a_way_in_both_directions() {
    let there_and_back = digraph(2, &[(0, 1), (1, 0)]);
    let one_way = digraph(2, &[(0, 1)]);

    assert_eq!(directed_vertex_connectivity(&there_and_back), 1);
    assert_eq!(directed_vertex_connectivity(&one_way), 0);
    assert_eq!(directed_vertex_connectivity(&digraph(1, &[])), 0);
}

#[test]
fn the_connectivity_oracle_finds_hand_computed_values() {
    let bow_tie = graph(5, &[(0, 1), (0, 2), (1, 2), (2, 3), (2, 4), (3, 4)]);

    assert_eq!(brute_force::vertex_connectivity(&bow_tie), Ok(1));
    assert_eq!(brute_force::vertex_connectivity(&complete(4).unwrap()), Ok(3));
    assert_eq!(brute_force::vertex_connectivity(&graph(0, &[])), Ok(0));
    assert_eq!(
        brute_force::directed_vertex_connectivity(&digraph(3, &[(0, 1), (1, 2), (2, 0)])),
        Ok(1)
    );
}

#[test]
fn the_connectivity_oracle_refuses_a_large_graph() {
    let nodes = MAX_CUT_NODES + 1;

    assert_eq!(
        brute_force::vertex_connectivity(&graph(nodes, &[])),
        Err(BruteForceError::TooManyCutNodes { nodes })
    );
    assert_eq!(
        brute_force::directed_vertex_connectivity(&digraph(nodes, &[])),
        Err(BruteForceError::TooManyCutNodes { nodes })
    );
}
