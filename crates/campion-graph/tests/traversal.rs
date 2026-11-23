//! The public behaviour of the searches, components and the bipartite test.

use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::thread;

use campion_graph::{
    ArcId, BfsWorkspace, Components, DfsEvent, Digraph, EdgeId, Graph, NodeId, Parent, Sides, SidesError, SimpleGraph,
    bfs, components, dfs, dfs_visit, directed_bfs, directed_dfs, directed_dfs_visit, two_colour,
};
use campion_testkit::property_config;
use proptest::prelude::*;

fn node(id: u32) -> NodeId {
    NodeId::new(id)
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn parent(id: u32, arc: u32) -> Option<Parent> {
    Some(Parent {
        node: node(id),
        arc: ArcId::new(arc),
    })
}

#[test]
fn bfs_gives_levels_and_parents_and_leaves_unreached_nodes_empty() {
    // Edges: 0 = {0, 1}, 1 = {0, 2}, 2 = {1, 3}, 3 = {2, 3}, 4 = {4, 5}.
    let graph = Graph::from_edges(6, &[0, 0, 1, 2, 4], &[1, 2, 3, 3, 5]).unwrap();

    let search = bfs(&graph, node(0));

    assert_eq!(search.order, nodes(&[0, 1, 2, 3]));
    assert_eq!(search.levels, [Some(0), Some(1), Some(1), Some(2), None, None]);
    assert_eq!(
        search.parents,
        [None, parent(0, 0), parent(0, 2), parent(1, 4), None, None]
    );
}

#[test]
fn dfs_goes_deep_along_the_smallest_head_first() {
    // Edges: 0 = {0, 2}, 1 = {0, 1}, 2 = {1, 3}, 3 = {3, 2}, 4 = {4, 5}.
    let graph = Graph::from_edges(6, &[0, 0, 1, 3, 4], &[2, 1, 3, 2, 5]).unwrap();

    let search = dfs(&graph, node(0));

    assert_eq!(search.order, nodes(&[0, 1, 3, 2]));
    assert_eq!(
        search.parents,
        [None, parent(0, 2), parent(3, 6), parent(1, 4), None, None]
    );
}

#[test]
fn searches_take_the_lowest_arc_of_parallel_edges_and_ignore_self_loops() {
    // Edges: 0 = {0, 0}, 1 = {1, 0}, 2 = {0, 1}, 3 = {1, 1}.
    let graph = Graph::from_edges(2, &[0, 1, 0, 1], &[0, 0, 1, 1]).unwrap();
    let parents = [None, parent(0, 3)];

    let breadth = bfs(&graph, node(0));
    assert_eq!(breadth.order, nodes(&[0, 1]));
    assert_eq!(breadth.levels, [Some(0), Some(1)]);
    assert_eq!(breadth.parents, parents);

    let depth = dfs(&graph, node(0));
    assert_eq!(depth.order, nodes(&[0, 1]));
    assert_eq!(depth.parents, parents);
}

#[test]
fn directed_searches_follow_out_arcs_only() {
    // Edges: 0 = 1 -> 0, 1 = 1 -> 2, 2 = 2 -> 2.
    let graph = Digraph::from_edges(3, &[1, 1, 2], &[0, 2, 2]).unwrap();

    let from_sink = directed_bfs(&graph, node(0));
    assert_eq!(from_sink.order, nodes(&[0]));
    assert_eq!(from_sink.levels, [Some(0), None, None]);
    assert_eq!(directed_dfs(&graph, node(0)).order, nodes(&[0]));

    let breadth = directed_bfs(&graph, node(1));
    assert_eq!(breadth.levels, [Some(1), Some(0), Some(1)]);
    assert_eq!(breadth.parents, [parent(1, 0), None, parent(1, 2)]);

    let depth = directed_dfs(&graph, node(1));
    assert_eq!(depth.order, nodes(&[1, 0, 2]));
    assert_eq!(depth.parents, breadth.parents);
}

#[test]
fn a_search_from_an_unknown_node_panics() {
    let graph = Graph::from_edges(1, &[], &[]).unwrap();

    assert!(std::panic::catch_unwind(|| bfs(&graph, node(1))).is_err());
    assert!(std::panic::catch_unwind(|| dfs(&graph, node(1))).is_err());
}

#[test]
fn a_parallel_edge_to_the_parent_is_a_back_arc() {
    // Edges: 0 = {0, 1}, 1 = {1, 0}, 2 = {1, 1}.
    let graph = Graph::from_edges(2, &[0, 1, 1], &[1, 0, 1]).unwrap();

    let events = graph_events(&graph, [node(0)]);

    let arc = ArcId::new;
    let finish = |id, entry| DfsEvent::Finish { node: node(id), entry };
    assert_eq!(
        events,
        [
            DfsEvent::Discover(node(0)),
            DfsEvent::Tree(arc(0)),
            DfsEvent::Discover(node(1)),
            DfsEvent::Back(arc(2)),
            DfsEvent::Back(arc(4)),
            finish(1, Some(arc(0))),
            finish(0, None),
        ]
    );
}

#[test]
fn a_visitor_that_stops_sees_no_later_event() {
    // A triangle 0, 1, 2 and a separate edge {3, 4}.
    let graph = Graph::from_edges(5, &[0, 1, 2, 3], &[1, 2, 0, 4]).unwrap();
    let digraph = Digraph::from_edges(5, &[0, 1, 2, 3], &[1, 2, 0, 4]).unwrap();
    let all_nodes = || (0..5).map(NodeId::new);
    let all_events = graph_events(&graph, all_nodes());
    let all_directed_events = digraph_events(&digraph, all_nodes());

    assert_stops_after_each_event(&all_events, |visit| dfs_visit(&graph, all_nodes(), visit));
    assert_stops_after_each_event(&all_directed_events, |visit| {
        directed_dfs_visit(&digraph, all_nodes(), visit)
    });
}

/// Checks that `search`, whose full run reports `all_events`, stops after
/// whichever event its visitor asks it to.
fn assert_stops_after_each_event(
    all_events: &[DfsEvent],
    search: impl Fn(&mut dyn FnMut(DfsEvent) -> ControlFlow<usize>) -> ControlFlow<usize>,
) {
    for stop in 0..all_events.len() {
        let mut seen = Vec::new();
        let result = search(&mut |event| {
            seen.push(event);
            if seen.len() > stop {
                ControlFlow::Break(stop)
            } else {
                ControlFlow::Continue(())
            }
        });
        assert_eq!(result, ControlFlow::Break(stop));
        assert_eq!(seen, all_events[..=stop]);
    }
}

fn graph_events(graph: &Graph, roots: impl IntoIterator<Item = NodeId>) -> Vec<DfsEvent> {
    let mut events = Vec::new();
    let flow = dfs_visit(graph, roots, |event| {
        events.push(event);
        ControlFlow::<()>::Continue(())
    });
    assert_eq!(flow, ControlFlow::Continue(()));
    events
}

fn digraph_events(graph: &Digraph, roots: impl IntoIterator<Item = NodeId>) -> Vec<DfsEvent> {
    let mut events = Vec::new();
    let flow = directed_dfs_visit(graph, roots, |event| {
        events.push(event);
        ControlFlow::<()>::Continue(())
    });
    assert_eq!(flow, ControlFlow::Continue(()));
    events
}

/// Runs `search` on a thread whose stack is far too small for a recursive
/// search of the deep graphs below, whatever `RUST_MIN_STACK` says.
fn on_a_small_stack<T: Send>(search: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        let thread = thread::Builder::new().stack_size(64 * 1024).spawn_scoped(scope, search);
        thread.unwrap().join().unwrap()
    })
}

/// Checks that a search of a path visited all of it, one node deeper each time.
fn assert_walked_the_path(order: &[NodeId], parents: &[Option<Parent>], node_count: u32) {
    assert_eq!(order.len(), node_count as usize);
    assert_eq!(parents[0], None);
    for id in 1..node_count {
        assert_eq!(order[id as usize], node(id));
        assert_eq!(parents[id as usize].unwrap().node, node(id - 1));
    }
}

#[test]
fn dfs_walks_a_path_of_a_million_nodes() {
    const NODES: u32 = 1_000_000;
    let sources: Vec<u32> = (0..NODES - 1).collect();
    let targets: Vec<u32> = (1..NODES).collect();

    let graph = Graph::from_edges(NODES, &sources, &targets).unwrap();
    let search = on_a_small_stack(|| dfs(&graph, node(0)));
    assert_walked_the_path(&search.order, &search.parents, NODES);

    let digraph = Digraph::from_edges(NODES, &sources, &targets).unwrap();
    let search = on_a_small_stack(|| directed_dfs(&digraph, node(0)));
    assert_walked_the_path(&search.order, &search.parents, NODES);
}

#[test]
fn components_are_numbered_by_their_smallest_node() {
    // Components: {0, 4}, {1, 3}, {2}, {5} with a self-loop.
    let graph = Graph::from_edges(6, &[4, 3, 3, 5], &[0, 1, 1, 5]).unwrap();

    assert_eq!(
        components(&graph),
        Components {
            count: 4,
            labels: vec![0, 1, 2, 1, 0, 3],
        }
    );
}

#[test]
fn an_empty_graph_has_no_components_and_is_bipartite() {
    let graph = Graph::from_edges(0, &[], &[]).unwrap();

    assert_eq!(
        components(&graph),
        Components {
            count: 0,
            labels: Vec::new(),
        }
    );
    assert!(two_colour(&graph).is_ok());
}

#[test]
fn two_colour_starts_each_component_on_the_left() {
    // Components: 0 - 1 - 2 with a parallel edge, 3 alone, and 4 - 5.
    let graph = Graph::from_edges(6, &[0, 1, 1, 5], &[1, 2, 0, 4]).unwrap();

    let sides = two_colour(&graph).unwrap();

    let right: Vec<bool> = (0..6).map(|id| sides.is_right(node(id))).collect();
    assert_eq!(right, [false, true, false, false, false, true]);
}

#[test]
fn two_colour_ignores_self_loops() {
    let with_loops = Graph::from_edges(3, &[0, 1, 2], &[1, 1, 2]).unwrap();
    let without_loops = Graph::from_edges(3, &[0], &[1]).unwrap();

    assert_eq!(two_colour(&with_loops), two_colour(&without_loops));
    assert!(two_colour(&with_loops).is_ok());
}

#[test]
fn a_doubled_triangle_gives_an_odd_cycle_of_three_arcs() {
    // A triangle whose every side is doubled.
    let (sources, targets) = ([0, 0, 1, 2, 1, 2], [1, 1, 2, 1, 0, 0]);
    let graph = Graph::from_edges(3, &sources, &targets).unwrap();

    let cycle = two_colour(&graph).unwrap_err();

    assert_eq!(cycle.arcs.len(), 3);
    assert_eq!(check_cycle(&sources, &targets, &cycle.arcs), Ok(()));
}

#[test]
fn a_long_odd_cycle_comes_back_whole() {
    const NODES: u32 = 1001;
    let sources: Vec<u32> = (0..NODES).collect();
    let targets: Vec<u32> = (0..NODES).map(|id| (id + 1) % NODES).collect();
    let graph = Graph::from_edges(NODES, &sources, &targets).unwrap();

    let cycle = two_colour(&graph).unwrap_err();

    assert_eq!(cycle.arcs.len(), NODES as usize);
    assert_eq!(check_cycle(&sources, &targets, &cycle.arcs), Ok(()));
}

#[test]
fn an_even_cycle_is_bipartite() {
    let graph = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0]).unwrap();

    assert!(two_colour(&graph).is_ok());
}

#[test]
fn the_cycle_checker_rejects_what_is_not_an_odd_cycle() {
    // A triangle 0, 1, 2, a square 0, 3, 4, 5 and a doubled edge {1, 3}.
    let sources = [0, 1, 2, 0, 3, 4, 5, 1, 1];
    let targets = [1, 2, 0, 3, 4, 5, 0, 3, 3];
    let arcs = |ids: &[u32]| -> Vec<ArcId> { ids.iter().copied().map(ArcId::new).collect() };

    assert_eq!(check_cycle(&sources, &targets, &arcs(&[0, 2, 4])), Ok(()));
    assert!(check_cycle(&sources, &targets, &[]).is_err());
    assert!(check_cycle(&sources, &targets, &arcs(&[0])).is_err(), "not closed");
    assert!(
        check_cycle(&sources, &targets, &arcs(&[0, 4, 2])).is_err(),
        "broken walk"
    );
    assert!(check_cycle(&sources, &targets, &arcs(&[6, 8, 10, 12])).is_err(), "even");
    assert!(check_cycle(&sources, &targets, &arcs(&[14, 17])).is_err(), "even");
    assert!(
        check_cycle(&sources, &targets, &arcs(&[0, 1, 0, 2, 4])).is_err(),
        "a node repeats"
    );
}

#[test]
fn sides_accept_a_valid_split() {
    let graph = Graph::from_edges(4, &[0, 2, 2], &[1, 1, 1]).unwrap();

    let sides = Sides::new(&graph, vec![false, true, false, true]).unwrap();

    assert!(sides.is_right(node(1)));
    assert!(!sides.is_right(node(2)));
}

#[test]
fn sides_reject_the_lowest_edge_inside_a_side() {
    let graph = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3]).unwrap();

    assert_eq!(
        Sides::new(&graph, vec![false, true, true, true]),
        Err(SidesError::EdgeInsideSide { edge: EdgeId::new(1) })
    );
    assert_eq!(
        Sides::new(&graph, vec![false, false, false, false]),
        Err(SidesError::EdgeInsideSide { edge: EdgeId::new(0) })
    );
}

#[test]
fn sides_accept_a_self_loop_whichever_side_its_node_is_on() {
    let graph = Graph::from_edges(1, &[0], &[0]).unwrap();

    assert!(Sides::new(&graph, vec![false]).is_ok());
    assert!(Sides::new(&graph, vec![true]).is_ok());
}

#[test]
fn sides_reject_the_wrong_number_of_flags() {
    let graph = Graph::from_edges(2, &[0], &[1]).unwrap();

    assert_eq!(
        Sides::new(&graph, vec![false]),
        Err(SidesError::NodeCount { nodes: 2, flags: 1 })
    );
}

/// Returns the tail and head of an arc, straight from the endpoint arrays.
fn arc_ends(sources: &[u32], targets: &[u32], arc: ArcId) -> (u32, u32) {
    let edge = arc.index() / 2;
    match arc.index() % 2 {
        0 => (sources[edge], targets[edge]),
        _ => (targets[edge], sources[edge]),
    }
}

/// Checks `arcs` against the endpoint arrays, trusting nothing the graph says.
fn check_cycle(sources: &[u32], targets: &[u32], arcs: &[ArcId]) -> Result<(), &'static str> {
    if arcs.len().is_multiple_of(2) {
        return Err("the length is even");
    }
    let walk: Vec<(u32, u32)> = arcs.iter().map(|&arc| arc_ends(sources, targets, arc)).collect();
    let next_steps = walk.iter().cycle().skip(1);
    if walk.iter().zip(next_steps).any(|(step, next)| step.1 != next.0) {
        return Err("the arcs do not form a closed walk");
    }
    let tails: BTreeSet<u32> = walk.iter().map(|step| step.0).collect();
    if tails.len() != walk.len() {
        return Err("a node repeats");
    }
    Ok(())
}

/// Returns whether any split of the nodes keeps every edge between the sides.
fn has_valid_split(node_count: u32, sources: &[u32], targets: &[u32]) -> bool {
    (0..1_u32 << node_count).any(|split| {
        let is_right = |id: u32| split >> id & 1 == 1;
        sources
            .iter()
            .zip(targets)
            .all(|(&source, &target)| source == target || is_right(source) != is_right(target))
    })
}

/// Returns the nodes reachable from `source` over `edges`, with each one's
/// distance, by relaxing the edge list until nothing changes.
fn distances(node_count: u32, edges: &[(u32, u32)], source: u32) -> Vec<Option<u32>> {
    let mut distances = vec![None; node_count as usize];
    distances[source as usize] = Some(0);
    for _ in 0..node_count {
        for &(tail, head) in edges {
            if let Some(distance) = distances[tail as usize] {
                let through_tail = distance + 1;
                let best = distances[head as usize].get_or_insert(through_tail);
                *best = through_tail.min(*best);
            }
        }
    }
    distances
}

fn both_directions(sources: &[u32], targets: &[u32]) -> Vec<(u32, u32)> {
    let forward = sources.iter().copied().zip(targets.iter().copied());
    forward
        .flat_map(|(source, target)| [(source, target), (target, source)])
        .collect()
}

fn forward_only(sources: &[u32], targets: &[u32]) -> Vec<(u32, u32)> {
    sources.iter().copied().zip(targets.iter().copied()).collect()
}

/// A recursive search, which is safe on these small graphs. Each node's arcs
/// come from the endpoint arrays in the documented order.
fn recursive_order(edges: &[(u32, u32)], at: u32, order: &mut Vec<u32>) {
    order.push(at);
    let mut heads: Vec<u32> = edges.iter().filter(|edge| edge.0 == at).map(|edge| edge.1).collect();
    heads.sort_unstable();
    for head in heads {
        if !order.contains(&head) {
            recursive_order(edges, head, order);
        }
    }
}

/// Checks each parent against the endpoint arrays: its arc must really join
/// the parent to the child.
fn check_parents(sources: &[u32], targets: &[u32], parents: &[Option<Parent>]) -> Result<(), TestCaseError> {
    for (child, entry) in parents.iter().enumerate() {
        if let Some(entry) = entry {
            let (tail, head) = arc_ends(sources, targets, entry.arc);
            prop_assert_eq!(node(tail), entry.node);
            prop_assert_eq!(head as usize, child);
        }
    }
    Ok(())
}

/// The discovery order and parents that the events of a search from one
/// source describe.
fn tree_of_events(
    node_count: u32,
    sources: &[u32],
    targets: &[u32],
    events: &[DfsEvent],
) -> (Vec<NodeId>, Vec<Option<Parent>>) {
    let mut order = Vec::new();
    let mut parents = vec![None; node_count as usize];
    for &event in events {
        match event {
            DfsEvent::Discover(node) => order.push(node),
            DfsEvent::Tree(arc) => {
                let (tail, head) = arc_ends(sources, targets, arc);
                parents[head as usize] = Some(Parent { node: node(tail), arc });
            }
            _ => {}
        }
    }
    (order, parents)
}

/// Checks the events of a whole-graph search against the endpoint arrays.
///
/// It replays the events with a clock and the current path, and checks that
/// every node is discovered and finished once, after its descendants, that
/// each arc event leaves the node on top of the path, and that each arc's kind
/// follows from its head's discovery and finish times at that moment. It
/// returns the arcs reported, in order.
fn check_events(
    node_count: u32,
    sources: &[u32],
    targets: &[u32],
    events: &[DfsEvent],
) -> Result<Vec<ArcId>, TestCaseError> {
    let mut discovered: Vec<Option<usize>> = vec![None; node_count as usize];
    let mut finished: Vec<Option<usize>> = vec![None; node_count as usize];
    let mut path: Vec<u32> = Vec::new();
    let mut reported = Vec::new();
    for (time, &event) in events.iter().enumerate() {
        let arc = match event {
            DfsEvent::Discover(node) => {
                prop_assert_eq!(discovered[node.index()], None);
                discovered[node.index()] = Some(time);
                path.push(node.index() as u32);
                continue;
            }
            DfsEvent::Finish { node, entry } => {
                prop_assert_eq!(
                    path.pop(),
                    Some(node.index() as u32),
                    "a node finishes after its descendants"
                );
                finished[node.index()] = Some(time);
                match entry {
                    Some(arc) => {
                        let (tail, head) = arc_ends(sources, targets, arc);
                        prop_assert_eq!(head as usize, node.index());
                        prop_assert_eq!(path.last(), Some(&tail), "the entry arc leaves the parent");
                    }
                    None => prop_assert!(path.is_empty(), "only a root has no entry arc"),
                }
                continue;
            }
            DfsEvent::Tree(arc) | DfsEvent::Back(arc) | DfsEvent::Forward(arc) | DfsEvent::Cross(arc) => arc,
        };
        let (tail, head) = arc_ends(sources, targets, arc);
        prop_assert_eq!(path.last(), Some(&tail), "an arc leaves the node on top of the path");
        let tail_discovered = discovered[tail as usize].unwrap();
        let expected = match (discovered[head as usize], finished[head as usize]) {
            (None, _) => DfsEvent::Tree(arc),
            (Some(_), None) => DfsEvent::Back(arc),
            (Some(head_discovered), Some(_)) if head_discovered > tail_discovered => DfsEvent::Forward(arc),
            (Some(_), Some(_)) => DfsEvent::Cross(arc),
        };
        prop_assert_eq!(event, expected);
        if let DfsEvent::Tree(_) = event {
            let discover_head = DfsEvent::Discover(node(head));
            prop_assert_eq!(events.get(time + 1), Some(&discover_head));
        }
        reported.push(arc);
    }
    prop_assert!(path.is_empty());
    prop_assert!(finished.iter().all(Option::is_some), "every node is searched");
    Ok(reported)
}

/// Sparse enough that bipartite graphs and long cycles both turn up.
fn edge_arrays() -> impl Strategy<Value = (u32, Vec<u32>, Vec<u32>)> {
    (1..=10_u32).prop_flat_map(|node_count| {
        prop::collection::vec((0..node_count, 0..node_count), 0..=14).prop_map(move |edges| {
            let (sources, targets) = edges.into_iter().unzip();
            (node_count, sources, targets)
        })
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn graph_searches_agree_with_the_edge_list((node_count, sources, targets) in edge_arrays()) {
        let graph = Graph::from_edges(node_count, &sources, &targets).unwrap();
        let edges = both_directions(&sources, &targets);
        let simple = SimpleGraph::new(&graph);
        let mut workspace = BfsWorkspace::new();

        for source in 0..node_count {
            let breadth = bfs(&graph, node(source));
            prop_assert_eq!(&breadth.levels, &distances(node_count, &edges, source));
            check_parents(&sources, &targets, &breadth.parents)?;

            // One workspace serves every source, and agrees with `bfs` on the simple graph.
            workspace.search(&simple, node(source));
            let reached: BTreeSet<NodeId> = workspace.order().iter().copied().collect();
            prop_assert_eq!(reached, breadth.order.iter().copied().collect::<BTreeSet<_>>());
            for index in 0..node_count {
                prop_assert_eq!(workspace.level(node(index)), breadth.levels[index as usize]);
                let parent_level = workspace.parent(node(index)).and_then(|parent| workspace.level(parent));
                let expected = breadth.levels[index as usize].filter(|&level| level > 0).map(|level| level - 1);
                prop_assert_eq!(parent_level, expected);
            }

            let mut order = Vec::new();
            recursive_order(&edges, source, &mut order);
            let depth = dfs(&graph, node(source));
            prop_assert_eq!(&depth.order, &nodes(&order));
            check_parents(&sources, &targets, &depth.parents)?;
        }
    }

    #[test]
    fn digraph_searches_agree_with_the_edge_list((node_count, sources, targets) in edge_arrays()) {
        let graph = Digraph::from_edges(node_count, &sources, &targets).unwrap();
        let edges = forward_only(&sources, &targets);

        for source in 0..node_count {
            let breadth = directed_bfs(&graph, node(source));
            prop_assert_eq!(&breadth.levels, &distances(node_count, &edges, source));
            check_parents(&sources, &targets, &breadth.parents)?;

            let mut order = Vec::new();
            recursive_order(&edges, source, &mut order);
            let depth = directed_dfs(&graph, node(source));
            prop_assert_eq!(&depth.order, &nodes(&order));
            check_parents(&sources, &targets, &depth.parents)?;
            for entry in depth.parents.iter().chain(&breadth.parents).flatten() {
                prop_assert!(entry.arc.is_forward());
            }
        }
    }

    #[test]
    fn visitors_report_the_order_and_parents_of_dfs((node_count, sources, targets) in edge_arrays()) {
        let graph = Graph::from_edges(node_count, &sources, &targets).unwrap();
        let digraph = Digraph::from_edges(node_count, &sources, &targets).unwrap();

        for source in 0..node_count {
            let search = dfs(&graph, node(source));
            let events = graph_events(&graph, [node(source)]);
            let (order, parents) = tree_of_events(node_count, &sources, &targets, &events);
            prop_assert_eq!(order, search.order);
            prop_assert_eq!(parents, search.parents);

            let search = directed_dfs(&digraph, node(source));
            let events = digraph_events(&digraph, [node(source)]);
            let (order, parents) = tree_of_events(node_count, &sources, &targets, &events);
            prop_assert_eq!(order, search.order);
            prop_assert_eq!(parents, search.parents);
        }
    }

    #[test]
    fn a_graph_search_reports_every_edge_once_as_a_tree_or_back_arc((node_count, sources, targets) in edge_arrays()) {
        let graph = Graph::from_edges(node_count, &sources, &targets).unwrap();

        let events = graph_events(&graph, (0..node_count).map(NodeId::new));

        let reported = check_events(node_count, &sources, &targets, &events)?;
        let mut edges: Vec<u32> = reported.iter().map(|arc| arc.edge().index() as u32).collect();
        edges.sort_unstable();
        prop_assert_eq!(edges, (0..sources.len() as u32).collect::<Vec<_>>());
        for event in events {
            prop_assert!(!matches!(event, DfsEvent::Forward(_) | DfsEvent::Cross(_)));
        }
    }

    #[test]
    fn a_digraph_search_reports_every_arc_once((node_count, sources, targets) in edge_arrays()) {
        let graph = Digraph::from_edges(node_count, &sources, &targets).unwrap();

        let events = digraph_events(&graph, (0..node_count).map(NodeId::new));

        let mut reported = check_events(node_count, &sources, &targets, &events)?;
        reported.sort_unstable();
        let arcs: Vec<ArcId> = (0..sources.len() as u32).map(|edge| ArcId::new(2 * edge)).collect();
        prop_assert_eq!(reported, arcs);
    }

    #[test]
    fn components_group_exactly_the_mutually_reachable_nodes((node_count, sources, targets) in edge_arrays()) {
        let graph = Graph::from_edges(node_count, &sources, &targets).unwrap();
        let edges = both_directions(&sources, &targets);

        let found = components(&graph);

        prop_assert_eq!(found.labels.len(), node_count as usize);
        let mut next_label = 0;
        for id in 0..node_count {
            let label = found.labels[id as usize];
            prop_assert!(label <= next_label, "a component's smallest node sets its number");
            if label == next_label {
                next_label += 1;
            }
            let reachable = distances(node_count, &edges, id);
            for other in 0..node_count {
                let same_component = found.labels[other as usize] == label;
                prop_assert_eq!(same_component, reachable[other as usize].is_some());
            }
        }
        prop_assert_eq!(found.count, next_label);
    }

    #[test]
    fn two_colour_returns_a_valid_split_or_a_real_odd_cycle((node_count, sources, targets) in edge_arrays()) {
        let graph = Graph::from_edges(node_count, &sources, &targets).unwrap();

        match two_colour(&graph) {
            Ok(sides) => {
                prop_assert!(has_valid_split(node_count, &sources, &targets));
                for (&source, &target) in sources.iter().zip(&targets).filter(|(source, target)| source != target) {
                    prop_assert_ne!(sides.is_right(node(source)), sides.is_right(node(target)));
                }
                let flags = (0..node_count).map(|id| sides.is_right(node(id))).collect();
                prop_assert_eq!(Sides::new(&graph, flags), Ok(sides));
            }
            Err(cycle) => {
                prop_assert!(!has_valid_split(node_count, &sources, &targets));
                prop_assert!(cycle.arcs.len() >= 3, "a self-loop is not a witness");
                prop_assert_eq!(check_cycle(&sources, &targets, &cycle.arcs), Ok(()));
            }
        }
    }

    #[test]
    fn sides_accept_a_split_exactly_when_every_edge_but_a_self_loop_crosses_it(
        (node_count, sources, targets) in edge_arrays(),
        split in any::<u16>(),
    ) {
        let graph = Graph::from_edges(node_count, &sources, &targets).unwrap();
        let flags: Vec<bool> = (0..node_count).map(|id| split >> id & 1 == 1).collect();
        let crossing = |(&source, &target): (&u32, &u32)| source == target || flags[source as usize] != flags[target as usize];
        let first_inside = sources.iter().zip(&targets).position(|edge| !crossing(edge));

        let result = Sides::new(&graph, flags.clone());

        match first_inside {
            Some(edge) => prop_assert_eq!(
                result,
                Err(SidesError::EdgeInsideSide { edge: EdgeId::new(edge as u32) })
            ),
            None => prop_assert!(result.is_ok()),
        }
    }
}
