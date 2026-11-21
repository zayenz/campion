//! The public behaviour of maximum bipartite matching, its checkers and its oracle.

use campion_core::{CheckError, Solution, SolutionChecker};
use campion_graph::brute_force::{BruteForceError, MAX_EDGES, maximum_matching_size};
use campion_graph::generators::{RandomBipartite, random_bipartite, random_tree};
use campion_graph::matching::{
    BipartiteMatching, HallSetError, Instance, MatchingWorkspace, Violation, maximum_bipartite_matching,
    maximum_matching,
};
use campion_graph::{EdgeId, Graph, Mask, NodeId, Sides, SidesError, View, ViewError, two_colour};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::collection::vec;
use proptest::prelude::*;

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

fn path(node_count: u32) -> Graph {
    let ends: Vec<(u32, u32)> = (1..node_count).map(|node| (node - 1, node)).collect();
    graph(node_count, &ends)
}

fn complete_bipartite(left: u32, right: u32) -> Graph {
    let ends: Vec<(u32, u32)> = (0..left)
        .flat_map(|first| (0..right).map(move |second| (first, left + second)))
        .collect();
    graph(left + right, &ends)
}

fn matching_of(graph: &Graph) -> BipartiteMatching {
    maximum_bipartite_matching(graph, &two_colour(graph).unwrap()).unwrap()
}

fn matching_violation(graph: &Graph, claim: &[u32]) -> Violation {
    Instance::new(graph).recompute_cost(&edges(claim)).unwrap_err()
}

fn cover_violation(graph: &Graph, claim: &[u32], cover: &[u32]) -> Violation {
    Instance::new(graph)
        .check_cover(&edges(claim), &nodes(cover))
        .unwrap_err()
}

/// Asserts everything a result promises that needs no oracle.
fn assert_proven_maximum(graph: &Graph, matching: &BipartiteMatching) {
    let instance = Instance::new(graph);
    let claimed = Solution::new(matching.edges.clone(), matching.edges.len() as i64).unwrap();
    assert_eq!(instance.check(&claimed), Ok(()));
    assert_eq!(instance.check_cover(&matching.edges, &matching.cover), Ok(()));
    assert!(matching.edges.is_sorted());
    assert!(matching.cover.is_sorted());
    assert_mates_agree_with_edges(graph, matching);
}

fn assert_mates_agree_with_edges(graph: &Graph, matching: &BipartiteMatching) {
    assert_eq!(matching.mates.len(), graph.node_count() as usize);
    let matched_nodes = matching.mates.iter().flatten().count();
    assert_eq!(matched_nodes, 2 * matching.edges.len());
    for (node, arc) in matching.mates.iter().enumerate() {
        let Some(arc) = *arc else { continue };
        assert!(matching.edges.binary_search(&arc.edge()).is_ok());
        assert_eq!(graph.head(arc.rev()), NodeId::new(node as u32));
        assert_eq!(matching.mates[graph.head(arc).index()], Some(arc.rev()));
    }
}

/// A multigraph with parallel edges, self-loops, isolated nodes and side ids that
/// interleave, with at most [`MAX_EDGES`] candidates for the oracle.
fn multigraph() -> impl Strategy<Value = (Graph, Vec<bool>)> {
    (vec(any::<bool>(), 0..10), vec(any::<u64>(), 0..=MAX_EDGES)).prop_map(|(is_right, salts)| {
        let side = |right: bool| -> Vec<u32> {
            (0..is_right.len() as u32)
                .filter(|&n| is_right[n as usize] == right)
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
        (graph(is_right.len() as u32, &ends), is_right)
    })
}

/// A graph under construction from traps, which defeat the minimum-degree start.
/// That start solves most graphs alone, and these reach the search instead.
#[derive(Default)]
struct Traps {
    ends: Vec<(u32, u32)>,
    is_right: Vec<bool>,
}

impl Traps {
    fn add_nodes(&mut self, is_right: impl IntoIterator<Item = bool>) -> Vec<u32> {
        let first = self.is_right.len() as u32;
        self.is_right.extend(is_right);
        (first..self.is_right.len() as u32).collect()
    }

    fn join(&mut self, lefts: &[u32], rights: &[u32]) {
        for &left in lefts {
            self.ends.extend(rights.iter().map(|&right| (left, right)));
        }
    }

    /// Adds a path of `2 * depth + 2` nodes, with a dense block at each end. The
    /// path's inner nodes have the lowest degree, so the start takes them first and
    /// matches them to each other. That strands both ends, and with them a node of
    /// each block, which only one augmenting path through the whole trap can repair.
    /// The graph has a perfect matching, which pairs the path's nodes the other way.
    fn add(&mut self, depth: u32) {
        let (first_lefts, first_rights) = (self.add_nodes([false; 3]), self.add_nodes([true; 3]));
        let (last_lefts, last_rights) = (self.add_nodes([false; 3]), self.add_nodes([true; 3]));
        let path = self.add_nodes((0..2 * depth + 2).map(|position| position % 2 == 1));
        self.join(&first_lefts, &first_rights);
        self.join(&last_lefts, &last_rights);
        self.join(&path[..1], &first_rights);
        self.join(&last_lefts, &path[path.len() - 1..]);
        self.ends.extend(path.windows(2).map(|pair| (pair[0], pair[1])));
    }

    /// Adds edges between random left and right nodes. Paths then cross, so a phase
    /// can use up a node that the disjoint paths of a repair need.
    fn add_cross_edges(&mut self, count: usize, salt: u64) {
        let side = |is_right: bool| -> Vec<u32> {
            let nodes = 0..self.is_right.len() as u32;
            nodes.filter(|&node| self.is_right[node as usize] == is_right).collect()
        };
        let (lefts, rights) = (side(false), side(true));
        for index in 0..count {
            let left = lefts[(scrambled(salt, 2 * index) % lefts.len() as u64) as usize];
            let right = rights[(scrambled(salt, 2 * index + 1) % rights.len() as u64) as usize];
            self.ends.push((left, right));
        }
    }

    fn into_graph(self) -> (Graph, Sides) {
        let graph = graph(self.is_right.len() as u32, &self.ends);
        let sides = Sides::new(&graph, self.is_right).unwrap();
        (graph, sides)
    }
}

fn traps(depths: &[u32]) -> Traps {
    let mut traps = Traps::default();
    for &depth in depths {
        traps.add(depth);
    }
    traps
}

/// Two to six traps of depths up to twelve, joined by up to five cross edges.
fn crossed_traps(salt: u64) -> (Graph, Sides) {
    let count = 2 + scrambled(salt, 0) % 5;
    let depths: Vec<u32> = (1..=count)
        .map(|index| 1 + (scrambled(salt, index as usize) % 12) as u32)
        .collect();
    let mut crossed = traps(&depths);
    crossed.add_cross_edges((scrambled(salt, 7) % 6) as usize, salt);
    crossed.into_graph()
}

/// A simple bipartite graph with at most [`MAX_EDGES`] edges.
fn simple_bipartite() -> impl Strategy<Value = RandomBipartite> {
    (0_u32..8, 0_u32..8, 0_u32..=MAX_EDGES as u32, any::<u64>())
        .prop_map(|(left, right, edges, seed)| random_bipartite(left, right, edges.min(left * right), seed).unwrap())
}

// The matching checker.

#[test]
fn a_matching_costs_its_size() {
    let path = path(4);
    let instance = Instance::new(&path);

    assert_eq!(instance.recompute_cost(&edges(&[])), Ok(0));
    assert_eq!(instance.recompute_cost(&edges(&[1])), Ok(1));
    assert_eq!(instance.recompute_cost(&edges(&[2, 0])), Ok(2));
}

#[test]
fn the_cost_check_does_not_prove_a_matching_maximum() {
    let path = path(4);

    assert_eq!(Instance::new(&path).recompute_cost(&edges(&[1])), Ok(1));
}

#[test]
fn a_claim_that_is_not_a_matching_is_refused() {
    let loops = graph(2, &[(0, 1), (1, 1)]);
    let parallel = graph(2, &[(0, 1), (1, 0)]);
    let cases = [
        (&loops, vec![2], Violation::UnknownEdge { edge: EdgeId::new(2) }),
        (&loops, vec![1], Violation::SelfLoop { edge: EdgeId::new(1) }),
        (&loops, vec![0, 0], Violation::SharedNode { node: NodeId::new(0) }),
        (&parallel, vec![0, 1], Violation::SharedNode { node: NodeId::new(1) }),
    ];

    for (graph, claim, violation) in cases {
        assert_eq!(matching_violation(graph, &claim), violation, "{claim:?}");
    }
    let path = path(3);
    assert_eq!(
        matching_violation(&path, &[0, 1]),
        Violation::SharedNode { node: NodeId::new(1) }
    );
}

#[test]
fn a_wrong_size_is_a_wrong_cost() {
    let path = path(4);
    let claimed = Solution::new(edges(&[0, 2]), 3).unwrap();

    assert_eq!(
        Instance::new(&path).check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 3,
            recomputed: 2
        })
    );
}

// The cover checker.

#[test]
fn a_cover_of_the_right_size_proves_a_matching_maximum() {
    let path = path(4);

    assert_eq!(
        Instance::new(&path).check_cover(&edges(&[0, 2]), &nodes(&[1, 2])),
        Ok(())
    );
}

#[test]
fn a_self_loop_needs_no_covering() {
    let graph = graph(3, &[(0, 1), (2, 2)]);

    assert_eq!(Instance::new(&graph).check_cover(&edges(&[0]), &nodes(&[0])), Ok(()));
}

#[test]
fn a_cover_is_checked_after_its_matching() {
    let path = path(3);

    assert_eq!(
        cover_violation(&path, &[0, 1], &[1]),
        Violation::SharedNode { node: NodeId::new(1) }
    );
}

#[test]
fn a_cover_that_proves_nothing_is_refused() {
    let path = path(4);
    let cases: [(&[u32], &[u32], Violation); 5] = [
        (&[0, 2], &[1, 9], Violation::UnknownNode { node: NodeId::new(9) }),
        (&[0, 2], &[1], Violation::UncoveredEdge { edge: EdgeId::new(2) }),
        (&[0, 2], &[0, 3], Violation::UncoveredEdge { edge: EdgeId::new(1) }),
        (&[1], &[1, 2], Violation::CoverSize { cover: 2, matching: 1 }),
        (&[0], &[0, 2], Violation::CoverSize { cover: 2, matching: 1 }),
    ];

    for (claim, cover, violation) in cases {
        assert_eq!(cover_violation(&path, claim, cover), violation, "{claim:?} {cover:?}");
    }
}

#[test]
fn a_cover_may_not_repeat_a_node() {
    let star = graph(3, &[(0, 1), (0, 2)]);

    assert_eq!(
        cover_violation(&star, &[0], &[0, 0]),
        Violation::RepeatedNode { node: NodeId::new(0) }
    );
}

#[test]
fn a_non_maximum_matching_has_no_passing_cover() {
    let path = path(4);
    let instance = Instance::new(&path);

    for cover in [[0_u32].as_slice(), &[1], &[2], &[3]] {
        assert!(instance.check_cover(&edges(&[1]), &nodes(cover)).is_err(), "{cover:?}");
    }
}

// The oracle.

#[test]
fn the_oracle_knows_small_graphs() {
    let cases = [
        (path(1), 0),
        (path(2), 1),
        (path(5), 2),
        (path(6), 3),
        (graph(3, &[(0, 1), (1, 2), (2, 0)]), 1),
        (complete_bipartite(3, 3), 3),
        (complete_bipartite(2, 4), 2),
        (graph(2, &[(0, 1), (0, 1), (1, 0)]), 1),
        (graph(2, &[(0, 0), (1, 1)]), 0),
        (graph(0, &[]), 0),
    ];

    for (graph, size) in &cases {
        assert_eq!(maximum_matching_size(graph), Ok(*size), "{graph:?}");
    }
}

#[test]
fn the_oracle_reaches_its_limit_and_refuses_beyond_it() {
    let at_limit = graph(2, &[(0, 1); MAX_EDGES]);
    assert_eq!(maximum_matching_size(&at_limit), Ok(1));

    let beyond = graph(2, &[(0, 1); MAX_EDGES + 1]);
    assert_eq!(
        maximum_matching_size(&beyond),
        Err(BruteForceError::TooManyEdges { edges: MAX_EDGES + 1 })
    );
}

#[test]
fn self_loops_do_not_count_towards_the_oracle_limit() {
    let mut ends = vec![(0, 1); MAX_EDGES];
    ends.push((2, 2));

    assert_eq!(maximum_matching_size(&graph(3, &ends)), Ok(1));
}

#[test]
fn disjoint_edges_at_the_limit_use_every_node_bit() {
    let ends: Vec<(u32, u32)> = (0..MAX_EDGES as u32).map(|edge| (2 * edge, 2 * edge + 1)).collect();

    assert_eq!(
        maximum_matching_size(&graph(2 * MAX_EDGES as u32, &ends)),
        Ok(MAX_EDGES as u32)
    );
}

// Matchings.

#[test]
fn the_empty_graph_has_an_empty_matching() {
    let empty = graph(0, &[]);
    let matching = maximum_bipartite_matching(&empty, &Sides::new(&empty, vec![]).unwrap()).unwrap();

    assert_eq!(
        matching,
        BipartiteMatching {
            mates: vec![],
            edges: vec![],
            cover: vec![],
        }
    );
}

#[test]
fn isolated_nodes_stay_free_and_out_of_the_cover() {
    let graph = graph(4, &[(1, 2)]);
    let matching = matching_of(&graph);

    assert_eq!(matching.edges, edges(&[0]));
    assert_eq!(matching.cover.len(), 1);
    assert!(matching.mates[0].is_none() && matching.mates[3].is_none());
    assert_proven_maximum(&graph, &matching);
}

#[test]
fn a_self_loop_is_never_matched() {
    let graph = graph(3, &[(0, 0), (0, 1), (1, 1), (2, 2)]);
    let matching = matching_of(&graph);

    assert_eq!(matching.edges, edges(&[1]));
    assert_proven_maximum(&graph, &matching);
}

#[test]
fn exactly_one_parallel_edge_is_matched() {
    let graph = graph(2, &[(0, 1), (1, 0), (0, 1)]);
    let matching = matching_of(&graph);

    assert_eq!(matching.edges.len(), 1);
    assert_proven_maximum(&graph, &matching);
}

#[test]
fn a_disconnected_graph_is_matched_per_component() {
    let graph = graph(7, &[(0, 1), (2, 3), (3, 4), (5, 6)]);
    let matching = matching_of(&graph);

    assert_eq!(matching.edges.len(), 3);
    assert_proven_maximum(&graph, &matching);
}

#[test]
fn a_cover_is_as_large_as_the_matching_on_a_complete_bipartite_graph() {
    let graph = complete_bipartite(3, 5);
    let matching = matching_of(&graph);

    assert_eq!(matching.edges.len(), 3);
    assert_eq!(matching.cover.len(), 3);
    assert_proven_maximum(&graph, &matching);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn hopcroft_karp_agrees_with_the_oracle_on_simple_graphs(generated in simple_bipartite()) {
        let RandomBipartite { graph, sides } = generated;
        let matching = maximum_bipartite_matching(&graph, &sides).unwrap();

        prop_assert_eq!(matching.edges.len() as u32, maximum_matching_size(&graph).unwrap());
        assert_proven_maximum(&graph, &matching);
    }

    #[test]
    fn hopcroft_karp_agrees_with_the_oracle_on_multigraphs((graph, is_right) in multigraph()) {
        let sides = Sides::new(&graph, is_right).unwrap();
        let matching = maximum_bipartite_matching(&graph, &sides).unwrap();

        prop_assert_eq!(matching.edges.len() as u32, maximum_matching_size(&graph).unwrap());
        assert_proven_maximum(&graph, &matching);
    }

    #[test]
    fn edmonds_agrees_with_hopcroft_karp_on_multigraphs((graph, is_right) in multigraph()) {
        let sides = Sides::new(&graph, is_right).unwrap();
        assert_edmonds_agrees_with_hopcroft_karp(&graph, &sides);
    }

    #[test]
    fn permuting_the_edges_keeps_the_size((graph, is_right) in multigraph(), salt in any::<u64>()) {
        let sides = Sides::new(&graph, is_right).unwrap();
        assert_permuting_keeps_the_size(&graph, &sides, salt);
    }

    #[test]
    fn permuting_the_edges_of_traps_keeps_the_size(traps_salt in any::<u64>(), salt in any::<u64>()) {
        let (graph, sides) = crossed_traps(traps_salt);
        assert_permuting_keeps_the_size(&graph, &sides, salt);
    }
}

/// Asserts that Edmonds and Hopcroft-Karp find matchings of one size, and that Edmonds'
/// barrier proves its own.
fn assert_edmonds_agrees_with_hopcroft_karp(graph: &Graph, sides: &Sides) {
    let bipartite = maximum_bipartite_matching(graph, sides).unwrap();
    let general = maximum_matching(graph);
    assert_eq!(general.edges.len(), bipartite.edges.len());
    assert_eq!(
        Instance::new(graph).check_barrier(&general.edges, &general.barrier),
        Ok(())
    );
}

#[test]
fn edmonds_agrees_with_hopcroft_karp_on_crossed_traps() {
    for salt in 0..16 {
        let (graph, sides) = crossed_traps(salt);
        assert_edmonds_agrees_with_hopcroft_karp(&graph, &sides);
    }
}

fn assert_permuting_keeps_the_size(graph: &Graph, sides: &Sides, salt: u64) {
    let order = shuffled(graph.edge_count() as usize, salt);
    let (sources, targets): (Vec<u32>, Vec<u32>) = order
        .iter()
        .map(|&position| {
            let [first, second] = graph.edges()[position];
            (first.index() as u32, second.index() as u32)
        })
        .unzip();
    let permuted = Graph::from_edges(graph.node_count(), &sources, &targets).unwrap();
    let is_right = (0..graph.node_count())
        .map(|node| sides.is_right(NodeId::new(node)))
        .collect();
    let permuted_sides = Sides::new(&permuted, is_right).unwrap();

    let matching = maximum_bipartite_matching(graph, sides).unwrap();
    let permuted_matching = maximum_bipartite_matching(&permuted, &permuted_sides).unwrap();

    assert_eq!(matching.edges.len(), permuted_matching.edges.len());
    assert_proven_maximum(&permuted, &permuted_matching);
}

/// The start leaves little to do on small graphs, so this size and density reach the
/// search phases, and a cover proves the result where the oracle cannot go.
#[test]
fn covers_prove_large_results_that_needed_the_search() {
    let mut workspace = MatchingWorkspace::new();
    let mut total_phases = 0;

    for seed in 0..8 {
        let RandomBipartite { graph, sides } = random_bipartite(500, 500, 1500, seed).unwrap();
        workspace.maximum_bipartite(&graph, &sides).unwrap();
        let instance = Instance::new(&graph);

        assert_eq!(instance.check_cover(workspace.edges(), workspace.cover()), Ok(()));
        total_phases += workspace.phases();
    }
    assert!(total_phases > 0);
}

/// A plain greedy start leaves augmenting paths on most of these trees.
#[test]
fn the_start_is_exact_on_trees() {
    let mut workspace = MatchingWorkspace::new();

    for seed in 0..20 {
        let tree = random_tree(200, seed).unwrap();
        workspace.maximum_bipartite(&tree, &two_colour(&tree).unwrap()).unwrap();

        assert_eq!(workspace.phases(), 0, "{seed}");
        assert_eq!(
            Instance::new(&tree).check_cover(workspace.edges(), workspace.cover()),
            Ok(())
        );
    }
}

#[test]
fn the_search_repairs_a_trap_of_any_depth() {
    let mut workspace = MatchingWorkspace::new();

    for depth in 1..30 {
        let (graph, sides) = traps(&[depth]).into_graph();
        workspace.maximum_bipartite(&graph, &sides).unwrap();

        assert_eq!(workspace.phases(), 1, "{depth}");
        assert_eq!(2 * workspace.edges().len() as u32, graph.node_count(), "{depth}");
        assert_eq!(
            Instance::new(&graph).check_cover(workspace.edges(), workspace.cover()),
            Ok(())
        );
    }
}

/// The layers of a phase stop at the shallowest trap, so only the Duff-Wiberg pass
/// reaches the others. Without it, this takes a phase per depth.
#[test]
fn the_duff_wiberg_pass_repairs_deeper_traps_in_the_same_phase() {
    let (graph, sides) = traps(&[1, 2, 3, 4, 5, 6, 7, 8]).into_graph();
    let mut workspace = MatchingWorkspace::new();

    workspace.maximum_bipartite(&graph, &sides).unwrap();

    assert_eq!(workspace.phases(), 1);
    assert_eq!(2 * workspace.edges().len() as u32, graph.node_count());
}

#[test]
fn crossed_traps_take_several_phases_and_stay_proven() {
    let mut workspace = MatchingWorkspace::new();
    let mut most_phases = 0;

    for salt in 0..200 {
        let (graph, sides) = crossed_traps(salt);
        workspace.maximum_bipartite(&graph, &sides).unwrap();

        let matching = result_of(&workspace);
        assert_proven_maximum(&graph, &matching);
        most_phases = most_phases.max(workspace.phases());
    }
    assert!(most_phases >= 2);
}

// The workspace.

fn result_of(workspace: &MatchingWorkspace) -> BipartiteMatching {
    BipartiteMatching {
        mates: workspace.mates().to_vec(),
        edges: workspace.edges().to_vec(),
        cover: workspace.cover().to_vec(),
    }
}

#[test]
fn a_new_workspace_has_an_empty_result() {
    let workspace = MatchingWorkspace::new();

    assert!(workspace.mates().is_empty());
    assert!(workspace.edges().is_empty());
    assert!(workspace.cover().is_empty());
    assert_eq!(workspace.phases(), 0);
}

#[test]
fn a_reused_workspace_equals_a_fresh_one() {
    let mut workspace = MatchingWorkspace::new();

    for (left, right, edges) in [(40, 40, 110), (6, 3, 10), (70, 20, 150), (0, 0, 0), (40, 40, 90)] {
        let RandomBipartite { graph, sides } = random_bipartite(left, right, edges, 7).unwrap();
        workspace.maximum_bipartite(&graph, &sides).unwrap();

        assert_eq!(
            result_of(&workspace),
            maximum_bipartite_matching(&graph, &sides).unwrap()
        );
    }
}

#[test]
fn repeating_a_solve_repeats_its_result() {
    let RandomBipartite { graph, sides } = random_bipartite(60, 60, 150, 3).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&graph, &sides).unwrap();
    let first = result_of(&workspace);
    let phases = workspace.phases();

    workspace.maximum_bipartite(&graph, &sides).unwrap();

    assert_eq!(result_of(&workspace), first);
    assert_eq!(workspace.phases(), phases);
}

#[test]
fn sides_that_do_not_fit_leave_the_previous_result() {
    let path = path(4);
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&path, &two_colour(&path).unwrap()).unwrap();
    let first = result_of(&workspace);

    let too_few = graph(2, &[(0, 1)]);
    let sides_of_too_few = two_colour(&too_few).unwrap();
    assert_eq!(
        workspace.maximum_bipartite(&path, &sides_of_too_few),
        Err(SidesError::NodeCount { nodes: 4, flags: 2 })
    );
    assert_eq!(result_of(&workspace), first);

    let other = graph(4, &[(0, 2)]);
    let sides_of_other = Sides::new(&other, vec![false, false, true, true]).unwrap();
    assert_eq!(
        workspace.maximum_bipartite(&path, &sides_of_other),
        Err(SidesError::EdgeInsideSide { edge: EdgeId::new(0) })
    );
    assert_eq!(result_of(&workspace), first);
}

#[test]
fn replacing_a_split_checks_it_as_new_does() {
    let path = path(3);
    let mut sides = Sides::new(&path, vec![false, true, false]).unwrap();

    assert_eq!(
        sides.replace(&path, &[false, false, true]),
        Err(SidesError::EdgeInsideSide { edge: EdgeId::new(0) })
    );
    assert_eq!(
        sides.replace(&path, &[false, true]),
        Err(SidesError::NodeCount { nodes: 3, flags: 2 })
    );
    assert_eq!(sides.replace(&path, &[true, false, true]), Ok(()));
    assert!(sides.is_right(NodeId::new(0)) && !sides.is_right(NodeId::new(1)));
    assert_eq!(
        maximum_bipartite_matching(&path, &sides).map(|found| found.edges.len()),
        Ok(1)
    );
}

#[test]
fn the_free_function_reports_sides_that_do_not_fit() {
    let path = path(3);
    let other = graph(3, &[(0, 2)]);
    let sides = Sides::new(&other, vec![false, false, true]).unwrap();

    assert_eq!(
        maximum_bipartite_matching(&path, &sides),
        Err(SidesError::EdgeInsideSide { edge: EdgeId::new(0) })
    );
}

// Views.

/// Node and edge masks over a graph, which start by showing all of it.
struct Masks {
    nodes: Mask,
    edges: Mask,
}

impl Masks {
    fn over(graph: &Graph) -> Self {
        Self {
            nodes: Mask::showing_all(graph.node_count()),
            edges: Mask::showing_all(graph.edge_count()),
        }
    }

    fn view(&self) -> View<'_> {
        View {
            nodes: Some(&self.nodes),
            edges: Some(&self.edges),
        }
    }

    /// Hides or shows one node or edge, which `salt` chooses.
    fn flip(&mut self, salt: u64) {
        let mask = if salt.is_multiple_of(4) {
            &mut self.nodes
        } else {
            &mut self.edges
        };
        if mask.is_empty() {
            return;
        }
        let index = (scrambled(salt, 0) % u64::from(mask.len())) as usize;
        if mask.shows(index) {
            mask.hide(index);
        } else {
            mask.show(index);
        }
    }

    /// Returns the visible part of `graph`, as a graph with the same node ids.
    fn visible_part(&self, graph: &Graph) -> Graph {
        let is_visible = |(edge, [first, second]): &(usize, &[NodeId; 2])| {
            self.edges.shows(*edge) && self.nodes.shows(first.index()) && self.nodes.shows(second.index())
        };
        let (sources, targets): (Vec<u32>, Vec<u32>) = graph
            .edges()
            .iter()
            .enumerate()
            .filter(|edge| is_visible(edge))
            .map(|(_, [first, second])| (first.index() as u32, second.index() as u32))
            .unzip();
        Graph::from_edges(graph.node_count(), &sources, &targets).unwrap()
    }
}

fn edges_hidden(graph: &Graph, hidden: &[u32]) -> Mask {
    let mut mask = Mask::showing_all(graph.edge_count());
    for &edge in hidden {
        mask.hide(edge as usize);
    }
    mask
}

fn showing_edges(mask: &Mask) -> View<'_> {
    View {
        nodes: None,
        edges: Some(mask),
    }
}

/// Asserts that the workspace holds a matching of `view` that its cover proves
/// maximum, and that hidden nodes are free.
fn assert_proven_maximum_in(graph: &Graph, masks: &Masks, workspace: &MatchingWorkspace) {
    let instance = Instance::in_view(graph, masks.view()).unwrap();
    assert_eq!(instance.check_cover(workspace.edges(), workspace.cover()), Ok(()));
    assert_mates_agree_with_edges(graph, &result_of(workspace));
    for (node, mate) in workspace.mates().iter().enumerate() {
        assert!(masks.nodes.shows(node) || mate.is_none());
    }
}

/// Repairs after each flip, and asserts that the result matches a solve from scratch
/// on the same view. Returns the sizes it saw.
fn assert_repairs_match_fresh_solves(graph: &Graph, sides: &Sides, flips: &[u64]) -> Vec<usize> {
    let mut masks = Masks::over(graph);
    let mut workspace = MatchingWorkspace::new();
    let mut fresh = MatchingWorkspace::new();
    workspace.maximum_bipartite(graph, sides).unwrap();

    let mut sizes = Vec::new();
    for &flip in flips {
        masks.flip(flip);
        workspace.repair(graph, sides, masks.view()).unwrap();
        fresh.maximum_bipartite_in(graph, sides, masks.view()).unwrap();

        assert_eq!(workspace.edges().len(), fresh.edges().len());
        assert_proven_maximum_in(graph, &masks, &workspace);
        assert_proven_maximum_in(graph, &masks, &fresh);
        sizes.push(workspace.edges().len());
    }
    sizes
}

#[test]
fn a_solve_does_not_match_a_hidden_edge() {
    let path = path(4);
    let sides = two_colour(&path).unwrap();
    let hidden = edges_hidden(&path, &[0]);
    let mut workspace = MatchingWorkspace::new();

    workspace
        .maximum_bipartite_in(&path, &sides, showing_edges(&hidden))
        .unwrap();

    assert_eq!(workspace.edges().len(), 1);
    assert_ne!(workspace.edges(), edges(&[0]));
    assert!(workspace.mates()[0].is_none());
}

#[test]
fn a_solve_ignores_a_hidden_node_and_its_edges() {
    let path = path(4);
    let sides = two_colour(&path).unwrap();
    let mut masks = Masks::over(&path);
    masks.nodes.hide(1);
    let mut workspace = MatchingWorkspace::new();

    workspace.maximum_bipartite_in(&path, &sides, masks.view()).unwrap();

    assert_eq!(workspace.edges(), edges(&[2]));
    assert_proven_maximum_in(&path, &masks, &workspace);
}

#[test]
fn a_solve_works_around_hidden_nodes_in_a_trap() {
    let (graph, sides) = traps(&[3]).into_graph();
    let mut masks = Masks::over(&graph);
    masks.nodes.hide(0);
    masks.nodes.hide(3);
    let mut workspace = MatchingWorkspace::new();

    workspace.maximum_bipartite_in(&graph, &sides, masks.view()).unwrap();

    assert_proven_maximum_in(&graph, &masks, &workspace);
}

#[test]
fn hiding_every_node_leaves_an_empty_matching() {
    let graph = complete_bipartite(3, 3);
    let sides = two_colour(&graph).unwrap();
    let mut masks = Masks::over(&graph);
    (0..6).for_each(|node| masks.nodes.hide(node));
    let mut workspace = MatchingWorkspace::new();

    workspace.maximum_bipartite_in(&graph, &sides, masks.view()).unwrap();

    assert!(workspace.edges().is_empty() && workspace.cover().is_empty());
}

#[test]
fn a_view_can_be_bipartite_when_its_graph_is_not() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    let is_right = vec![false, true, false];
    let hidden = edges_hidden(&triangle, &[2]);
    assert_eq!(
        Sides::new(&triangle, is_right.clone()),
        Err(SidesError::EdgeInsideSide { edge: EdgeId::new(2) })
    );

    let sides = Sides::in_view(&triangle, showing_edges(&hidden), is_right).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace
        .maximum_bipartite_in(&triangle, &sides, showing_edges(&hidden))
        .unwrap();

    assert_eq!(workspace.edges().len(), 1);
    assert_eq!(
        workspace.repair(&triangle, &sides, View::ALL),
        Err(SidesError::EdgeInsideSide { edge: EdgeId::new(2) })
    );
}

#[test]
fn a_mask_of_the_wrong_size_is_refused_and_leaves_the_previous_result() {
    let path = path(4);
    let sides = two_colour(&path).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&path, &sides).unwrap();
    let first = result_of(&workspace);

    let mask = Mask::showing_all(9);
    let by_nodes = View {
        nodes: Some(&mask),
        edges: None,
    };
    let node_error = ViewError::NodeCount { nodes: 4, flags: 9 };
    let edge_error = ViewError::EdgeCount { edges: 3, flags: 9 };

    assert_eq!(
        workspace.maximum_bipartite_in(&path, &sides, by_nodes),
        Err(SidesError::View(node_error))
    );
    assert_eq!(
        workspace.repair(&path, &sides, showing_edges(&mask)),
        Err(SidesError::View(edge_error))
    );
    assert_eq!(result_of(&workspace), first);
    assert_eq!(Instance::in_view(&path, by_nodes).unwrap_err(), node_error);
}

#[test]
fn a_view_changes_what_the_checkers_accept() {
    let path = path(4);
    let hidden = edges_hidden(&path, &[1]);
    let instance = Instance::in_view(&path, showing_edges(&hidden)).unwrap();

    assert_eq!(
        instance.recompute_cost(&edges(&[1])),
        Err(Violation::HiddenEdge { edge: EdgeId::new(1) })
    );
    assert_eq!(instance.check_cover(&edges(&[0, 2]), &nodes(&[0, 3])), Ok(()));
    assert_eq!(
        Instance::new(&path).check_cover(&edges(&[0, 2]), &nodes(&[0, 3])),
        Err(Violation::UncoveredEdge { edge: EdgeId::new(1) })
    );
}

#[test]
fn a_hidden_end_hides_an_edge_from_the_checkers() {
    let path = path(3);
    let mut masks = Masks::over(&path);
    masks.nodes.hide(0);
    let instance = Instance::in_view(&path, masks.view()).unwrap();

    assert_eq!(
        instance.recompute_cost(&edges(&[0])),
        Err(Violation::HiddenEdge { edge: EdgeId::new(0) })
    );
    assert_eq!(instance.check_cover(&edges(&[1]), &nodes(&[1])), Ok(()));
}

// Repair.

#[test]
fn repair_restores_a_maximum_matching_around_a_hidden_matched_edge() {
    let cycle = graph(4, &[(0, 1), (1, 2), (2, 3), (3, 0)]);
    let sides = two_colour(&cycle).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&cycle, &sides).unwrap();

    let matched = workspace.edges()[0];
    let hidden = edges_hidden(&cycle, &[matched.index() as u32]);
    workspace.repair(&cycle, &sides, showing_edges(&hidden)).unwrap();

    assert_eq!(workspace.edges().len(), 2);
    assert!(!workspace.edges().contains(&matched));
    assert_eq!(workspace.phases(), 1);
}

#[test]
fn repair_with_nothing_lost_searches_nothing_and_changes_nothing() {
    let (graph, sides) = crossed_traps(3);
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&graph, &sides).unwrap();
    let first = result_of(&workspace);

    workspace.repair(&graph, &sides, View::ALL).unwrap();

    assert_eq!(result_of(&workspace), first);
    assert_eq!(workspace.searches(), 0);
}

#[test]
fn repair_after_one_hidden_matched_edge_searches_less_than_a_fresh_solve() {
    let (graph, sides) = traps(&[1, 2, 3, 4, 5, 6, 7, 8]).into_graph();
    let mut repaired = MatchingWorkspace::new();
    repaired.maximum_bipartite(&graph, &sides).unwrap();

    let hidden = edges_hidden(&graph, &[repaired.edges()[0].index() as u32]);
    let view = showing_edges(&hidden);
    repaired.repair(&graph, &sides, view).unwrap();
    let mut fresh = MatchingWorkspace::new();
    fresh.maximum_bipartite_in(&graph, &sides, view).unwrap();

    assert_eq!(repaired.edges().len(), fresh.edges().len());
    assert!(repaired.searches() >= 1, "the repair had nothing to do");
    assert!(
        repaired.searches() < fresh.searches(),
        "{} against {}",
        repaired.searches(),
        fresh.searches()
    );
}

#[test]
fn repair_recovers_what_a_view_gives_back() {
    let (graph, sides) = traps(&[2, 5]).into_graph();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&graph, &sides).unwrap();
    let perfect = workspace.edges().len();

    let mut masks = Masks::over(&graph);
    masks.nodes.hide(0);
    workspace.repair(&graph, &sides, masks.view()).unwrap();
    assert!(workspace.edges().len() < perfect);

    workspace.repair(&graph, &sides, View::ALL).unwrap();
    assert_eq!(workspace.edges().len(), perfect);
}

#[test]
fn repair_from_an_empty_workspace_solves_the_graph() {
    let (graph, sides) = crossed_traps(11);
    let mut workspace = MatchingWorkspace::new();

    workspace.repair(&graph, &sides, View::ALL).unwrap();

    assert_proven_maximum(&graph, &result_of(&workspace));
}

#[test]
fn a_seed_from_a_graph_with_more_edges_is_dropped() {
    let (large, large_sides) = traps(&[2]).into_graph();
    let small = graph(large.node_count(), &[(0, 3)]);
    let sides = two_colour(&small).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&large, &large_sides).unwrap();

    workspace.repair(&small, &sides, View::ALL).unwrap();

    assert_proven_maximum(&small, &result_of(&workspace));
}

#[test]
fn repair_stays_maximum_on_crossed_traps_under_a_long_mask_sequence() {
    let mut sizes_changed = false;
    for salt in 0..20 {
        let (graph, sides) = crossed_traps(salt);
        let flips: Vec<u64> = (0..60).map(|step| scrambled(salt, step)).collect();

        let sizes = assert_repairs_match_fresh_solves(&graph, &sides, &flips);

        sizes_changed |= sizes.windows(2).any(|pair| pair[0] != pair[1]);
    }
    assert!(sizes_changed);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_masked_solve_agrees_with_the_oracle(
        (graph, is_right) in multigraph(),
        flips in vec(any::<u64>(), 0..12),
    ) {
        let sides = Sides::new(&graph, is_right).unwrap();
        let mut masks = Masks::over(&graph);
        flips.iter().for_each(|&flip| masks.flip(flip));
        let mut workspace = MatchingWorkspace::new();

        workspace.maximum_bipartite_in(&graph, &sides, masks.view()).unwrap();

        let oracle = maximum_matching_size(&masks.visible_part(&graph)).unwrap();
        prop_assert_eq!(workspace.edges().len() as u32, oracle);
        assert_proven_maximum_in(&graph, &masks, &workspace);
    }

    #[test]
    fn repair_equals_a_fresh_solve_on_multigraphs(
        (graph, is_right) in multigraph(),
        flips in vec(any::<u64>(), 1..20),
    ) {
        let sides = Sides::new(&graph, is_right).unwrap();
        assert_repairs_match_fresh_solves(&graph, &sides, &flips);
    }

    #[test]
    fn repair_equals_a_fresh_solve_on_traps(salt in any::<u64>(), flips in vec(any::<u64>(), 1..20)) {
        let (graph, sides) = crossed_traps(salt);
        assert_repairs_match_fresh_solves(&graph, &sides, &flips);
    }

    /// Seeding from any other graph changes nothing but the speed.
    #[test]
    fn a_stale_seed_never_costs_correctness(
        (seed_graph, seed_is_right) in multigraph(),
        (graph, is_right) in multigraph(),
    ) {
        let seed_sides = Sides::new(&seed_graph, seed_is_right).unwrap();
        let sides = Sides::new(&graph, is_right).unwrap();
        let mut workspace = MatchingWorkspace::new();
        workspace.maximum_bipartite(&seed_graph, &seed_sides).unwrap();

        workspace.repair(&graph, &sides, View::ALL).unwrap();

        prop_assert_eq!(workspace.edges().len() as u32, maximum_matching_size(&graph).unwrap());
        assert_proven_maximum(&graph, &result_of(&workspace));
    }
}

// Hall sets.

/// Counts the distinct nodes that the visible part of `graph` joins to `set`, other
/// than through a self-loop.
fn visible_neighbour_count(graph: &Graph, masks: &Masks, set: &[NodeId]) -> usize {
    let visible = masks.visible_part(graph);
    let mut is_neighbour = vec![false; graph.node_count() as usize];
    for &member in set {
        for &neighbour in visible.neighbours(member) {
            is_neighbour[neighbour.index()] |= neighbour != member;
        }
    }
    is_neighbour.iter().filter(|&&flag| flag).count()
}

/// Asserts that every free visible node of the workspace's matching yields a Hall set
/// that the checker accepts, with exactly one neighbour fewer than members.
fn assert_free_nodes_yield_hall_sets(graph: &Graph, masks: &Masks, workspace: &mut MatchingWorkspace) {
    let instance = Instance::in_view(graph, masks.view()).unwrap();
    for node in (0..graph.node_count()).map(NodeId::new) {
        if workspace.mates()[node.index()].is_some() || !masks.nodes.shows(node.index()) {
            continue;
        }
        let set = workspace.hall_set(graph, masks.view(), node).unwrap();

        assert_eq!(set[0], node);
        assert_eq!(instance.check_hall_set(set), Ok(()));
        assert_eq!(visible_neighbour_count(graph, masks, set), set.len() - 1);
    }
}

#[test]
fn a_set_with_fewer_neighbours_than_members_is_a_hall_set() {
    // Left nodes 0, 1 and 2 reach only right nodes 3 and 4, and node 5 has a self-loop.
    let crowded = graph(6, &[(0, 3), (1, 3), (1, 4), (2, 4), (5, 5)]);
    let instance = Instance::new(&crowded);

    assert_eq!(instance.check_hall_set(&nodes(&[0, 1, 2])), Ok(()));
    assert_eq!(instance.check_hall_set(&nodes(&[5])), Ok(()));
    assert_eq!(
        instance.check_hall_set(&nodes(&[0, 1])),
        Err(Violation::EnoughNeighbours {
            neighbours: 2,
            nodes: 2
        })
    );
    assert_eq!(
        instance.check_hall_set(&[]),
        Err(Violation::EnoughNeighbours {
            neighbours: 0,
            nodes: 0
        })
    );
    assert_eq!(
        instance.check_hall_set(&nodes(&[0, 1, 1])),
        Err(Violation::RepeatedNode { node: NodeId::new(1) })
    );
    assert_eq!(
        instance.check_hall_set(&nodes(&[0, 6])),
        Err(Violation::UnknownNode { node: NodeId::new(6) })
    );
}

#[test]
fn a_view_changes_which_hall_sets_the_checker_accepts() {
    let crowded = graph(5, &[(0, 3), (1, 3), (1, 4), (0, 4), (2, 4)]);
    let mut masks = Masks::over(&crowded);
    masks.edges.hide(3);
    let in_view = Instance::in_view(&crowded, masks.view()).unwrap();

    assert_eq!(
        in_view.check_hall_set(&nodes(&[0, 1])),
        Err(Violation::EnoughNeighbours {
            neighbours: 2,
            nodes: 2
        })
    );
    masks.nodes.hide(3);
    let in_view = Instance::in_view(&crowded, masks.view()).unwrap();
    assert_eq!(in_view.check_hall_set(&nodes(&[0, 1])), Ok(()));
    assert_eq!(
        in_view.check_hall_set(&nodes(&[1, 3])),
        Err(Violation::HiddenNode { node: NodeId::new(3) })
    );
    assert_eq!(
        Instance::new(&crowded).check_hall_set(&nodes(&[0, 1])),
        Err(Violation::EnoughNeighbours {
            neighbours: 2,
            nodes: 2
        })
    );
}

#[test]
fn a_hall_set_starts_only_from_a_visible_free_node() {
    let star = graph(4, &[(0, 3), (1, 3), (2, 3)]);
    let sides = two_colour(&star).unwrap();
    let mut masks = Masks::over(&star);
    masks.nodes.hide(2);
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite_in(&star, &sides, masks.view()).unwrap();
    // Nodes 0 and 1 compete for the centre, and either may win.
    let matched = star.head(workspace.mates()[3].unwrap());
    let free = NodeId::new(1 - matched.index() as u32);

    assert_eq!(
        workspace.hall_set(&star, masks.view(), matched),
        Err(HallSetError::MatchedNode { node: matched })
    );
    assert_eq!(
        workspace.hall_set(&star, masks.view(), NodeId::new(3)),
        Err(HallSetError::MatchedNode { node: NodeId::new(3) })
    );
    assert_eq!(
        workspace.hall_set(&star, masks.view(), NodeId::new(2)),
        Err(HallSetError::HiddenNode { node: NodeId::new(2) })
    );
    assert_eq!(
        workspace.hall_set(&star, masks.view(), NodeId::new(4)),
        Err(HallSetError::UnknownNode { node: NodeId::new(4) })
    );
    assert_eq!(workspace.hall_set(&star, masks.view(), free), Ok(&[free, matched][..]));
}

#[test]
fn a_hall_set_from_a_stale_view_reports_the_augmenting_path() {
    let path = path(3);
    let sides = two_colour(&path).unwrap();
    let hidden = edges_hidden(&path, &[0, 1]);
    let mut workspace = MatchingWorkspace::new();
    workspace
        .maximum_bipartite_in(&path, &sides, showing_edges(&hidden))
        .unwrap();

    assert_eq!(
        workspace.hall_set(&path, View::ALL, NodeId::new(0)),
        Err(HallSetError::NotMaximum { node: NodeId::new(0) })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn every_free_node_yields_a_hall_set_after_a_solve_and_a_repair(
        (graph, is_right) in multigraph(),
        flips in vec(any::<u64>(), 0..12),
        repair_flips in vec(any::<u64>(), 1..6),
    ) {
        let sides = Sides::new(&graph, is_right).unwrap();
        let mut masks = Masks::over(&graph);
        flips.iter().for_each(|&flip| masks.flip(flip));
        let mut workspace = MatchingWorkspace::new();

        workspace.maximum_bipartite_in(&graph, &sides, masks.view()).unwrap();
        assert_free_nodes_yield_hall_sets(&graph, &masks, &mut workspace);

        repair_flips.iter().for_each(|&flip| masks.flip(flip));
        workspace.repair(&graph, &sides, masks.view()).unwrap();
        assert_free_nodes_yield_hall_sets(&graph, &masks, &mut workspace);
    }
}
