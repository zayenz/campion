//! The public behaviour of building a network, and of converting it to and from
//! DIMACS `p min` files.

use campion_flow::generators::small_network;
use campion_flow::{Arc, FlowCost, INFINITE_CAPACITY, Network, NetworkError, NetworkView};
use campion_graph::formats::min;
use campion_graph::{Digraph, EdgeId};

fn arc<C>(lower: i64, capacity: i64, cost: C) -> Arc<C> {
    Arc { lower, capacity, cost }
}

/// Builds a network on one arc from node 0 to node 1 of a graph of `supplies.len()`
/// nodes.
fn one_arc<C: FlowCost>(supplies: Vec<i64>, terms: Arc<C>) -> Result<Network<C>, NetworkError> {
    let graph = Digraph::from_edges(supplies.len() as u32, &[0], &[1]).unwrap();
    Network::new(graph, supplies, vec![terms])
}

#[test]
fn the_fixture_reads_to_its_network() {
    let file = min::read(include_bytes!("fixtures/tiny.dimacs")).unwrap();

    let read = Network::try_from(file).unwrap();

    let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2]).unwrap();
    let arcs = vec![arc(1, 3, 2), arc(0, INFINITE_CAPACITY, -1), arc(0, 4, 5)];
    assert_eq!(read, Network::new(graph, vec![4, 0, -4], arcs).unwrap());
    assert!(read.arcs()[1].is_infinite());
}

#[test]
fn a_written_network_reads_back_equal() {
    let graph = Digraph::from_edges(4, &[0, 1, 2, 3, 1], &[1, 2, 3, 1, 1]).unwrap();
    let arcs = vec![
        arc(2, 5, -3),
        arc(0, INFINITE_CAPACITY, 4),
        arc(1, 1, -7),
        arc(3, INFINITE_CAPACITY, 0),
        arc(0, 2, -1),
    ];
    let network = Network::new(graph, vec![3, 0, -1, -2], arcs).unwrap();
    let mut written = Vec::new();

    min::write(&network.to_dimacs(), &mut written).unwrap();

    assert_eq!(Network::try_from(min::read(&written).unwrap()).unwrap(), network);
}

#[test]
fn a_file_the_model_refuses_gives_its_error() {
    let file = min::read(b"p min 2 1\nn 1 1\nn 2 -1\na 1 2 3 2 0\n").unwrap();

    let error = Network::try_from(file).unwrap_err();

    assert_eq!(error, NetworkError::LowerAboveCapacity { edge: EdgeId::new(0) });
}

#[test]
fn columns_that_do_not_pair_up_with_the_edges_are_refused() {
    let mut file = min::read(b"p min 2 1\na 1 2 0 2 0\n").unwrap();
    file.costs.push(1);

    let error = Network::try_from(file).unwrap_err();

    assert_eq!(error, NetworkError::ArcCount { edges: 1, arcs: 2 });
}

#[test]
fn counts_must_pair_up_with_the_graph() {
    let graph = Digraph::from_edges(2, &[0], &[1]).unwrap();

    assert_eq!(
        Network::new(graph.clone(), vec![0], vec![arc(0, 1, 0)]),
        Err(NetworkError::SupplyCount { nodes: 2, supplies: 1 })
    );
    assert_eq!(
        Network::<i64>::new(graph, vec![0, 0], vec![]),
        Err(NetworkError::ArcCount { edges: 1, arcs: 0 })
    );
}

#[test]
fn supplies_must_sum_to_zero() {
    assert_eq!(
        one_arc(vec![2, -1], arc(0, 5, 1)),
        Err(NetworkError::UnbalancedSupplies { total: 1 })
    );
    assert_eq!(
        one_arc(vec![i64::MAX, i64::MAX], arc(0, 5, 1)),
        Err(NetworkError::UnbalancedSupplies {
            total: 2 * i128::from(i64::MAX)
        })
    );
}

#[test]
fn each_arc_needs_bounds_in_order_and_a_finite_cost() {
    let edge = EdgeId::new(0);

    assert_eq!(
        one_arc(vec![0, 0], arc(-1, 5, 1)),
        Err(NetworkError::NegativeLowerBound { edge })
    );
    assert_eq!(
        one_arc(vec![0, 0], arc(3, 2, 1)),
        Err(NetworkError::LowerAboveCapacity { edge })
    );
    assert_eq!(
        one_arc(vec![0, 0], arc(0, -1, 1)),
        Err(NetworkError::LowerAboveCapacity { edge })
    );
    assert_eq!(
        one_arc(vec![0, 0], arc(0, 1, i64::MAX)),
        Err(NetworkError::InvalidCost { edge })
    );
    for cost in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            one_arc(vec![0, 0], arc(0, 1, cost)),
            Err(NetworkError::InvalidCost { edge })
        );
    }
}

#[test]
fn amounts_must_stay_within_a_quarter_of_the_range() {
    let largest = (1_i64 << 61) - 1;

    assert!(one_arc(vec![0, 0], arc(0, largest, 1)).is_ok());
    assert_eq!(
        one_arc(vec![0, 0], arc(0, largest + 1, 1)),
        Err(NetworkError::AmountRange)
    );
    // Supplies count by magnitude, here 2 + 2, beside a capacity of B − 4.
    assert!(one_arc(vec![2, -2], arc(0, largest - 4, 1)).is_ok());
    assert_eq!(
        one_arc(vec![2, -2], arc(0, largest - 3, 1)),
        Err(NetworkError::AmountRange)
    );
    // An infinite arc counts its lower bound instead of its capacity.
    assert!(one_arc(vec![0, 0], arc(largest, INFINITE_CAPACITY, 1)).is_ok());
    assert_eq!(
        one_arc(vec![0, 0], arc(largest + 1, INFINITE_CAPACITY, 1)),
        Err(NetworkError::AmountRange)
    );
    assert_eq!(
        one_arc(vec![0, 0], arc(INFINITE_CAPACITY, INFINITE_CAPACITY, 1)),
        Err(NetworkError::AmountRange)
    );
}

#[test]
fn costs_must_stay_finite_when_scaled_by_four_times_the_nodes() {
    // Three nodes make k = 16.
    let largest = (1_i64 << 59) - 1;

    for cost in [largest, -largest] {
        assert!(one_arc(vec![0, 0, 0], arc(0, 1, cost)).is_ok());
    }
    for cost in [largest + 1, -largest - 1, i64::MIN] {
        assert_eq!(one_arc(vec![0, 0, 0], arc(0, 1, cost)), Err(NetworkError::CostRange));
    }
    assert!(one_arc(vec![0, 0, 0], arc(0, 1, f64::MAX / 16.0)).is_ok());
    assert_eq!(
        one_arc(vec![0, 0, 0], arc(0, 1, (f64::MAX / 16.0).next_up())),
        Err(NetworkError::CostRange)
    );
}

/// Returns whether [`NetworkView::new`] and [`Network::new`] accept the same input, each
/// as `Ok(())` or its error.
fn both_built(
    graph: &Digraph,
    supplies: &[i64],
    lower_bounds: &[i64],
    capacities: &[i64],
    costs: &[i64],
) -> (Result<(), NetworkError>, Result<(), NetworkError>) {
    let view = NetworkView::new(graph, supplies, lower_bounds, capacities, costs).map(|_| ());
    let arcs = lower_bounds
        .iter()
        .zip(capacities)
        .zip(costs)
        .map(|((&lower, &capacity), &cost)| arc(lower, capacity, cost))
        .collect();
    let network = Network::new(graph.clone(), supplies.to_vec(), arcs).map(|_| ());
    (view, network)
}

#[test]
fn a_view_accepts_and_refuses_what_a_network_does() {
    for seed in 0..50 {
        let network = small_network(4, 6, seed).unwrap();
        let graph = network.graph();
        let mut supplies = network.supplies().to_vec();
        let lower_bounds: Vec<i64> = network.arcs().iter().map(|terms| terms.lower).collect();
        let capacities: Vec<i64> = network.arcs().iter().map(|terms| terms.capacity).collect();
        let costs: Vec<i64> = network.arcs().iter().map(|terms| terms.cost).collect();

        assert_eq!(
            both_built(graph, &supplies, &lower_bounds, &capacities, &costs),
            (Ok(()), Ok(()))
        );
        let short = Err(NetworkError::ArcCount { edges: 6, arcs: 5 });
        assert_eq!(
            both_built(graph, &supplies, &lower_bounds, &capacities[1..], &costs[1..]),
            (short, short)
        );
        supplies[0] += 1;
        let unbalanced = Err(NetworkError::UnbalancedSupplies { total: 1 });
        assert_eq!(
            both_built(graph, &supplies, &lower_bounds, &capacities, &costs),
            (unbalanced, unbalanced)
        );
    }
}
