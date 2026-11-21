//! The public behaviour of the Dulmage-Mendelsohn decomposition, against brute force.

use campion_graph::brute_force::maximum_matching_size;
use campion_graph::dulmage_mendelsohn::{
    Decomposition, DecompositionError, DecompositionWorkspace, Part, decompose, decompose_from,
};
use campion_graph::matching::MatchingWorkspace;
use campion_graph::{ArcId, EdgeId, Graph, Mask, NodeId, Sides, View};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::collection::vec;
use proptest::prelude::*;

/// The most edges of a generated graph, few enough to enumerate every matching.
const MAX_GENERATED_EDGES: usize = 12;

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

/// The edges of `graph` whose ends both pass `keeps`, on the same nodes.
fn subgraph(graph: &Graph, keeps: impl Fn(NodeId) -> bool) -> Graph {
    let ends: Vec<(u32, u32)> = graph
        .edges()
        .iter()
        .filter(|ends| ends.iter().all(|&node| keeps(node)))
        .map(|&[first, second]| (first.index() as u32, second.index() as u32))
        .collect();
    self::graph(graph.node_count(), &ends)
}

fn is_self_loop(graph: &Graph, edge: EdgeId) -> bool {
    let [first, second] = graph.ends(edge);
    first == second
}

/// Every maximum matching of `graph`, as its edges in ascending order.
fn maximum_matchings(graph: &Graph) -> Vec<Vec<EdgeId>> {
    fn extend(graph: &Graph, next: u32, used: &mut Vec<bool>, chosen: &mut Vec<EdgeId>, found: &mut Vec<Vec<EdgeId>>) {
        if next == graph.edge_count() {
            found.push(chosen.clone());
            return;
        }
        extend(graph, next + 1, used, chosen, found);
        let edge = EdgeId::new(next);
        let [first, second] = graph.ends(edge);
        if first == second || used[first.index()] || used[second.index()] {
            return;
        }
        used[first.index()] = true;
        used[second.index()] = true;
        chosen.push(edge);
        extend(graph, next + 1, used, chosen, found);
        chosen.pop();
        used[first.index()] = false;
        used[second.index()] = false;
    }
    let mut matchings = Vec::new();
    let mut used = vec![false; graph.node_count() as usize];
    extend(graph, 0, &mut used, &mut Vec::new(), &mut matchings);
    let largest = matchings.iter().map(Vec::len).max().unwrap_or(0);
    matchings.retain(|matching| matching.len() == largest);
    for matching in &mut matchings {
        matching.sort();
    }
    matchings
}

fn mates_of(graph: &Graph, edges: &[EdgeId]) -> Vec<Option<ArcId>> {
    let mut mates = vec![None; graph.node_count() as usize];
    for &edge in edges {
        let [first, second] = graph.ends(edge);
        let forward = ArcId::new(2 * edge.index() as u32);
        mates[first.index()] = Some(forward);
        mates[second.index()] = Some(forward.rev());
    }
    mates
}

/// A bipartite multigraph with parallel edges, self-loops, isolated nodes and side ids
/// that interleave.
fn bipartite_multigraph() -> impl Strategy<Value = (Graph, Sides)> {
    (vec(any::<bool>(), 0..9), vec(any::<u64>(), 0..=MAX_GENERATED_EDGES)).prop_map(|(is_right, salts)| {
        let side = |right: bool| -> Vec<u32> {
            (0..is_right.len() as u32)
                .filter(|&node| is_right[node as usize] == right)
                .collect()
        };
        let (lefts, rights) = (side(false), side(true));
        let pick = |choices: &[u32], salt: u64| choices[(salt % choices.len() as u64) as usize];
        let mut ends = Vec::new();
        for (index, &salt) in salts.iter().enumerate() {
            let chooser = scrambled(salt, index);
            if chooser.is_multiple_of(8) && !is_right.is_empty() {
                let node = (salt % is_right.len() as u64) as u32;
                ends.push((node, node));
            } else if !lefts.is_empty() && !rights.is_empty() {
                let (left, right) = (pick(&lefts, salt), pick(&rights, chooser));
                ends.push(if chooser.is_multiple_of(2) {
                    (left, right)
                } else {
                    (right, left)
                });
            }
        }
        let graph = graph(is_right.len() as u32, &ends);
        let sides = Sides::new(&graph, is_right).unwrap();
        (graph, sides)
    })
}

/// The coarse parts by their definition through free nodes: a node of the side with a
/// surplus is in a part if some maximum matching leaves it free, and a node of the other
/// side if it neighbours such a node.
fn parts_by_free_nodes(graph: &Graph, sides: &Sides) -> Vec<Part> {
    let size = maximum_matching_size(graph).unwrap();
    let is_sometimes_free: Vec<bool> = (0..graph.node_count())
        .map(|removed| maximum_matching_size(&subgraph(graph, |node| node.index() as u32 != removed)).unwrap() == size)
        .collect();
    let neighbours_sometimes_free_on = |node: NodeId, right: bool| {
        graph
            .neighbours(node)
            .iter()
            .any(|&neighbour| sides.is_right(neighbour) == right && is_sometimes_free[neighbour.index()])
    };
    (0..graph.node_count())
        .map(NodeId::new)
        .map(|node| {
            let right = sides.is_right(node);
            let is_reached_from = |free_side_is_right: bool| {
                if right == free_side_is_right {
                    is_sometimes_free[node.index()]
                } else {
                    neighbours_sometimes_free_on(node, free_side_is_right)
                }
            };
            if is_reached_from(false) {
                Part::OverDetermined
            } else if is_reached_from(true) {
                Part::UnderDetermined
            } else {
                Part::Square
            }
        })
        .collect()
}

fn assert_blocks_have_perfect_matchings(graph: &Graph, decomposition: &Decomposition) {
    for block in 0..decomposition.block_count {
        let is_in_block = |node: NodeId| decomposition.blocks[node.index()] == Some(block);
        let size = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| is_in_block(node))
            .count();
        let matched = maximum_matching_size(&subgraph(graph, is_in_block)).unwrap();
        assert_eq!(2 * matched as usize, size, "block {block}");
    }
}

#[test]
fn a_chain_of_forced_choices_splits_into_blocks() {
    // Left 0 takes right 3 alone, so left 1 must take right 4, and left 2 right 5. The
    // edges from left 1 to right 3 and from left 2 to right 4 are in no maximum matching.
    let chain = graph(6, &[(0, 3), (1, 3), (1, 4), (2, 4), (2, 5)]);
    let sides = Sides::new(&chain, vec![false, false, false, true, true, true]).unwrap();

    let decomposition = decompose(&chain, &sides).unwrap();

    assert_eq!(decomposition.parts, [Part::Square; 6]);
    assert_eq!(decomposition.block_count, 3);
    assert_eq!(
        decomposition.blocks,
        [Some(0), Some(1), Some(2), Some(0), Some(1), Some(2)]
    );
    assert_eq!(decomposition.in_some_maximum_matching, [true, false, true, false, true]);
}

#[test]
fn surplus_nodes_on_each_side_make_the_outer_parts() {
    // Lefts 0 and 1 share right 4, rights 5 and 6 share left 2, and left 3 with right 7
    // form a square of their own. The edge from left 3 to right 4 joins two parts.
    let graph = graph(8, &[(0, 4), (1, 4), (2, 5), (2, 6), (3, 7), (3, 4)]);
    let sides = Sides::new(&graph, (0..8).map(|node| node >= 4).collect()).unwrap();

    let decomposition = decompose(&graph, &sides).unwrap();

    use Part::{OverDetermined as Over, Square, UnderDetermined as Under};
    assert_eq!(
        decomposition.parts,
        [Over, Over, Under, Square, Over, Under, Under, Square]
    );
    assert_eq!(
        decomposition.in_some_maximum_matching,
        [true, true, true, true, true, false]
    );
}

#[test]
fn self_loops_and_isolated_nodes_are_inert() {
    let graph = graph(3, &[(0, 0), (0, 1), (1, 1)]);
    let sides = Sides::new(&graph, vec![false, true, false]).unwrap();

    let decomposition = decompose(&graph, &sides).unwrap();

    assert_eq!(decomposition.parts, [Part::Square, Part::Square, Part::OverDetermined]);
    assert_eq!(decomposition.in_some_maximum_matching, [false, true, false]);
}

#[test]
fn an_invalid_matching_is_refused() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let sides = Sides::new(&path, vec![false, true, false]).unwrap();

    assert_eq!(
        decompose_from(&path, &sides, &[None]),
        Err(DecompositionError::MateCount { nodes: 3, mates: 1 })
    );
    let one_sided = [Some(ArcId::new(0)), None, None];
    assert_eq!(
        decompose_from(&path, &sides, &one_sided),
        Err(DecompositionError::InvalidMate { node: NodeId::new(0) })
    );
    let missing_arc = [Some(ArcId::new(9)), None, None];
    assert_eq!(
        decompose_from(&path, &sides, &missing_arc),
        Err(DecompositionError::InvalidMate { node: NodeId::new(0) })
    );
    let wrong_sides = Sides::new(&graph(3, &[]), vec![false, false, false]).unwrap();
    assert!(matches!(
        decompose_from(&path, &wrong_sides, &[None; 3]),
        Err(DecompositionError::Sides(_))
    ));
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn an_edge_is_in_some_maximum_matching_exactly_when_brute_force_finds_one((graph, sides) in bipartite_multigraph()) {
        let decomposition = decompose(&graph, &sides).unwrap();
        let size = maximum_matching_size(&graph).unwrap();

        for edge in (0..graph.edge_count()).map(EdgeId::new) {
            let ends = graph.ends(edge);
            let rest = subgraph(&graph, |node| !ends.contains(&node));
            let is_expected = !is_self_loop(&graph, edge) && maximum_matching_size(&rest).unwrap() + 1 == size;
            prop_assert_eq!(decomposition.in_some_maximum_matching[edge.index()], is_expected, "edge {:?}", edge);
        }
    }

    #[test]
    fn coarse_parts_follow_their_definition_and_blocks_match_perfectly((graph, sides) in bipartite_multigraph()) {
        let decomposition = decompose(&graph, &sides).unwrap();

        prop_assert_eq!(&decomposition.parts, &parts_by_free_nodes(&graph, &sides));
        for (part, block) in decomposition.parts.iter().zip(&decomposition.blocks) {
            prop_assert_eq!(*part == Part::Square, block.is_some());
        }
        assert_blocks_have_perfect_matchings(&graph, &decomposition);
    }

    #[test]
    fn every_maximum_matching_gives_the_same_decomposition((graph, sides) in bipartite_multigraph()) {
        let expected = decompose(&graph, &sides).unwrap();

        for matching in maximum_matchings(&graph) {
            let decomposition = decompose_from(&graph, &sides, &mates_of(&graph, &matching));
            prop_assert_eq!(decomposition.as_ref(), Ok(&expected), "from {:?}", matching);
        }
    }

    #[test]
    fn a_matching_short_of_maximum_is_refused((graph, sides) in bipartite_multigraph()) {
        let mut matching = maximum_matchings(&graph).swap_remove(0);
        prop_assume!(!matching.is_empty());
        matching.pop();

        let refused = decompose_from(&graph, &sides, &mates_of(&graph, &matching));
        let is_not_maximum = matches!(refused, Err(DecompositionError::NotMaximum { .. }));
        prop_assert!(is_not_maximum);
    }
}

// Views.

/// A bipartite graph with node and edge masks that hide part of it.
#[derive(Debug, Clone)]
struct Viewed {
    graph: Graph,
    sides: Sides,
    nodes: Mask,
    edges: Mask,
}

impl Viewed {
    fn view(&self) -> View<'_> {
        View {
            nodes: Some(&self.nodes),
            edges: Some(&self.edges),
        }
    }

    fn shows_node(&self, node: NodeId) -> bool {
        self.nodes.shows(node.index())
    }

    fn shows_edge(&self, edge: EdgeId) -> bool {
        self.edges.shows(edge.index()) && self.graph.ends(edge).iter().all(|&end| self.shows_node(end))
    }

    /// The visible edges in order, as a graph on the same nodes, and for each of its edges
    /// the edge of the whole graph that it is.
    fn visible_part(&self) -> (Graph, Vec<EdgeId>) {
        let original_edges: Vec<EdgeId> = (0..self.graph.edge_count())
            .map(EdgeId::new)
            .filter(|&edge| self.shows_edge(edge))
            .collect();
        let ends: Vec<(u32, u32)> = original_edges
            .iter()
            .map(|&edge| {
                let [first, second] = self.graph.ends(edge);
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        (graph(self.graph.node_count(), &ends), original_edges)
    }

    /// The same graph and view with the edges in `order`: edge `i` here is edge
    /// `order[i]` of this one.
    fn permuted(&self, order: &[usize]) -> Self {
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&position| {
                let [first, second] = self.graph.edges()[position];
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        let graph = graph(self.graph.node_count(), &ends);
        let sides = Sides::new(&graph, is_right(&self.sides, &graph)).unwrap();
        let mut edges = Mask::showing_all(graph.edge_count());
        for (position, &original) in order.iter().enumerate() {
            if !self.edges.shows(original) {
                edges.hide(position);
            }
        }
        Self {
            graph,
            sides,
            nodes: self.nodes.clone(),
            edges,
        }
    }
}

/// A bipartite multigraph with about a quarter of its nodes and edges hidden.
fn viewed_bipartite_multigraph() -> impl Strategy<Value = Viewed> {
    (bipartite_multigraph(), any::<u64>()).prop_map(|((graph, sides), salt)| {
        let mask = |len: u32, offset: usize| {
            let mut mask = Mask::showing_all(len);
            for index in (0..len as usize).filter(|&index| scrambled(salt, offset + index).is_multiple_of(4)) {
                mask.hide(index);
            }
            mask
        };
        let nodes = mask(graph.node_count(), 0);
        let edges = mask(graph.edge_count(), graph.node_count() as usize);
        Viewed {
            graph,
            sides,
            nodes,
            edges,
        }
    })
}

fn is_right(sides: &Sides, graph: &Graph) -> Vec<bool> {
    (0..graph.node_count())
        .map(|node| sides.is_right(NodeId::new(node)))
        .collect()
}

/// What a [`DecompositionWorkspace`] reads.
#[derive(Debug, Default, PartialEq)]
struct Reading {
    parts: Vec<Option<Part>>,
    blocks: Vec<Option<u32>>,
    block_count: u32,
    in_some_maximum_matching: Vec<Option<bool>>,
}

impl Reading {
    fn of(workspace: &DecompositionWorkspace) -> Self {
        Self {
            parts: workspace.parts().to_vec(),
            blocks: workspace.blocks().to_vec(),
            block_count: workspace.block_count(),
            in_some_maximum_matching: workspace.in_some_maximum_matching().to_vec(),
        }
    }

    /// What a workspace should read for `viewed`, given the decomposition of its visible
    /// part and the edges of the whole graph that that part's edges are.
    fn expected(viewed: &Viewed, visible: &Decomposition, original_edges: &[EdgeId]) -> Self {
        let shown = |node: u32| viewed.shows_node(NodeId::new(node));
        let mut in_some_maximum_matching = vec![None; viewed.graph.edge_count() as usize];
        for (&original, &membership) in original_edges.iter().zip(&visible.in_some_maximum_matching) {
            in_some_maximum_matching[original.index()] = Some(membership);
        }
        Self {
            parts: (0..viewed.graph.node_count())
                .map(|node| shown(node).then_some(visible.parts[node as usize]))
                .collect(),
            blocks: (0..viewed.graph.node_count())
                .map(|node| visible.blocks[node as usize].filter(|_| shown(node)))
                .collect(),
            block_count: visible.block_count,
            in_some_maximum_matching,
        }
    }
}

/// Decomposes what `viewed` shows from the maximum matching that a [`MatchingWorkspace`]
/// finds of it.
fn decomposed(viewed: &Viewed) -> Reading {
    let mut matching = MatchingWorkspace::new();
    matching
        .maximum_bipartite_in(&viewed.graph, &viewed.sides, viewed.view())
        .unwrap();
    let mut workspace = DecompositionWorkspace::new();
    workspace
        .decompose_in(&viewed.graph, &viewed.sides, viewed.view(), matching.mates())
        .unwrap();
    Reading::of(&workspace)
}

#[test]
fn a_mate_that_the_view_hides_is_refused() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let sides = Sides::new(&path, vec![false, true, false]).unwrap();
    let first_matched = [Some(ArcId::new(0)), Some(ArcId::new(1)), None];
    let mut hidden_edge = Mask::showing_all(2);
    hidden_edge.hide(0);
    let mut hidden_node = Mask::showing_all(3);
    hidden_node.hide(1);
    let mut workspace = DecompositionWorkspace::new();

    for view in [
        View {
            nodes: None,
            edges: Some(&hidden_edge),
        },
        View {
            nodes: Some(&hidden_node),
            edges: None,
        },
    ] {
        assert_eq!(
            workspace.decompose_in(&path, &sides, view, &first_matched),
            Err(DecompositionError::InvalidMate { node: NodeId::new(0) })
        );
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_view_decomposes_as_its_visible_part_from_every_maximum_matching(viewed in viewed_bipartite_multigraph()) {
        let (visible, original_edges) = viewed.visible_part();
        let visible_sides = Sides::new(&visible, is_right(&viewed.sides, &visible)).unwrap();
        let matchings = maximum_matchings(&visible);
        let decomposition = decompose_from(&visible, &visible_sides, &mates_of(&visible, &matchings[0])).unwrap();
        let expected = Reading::expected(&viewed, &decomposition, &original_edges);
        let mut workspace = DecompositionWorkspace::new();

        for matching in matchings {
            let edges: Vec<EdgeId> = matching.iter().map(|edge| original_edges[edge.index()]).collect();
            workspace.decompose_in(&viewed.graph, &viewed.sides, viewed.view(), &mates_of(&viewed.graph, &edges)).unwrap();
            prop_assert_eq!(&Reading::of(&workspace), &expected, "from {:?}", edges);
        }
    }

    #[test]
    fn a_matching_short_of_maximum_on_the_view_is_refused_and_clears_the_results(viewed in viewed_bipartite_multigraph()) {
        let (visible, original_edges) = viewed.visible_part();
        let mut matching: Vec<EdgeId> = maximum_matchings(&visible)
            .swap_remove(0)
            .iter()
            .map(|edge| original_edges[edge.index()])
            .collect();
        prop_assume!(!matching.is_empty());
        let mut workspace = DecompositionWorkspace::new();
        workspace.decompose_in(&viewed.graph, &viewed.sides, viewed.view(), &mates_of(&viewed.graph, &matching)).unwrap();
        matching.pop();

        let refused = workspace.decompose_in(&viewed.graph, &viewed.sides, viewed.view(), &mates_of(&viewed.graph, &matching));

        let is_not_maximum = matches!(refused, Err(DecompositionError::NotMaximum { .. }));
        prop_assert!(is_not_maximum);
        prop_assert_eq!(Reading::of(&workspace), Reading::default());
    }

    #[test]
    fn permuting_the_edges_keeps_memberships_and_blocks_in_a_view(viewed in viewed_bipartite_multigraph(), salt in any::<u64>()) {
        let order = shuffled(viewed.graph.edge_count() as usize, salt);

        let original = decomposed(&viewed);
        let permuted = decomposed(&viewed.permuted(&order));

        prop_assert_eq!(&permuted.parts, &original.parts);
        prop_assert_eq!(&permuted.blocks, &original.blocks);
        for (position, &edge) in order.iter().enumerate() {
            prop_assert_eq!(permuted.in_some_maximum_matching[position], original.in_some_maximum_matching[edge], "edge {}", edge);
        }
    }
}
