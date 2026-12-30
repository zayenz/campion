//! Tests of the parallel AND-node step that no public solve reaches at a
//! known point.

use campion_core::Cancellation;

use super::*;
use crate::exact::{Branching, RootDac};
use crate::propagation::{Classes, Stop};
use crate::search::Outcome as Propagation;
use crate::search::Settings;
use crate::search::ordering::WeightedDegree;
use crate::working::WorkerId;

/// `count` disjoint triangles of two-option nodes that want their options
/// to differ, so that no reduction removes them.
fn odd_triangles(count: usize) -> Instance<i64> {
    let mut builder = Instance::builder();
    for _ in 0..count {
        let nodes: Vec<NodeId> = (0..3).map(|_| builder.add_node(vec![0, 0]).unwrap()).collect();
        for (first, second) in [(0, 1), (1, 2), (0, 2)] {
            let matrix = builder.add_matrix(2, 2, vec![3, 0, 0, 4]).unwrap();
            builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
        }
    }
    builder.build().unwrap()
}

fn setup() -> Setup {
    Setup {
        branching: Branching::Binary,
        settings: Settings::new(Classes::SEARCH),
        root_dac: RootDac::Once,
        root_checks_every_pair: false,
        rii_at_root_only: false,
        vac: None,
        lap: false,
        subst: false,
        bucket_elimination: false,
        stop: Stop::AtFixpoint,
        dds: false,
        symmetry: false,
        worker: WorkerId(0),
    }
}

/// Each parallel component search builds a control of its own, so the
/// solve's cancellation reaches it only through the shared signal. A
/// cancelled solve stops each one before its first node.
#[test]
fn a_cancelled_solve_stops_every_parallel_component_search() {
    let instance = odd_triangles(3);
    let setup = setup();
    let mut state = SearchState::new(&instance, setup.settings, &[]);
    assert_eq!(state.propagate(i64::INFINITY, setup.stop), Ok(Propagation::Stable));
    let graph = state.graph();
    let live: Vec<NodeId> = (0..graph.node_count()).map(NodeId::new).collect();
    let components = split(graph, &live, &mut ComponentSearch::default());
    assert_eq!(components.len(), 3);
    let order = WeightedDegree::default();
    let threads = NonZeroUsize::new(2).unwrap();
    let workers = workers(&state, &order, setup.worker, threads, components.len());
    let cancellation = Cancellation::new();
    cancellation.cancel();
    let shared = Shared {
        instance: &instance,
        setup,
        incumbent: None,
        budget: i64::INFINITY,
        time_left: None,
        nodes_left: None,
        cancel_signal: cancellation.signal(),
        components: &components,
        rests: vec![0; components.len()],
    };
    for finished in search_in_parallel(workers, &shared) {
        assert_eq!(finished.stop, Some(StopReason::External));
        assert!(!finished.outcome.is_proved());
        assert_eq!(finished.nodes, 0);
    }
}
