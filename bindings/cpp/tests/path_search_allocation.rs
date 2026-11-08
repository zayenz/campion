//! Shows that a warm Dijkstra workspace and a warm hierarchy query workspace allocate
//! nothing, refusals included, and that one hierarchy serves many queries. This binary
//! installs the counting allocator, so it holds only what needs it.

use campion_ffi::graph::ffi::{Digraph, Graph};
use campion_ffi::path_search::ffi::{ContractionHierarchy, Int64DijkstraWorkspace, QueryStatus, QueryWorkspace};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// A digraph of a grid of `side` × `side` nodes, with an arc each way between
/// neighbours, and a weight per arc that varies with its position.
struct Grid {
    graph: Box<Digraph>,
    weights: Vec<i64>,
}

fn grid(side: u32) -> Grid {
    let mut sources = Vec::new();
    let mut targets = Vec::new();
    for row in 0..side {
        for column in 0..side {
            let node = row * side + column;
            for neighbour in [
                (column + 1 < side).then_some(node + 1),
                (row + 1 < side).then_some(node + side),
            ]
            .into_iter()
            .flatten()
            {
                sources.extend([node, neighbour]);
                targets.extend([neighbour, node]);
            }
        }
    }
    let weights = (0..sources.len() as i64).map(|arc| 1 + arc * 37 % 101).collect();
    let Ok(graph) = Digraph::create(side * side, &sources, &targets) else {
        panic!("a grid is a digraph");
    };
    Grid { graph, weights }
}

#[test]
fn a_warm_dijkstra_workspace_allocates_nothing_across_refusals() {
    let large = grid(30);
    let small = grid(5);
    let Ok(undirected) = Graph::create(3, &[0, 1], &[1, 2]) else {
        panic!("a path is a graph");
    };
    let mut workspace = Int64DijkstraWorkspace::create();
    assert!(
        workspace
            .shortest_paths_directed(&large.graph, &large.weights, 0)
            .is_ok()
    );

    let negative = vec![-1; large.weights.len()];
    let allocations = allocations_in(|| {
        for _ in 0..3 {
            assert!(workspace.shortest_paths_directed(&large.graph, &negative, 0).is_err());
            assert!(
                workspace
                    .shortest_paths_directed(&large.graph, &large.weights, 900)
                    .is_err()
            );
            assert!(
                workspace
                    .shortest_paths_directed(&small.graph, &small.weights, 3)
                    .is_ok()
            );
            assert!(workspace.shortest_paths_undirected(&undirected, &[4, 5], 0).is_ok());
            assert!(
                workspace
                    .shortest_paths_directed(&large.graph, &large.weights, 899)
                    .is_ok()
            );
        }
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.distances()[899], 0);
    assert_eq!(workspace.parents().len(), 900);
}

#[test]
fn a_hierarchy_built_once_answers_many_queries_without_allocating() {
    let large = grid(30);
    let small = grid(5);
    let Ok(hierarchy) = ContractionHierarchy::create(&large.graph, &large.weights) else {
        panic!("a grid of positive weights has a hierarchy");
    };
    let Ok(small_hierarchy) = ContractionHierarchy::create(&small.graph, &small.weights) else {
        panic!("a grid of positive weights has a hierarchy");
    };
    let mut workspace = QueryWorkspace::create();
    // An empty path, so only the reservation for every node keeps longer paths from
    // allocating.
    assert!(workspace.query(&hierarchy, 0, 0).is_ok());

    let mut longest_path = 0;
    let allocations = allocations_in(|| {
        for source in (0..900).step_by(37) {
            for target in (0..900).step_by(53) {
                assert!(matches!(
                    workspace.query(&hierarchy, source, target),
                    Ok(QueryStatus::Reached)
                ));
                longest_path = longest_path.max(workspace.path().len());
            }
        }
        assert!(workspace.query(&hierarchy, 0, 900).is_err());
        assert!(matches!(
            workspace.query(&small_hierarchy, 0, 24),
            Ok(QueryStatus::Reached)
        ));
    });

    assert_eq!(allocations, 0);
    assert!(longest_path > 30, "the longest path has {longest_path} edges");
    assert_eq!(workspace.path().len(), 8);
}
