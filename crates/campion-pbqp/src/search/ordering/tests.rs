use super::*;
use crate::model::Instance;
use crate::propagation::{Classes, Rules, Stop};
use crate::search::{Decision, Outcome, SearchState, Settings};

const INF: i64 = i64::MAX;

/// Hard propagation and both projections, so that no node is eliminated.
const NO_REDUCTIONS: Classes = Classes {
    reductions: None,
    ..Classes::SEARCH
};

fn node(index: usize) -> NodeId {
    NodeId::new(index)
}

fn build(unary: &[Vec<i64>], edges: &[(usize, usize, Vec<i64>)]) -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = unary
        .iter()
        .map(|costs| builder.add_node(costs.clone()).unwrap())
        .collect();
    for (first, second, costs) in edges {
        let matrix = builder.add_matrix(2, 2, costs.clone()).unwrap();
        builder.add_edge(nodes[*first], nodes[*second], matrix).unwrap();
    }
    builder.build().unwrap()
}

/// Two separate edges, between nodes 0 and 1 and between nodes 2 and 3, so
/// that every node starts with the same dom/wdeg.
fn two_pairs() -> Instance<i64> {
    let free = vec![0; 4];
    build(&vec![vec![0, 0]; 4], &[(0, 1, free.clone()), (2, 3, free)])
}

fn nodes(indices: &[usize]) -> impl Iterator<Item = NodeId> + '_ {
    indices.iter().map(|&index| node(index))
}

#[test]
fn a_blamed_failure_changes_a_later_choice_and_survives_undo() {
    // Node 2 must equal node 0 across edge 0 and differ from node 1 across
    // edge 1.
    let instance = build(
        &vec![vec![0, 0]; 3],
        &[(0, 2, vec![0, INF, INF, 0]), (1, 2, vec![INF, 0, 0, INF])],
    );
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    let mut order = WeightedDegree::default();
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let root = state.checkpoint().unwrap();
    assert_eq!(order.select(state.graph(), nodes(&[0, 1])), Some(node(0)));

    state
        .apply(Decision::Assign {
            node: node(0),
            option: 0,
        })
        .unwrap();
    state
        .apply(Decision::Assign {
            node: node(1),
            option: 0,
        })
        .unwrap();
    let Ok(Outcome::Failed { blamed }) = state.propagate(INF, Stop::AtFixpoint) else {
        panic!("the two assignments leave node 2 no option");
    };
    // Node 2 is not a candidate below, so last-conflict picks nothing.
    order.record_failure(state.graph(), Failure { node: node(2), blamed });
    state.undo_to(&root).unwrap();

    assert_eq!(blamed, Some(GraphEdge::new(1)));
    assert_eq!(order.select(state.graph(), nodes(&[0, 1])), Some(node(1)));
}

#[test]
fn dom_over_wdeg_prefers_fewer_options_per_weight_and_ranks_isolated_nodes_last() {
    // Node 0 has three options, and nodes 1 and 2 two; the three form a
    // triangle. Node 3 has two options and no edge.
    let mut builder = Instance::builder();
    let three = builder.add_node(vec![0_i64, 0, 0]).unwrap();
    let others: Vec<NodeId> = (0..3).map(|_| builder.add_node(vec![0, 0]).unwrap()).collect();
    let wide = builder.add_matrix(3, 2, vec![0; 6]).unwrap();
    let narrow = builder.add_matrix(2, 2, vec![0; 4]).unwrap();
    builder.add_edge(three, others[0], wide).unwrap();
    builder.add_edge(three, others[1], wide).unwrap();
    builder.add_edge(others[0], others[1], narrow).unwrap();
    let instance = builder.build().unwrap();
    let state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    let mut order = WeightedDegree::default();

    // 3/2 for node 0 against 2/2 for nodes 1 and 2, whose tie goes to the
    // lower id.
    assert_eq!(order.select(state.graph(), nodes(&[3, 0, 2, 1])), Some(node(1)));
    assert_eq!(order.select(state.graph(), nodes(&[3, 0])), Some(node(0)));
    assert_eq!(order.select(state.graph(), nodes(&[3])), Some(node(3)));
    assert_eq!(order.select(state.graph(), nodes(&[])), None);
}

#[test]
fn last_conflict_holds_while_its_node_is_a_candidate_and_is_then_forgotten() {
    let instance = two_pairs();
    let state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    let graph = state.graph();
    let mut order = WeightedDegree::default();
    let failure = Failure {
        node: node(3),
        blamed: None,
    };

    order.record_failure(graph, failure);

    assert_eq!(order.select(graph, nodes(&[0, 1, 2, 3])), Some(node(3)));
    assert_eq!(order.select(graph, nodes(&[0, 1, 2, 3])), Some(node(3)));
    assert_eq!(order.select(graph, nodes(&[0, 1, 2])), Some(node(0)));
    assert_eq!(order.select(graph, nodes(&[0, 1, 2, 3])), Some(node(0)));
}

/// The complete graph on four nodes whose edges cost 1 or 2 for different
/// options. Assigning option 0 to node 3 leaves its edges constant, so RE
/// removes them and RII eliminates the remaining triangle, creating edges.
fn k4() -> Instance<i64> {
    let swap = vec![0, 2, 1, 0];
    let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    let edges: Vec<_> = pairs
        .iter()
        .map(|&(first, second)| (first, second, swap.clone()))
        .collect();
    build(&[vec![0, 1], vec![1, 0], vec![0, 0], vec![2, 0]], &edges)
}

#[test]
fn an_edge_created_at_a_released_index_starts_unweighted() {
    let instance = k4();
    let settings = Settings::new(Classes {
        reductions: Some(Rules::ALL),
        ..Classes::SEARCH
    });
    let fixing = Decision::Assign {
        node: node(3),
        option: 0,
    };
    let mut state = SearchState::new(&instance, settings, &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let root_edges = state.graph().edge_count();
    let root = state.checkpoint().unwrap();
    state.apply(fixing).unwrap();
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    let decided_edges = state.graph().edge_count();
    assert!(decided_edges > root_edges);
    let created = GraphEdge::new(root_edges);
    let mut weights = EdgeWeights::default();
    weights.blame(state.graph(), created);
    assert_eq!(weights.weight(state.graph(), created), 2);

    state.undo_to(&root).unwrap();
    state.apply(fixing).unwrap();
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));

    // The same edges again, at the same indices.
    assert_eq!(state.graph().edge_count(), decided_edges);
    assert_eq!(weights.weight(state.graph(), created), 1);
    let setup_edge = GraphEdge::new(0);
    weights.blame(state.graph(), setup_edge);
    state.undo_to(&root).unwrap();
    assert_eq!(weights.weight(state.graph(), setup_edge), 2);
}

#[test]
fn forgetting_created_edges_keeps_setup_weights_only() {
    let instance = k4();
    let settings = Settings::new(Classes {
        reductions: Some(Rules::ALL),
        ..Classes::SEARCH
    });
    let fixing = Decision::Assign {
        node: node(3),
        option: 0,
    };
    // Two searches, as on two threads, whose first created edges share an
    // index and a generation.
    let decided = || {
        let mut state = SearchState::new(&instance, settings, &[]);
        state.propagate(INF, Stop::AtFixpoint).unwrap();
        let root_edges = state.graph().edge_count();
        state.apply(fixing).unwrap();
        assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
        (state, GraphEdge::new(root_edges))
    };
    let (here, created) = decided();
    let setup_edge = GraphEdge::new(0);
    let mut order = WeightedDegree::default();
    for edge in [created, setup_edge] {
        let failure = Failure {
            node: node(0),
            blamed: Some(edge),
        };
        order.record_failure(here.graph(), failure);
    }

    order.forget_created_edges();

    let (there, same_index) = decided();
    assert_eq!(same_index, created);
    assert_eq!(order.weights.weight(there.graph(), created), 1);
    assert_eq!(order.weights.weight(there.graph(), setup_edge), 2);
    assert_eq!(order.last_conflict, Some(node(0)));
}
