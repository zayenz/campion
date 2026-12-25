//! The public behaviour of maximum flows, minimum cuts, their checker and their oracle.

use campion_core::{CheckError, Cost, Solution, SolutionChecker};
use campion_graph::brute_force::{BruteForceError, CutSummary, MAX_CUT_NODES, minimum_cut};
use campion_graph::flow::{
    FlowError, FlowOutcome, FlowStatus, FlowWorkspace, Instance, MaximumFlow, PushRelabelWorkspace, Selection,
    Violation, maximum_flow, push_relabel,
};
use campion_graph::formats::max;
use campion_graph::generators::{RandomBipartite, random_bipartite};
use campion_graph::matching::maximum_bipartite_matching;
use campion_graph::{ArcId, Digraph, EdgeId, Graph, NodeId};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// The largest total of finite capacities that `i64` accepts.
const LARGEST_TOTAL: i64 = (1 << 61) - 1;

fn node(id: u32) -> NodeId {
    NodeId::new(id)
}

fn edge(id: u32) -> EdgeId {
    EdgeId::new(id)
}

fn arc(id: u32) -> ArcId {
    ArcId::new(id)
}

#[derive(Debug, Clone)]
enum Shape {
    Directed(Digraph),
    Undirected(Graph),
}

/// A graph of either kind, with capacities and terminals.
#[derive(Debug, Clone)]
struct Network<C> {
    shape: Shape,
    capacities: Vec<C>,
    source: NodeId,
    sink: NodeId,
}

impl<C: Cost + Copy> Network<C> {
    fn directed(node_count: u32, ends: &[(u32, u32)], capacities: &[C], source: u32, sink: u32) -> Self {
        let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
        Self {
            shape: Shape::Directed(Digraph::from_edges(node_count, &sources, &targets).unwrap()),
            capacities: capacities.to_vec(),
            source: node(source),
            sink: node(sink),
        }
    }

    fn undirected(node_count: u32, ends: &[(u32, u32)], capacities: &[C], source: u32, sink: u32) -> Self {
        let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
        Self {
            shape: Shape::Undirected(Graph::from_edges(node_count, &sources, &targets).unwrap()),
            capacities: capacities.to_vec(),
            source: node(source),
            sink: node(sink),
        }
    }

    fn checked_instance(&self) -> Result<Instance<'_, C>, FlowError> {
        match &self.shape {
            Shape::Directed(graph) => Instance::directed(graph, &self.capacities, self.source, self.sink),
            Shape::Undirected(graph) => Instance::undirected(graph, &self.capacities, self.source, self.sink),
        }
    }

    fn instance(&self) -> Instance<'_, C> {
        self.checked_instance().unwrap()
    }

    fn solve(&self) -> FlowOutcome<C> {
        maximum_flow(&self.instance())
    }

    fn push_relabel(&self, selection: Selection) -> FlowOutcome<C> {
        push_relabel(&self.instance(), selection)
    }

    fn optimal(&self) -> MaximumFlow<C> {
        match self.solve() {
            FlowOutcome::Optimal(found) => found,
            FlowOutcome::Infeasible { path } => panic!("infeasible with path {path:?}"),
        }
    }

    fn infinite_path(&self) -> Vec<ArcId> {
        match self.solve() {
            FlowOutcome::Optimal(found) => panic!("optimal with value {:?}", found.value),
            FlowOutcome::Infeasible { path } => path,
        }
    }

    fn oracle(&self) -> Option<CutSummary<C>> {
        minimum_cut(&self.instance()).unwrap()
    }

    fn is_directed(&self) -> bool {
        matches!(self.shape, Shape::Directed(_))
    }

    fn ends(&self) -> &[[NodeId; 2]] {
        match &self.shape {
            Shape::Directed(graph) => graph.edges(),
            Shape::Undirected(graph) => graph.edges(),
        }
    }

    fn node_count(&self) -> u32 {
        match &self.shape {
            Shape::Directed(graph) => graph.node_count(),
            Shape::Undirected(graph) => graph.node_count(),
        }
    }

    fn with_capacities<D>(&self, capacities: Vec<D>) -> Network<D> {
        Network {
            shape: self.shape.clone(),
            capacities,
            source: self.source,
            sink: self.sink,
        }
    }

    fn map<D>(&self, convert: impl Fn(C) -> D) -> Network<D> {
        self.with_capacities(self.capacities.iter().copied().map(convert).collect())
    }

    /// Returns every set of nodes that holds the source and not the sink.
    fn sides(&self) -> Vec<Vec<bool>> {
        let nodes = self.node_count() as usize;
        (0..1_u32 << nodes)
            .map(|set| (0..nodes).map(|index| set >> index & 1 == 1).collect::<Vec<bool>>())
            .filter(|side| side[self.source.index()] && !side[self.sink.index()])
            .collect()
    }
}

impl Network<i64> {
    /// Returns the same network with its edges in another order, and the stored ends of
    /// undirected edges swapped at random, which leaves the problem unchanged.
    fn permuted(&self, salt: u64) -> Self {
        let order = shuffled(self.capacities.len(), salt);
        let capacities: Vec<i64> = order.iter().map(|&index| self.capacities[index]).collect();
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&index| {
                let [first, second] = self.ends()[index].map(|end| end.index() as u32);
                let is_swapped = !self.is_directed() && scrambled(salt, 5000 + index).is_multiple_of(2);
                if is_swapped { (second, first) } else { (first, second) }
            })
            .collect();
        let (source, sink) = (self.source.index() as u32, self.sink.index() as u32);
        if self.is_directed() {
            Self::directed(self.node_count(), &ends, &capacities, source, sink)
        } else {
            Self::undirected(self.node_count(), &ends, &capacities, source, sink)
        }
    }

    /// Returns the value of a set of nodes by its own sum, or `None` if an infinite edge
    /// crosses it.
    fn value_of(&self, side: &[bool]) -> Option<i64> {
        let mut value = 0;
        for (&[first, second], &capacity) in self.ends().iter().zip(&self.capacities) {
            let (first_inside, second_inside) = (side[first.index()], side[second.index()]);
            let crosses = (first_inside && !second_inside) || (second_inside && !first_inside && !self.is_directed());
            if crosses {
                if capacity == INFINITE {
                    return None;
                }
                value += capacity;
            }
        }
        Some(value)
    }

    /// Returns the total of the finite capacities that the range rule counts.
    fn total(&self) -> i64 {
        self.ends()
            .iter()
            .zip(&self.capacities)
            .filter(|&(&[first, second], &capacity)| first != second && capacity != INFINITE)
            .map(|(_, &capacity)| capacity)
            .sum()
    }
}

/// Returns a capacity for `index`, an infinite one about one time in eight. The spread
/// is often one, so that zero capacities and ties are common.
fn capacity_from(seed: u64, index: usize) -> i64 {
    let spread = [1, 1, 3, 20][(scrambled(seed, 0) % 4) as usize];
    let draw = scrambled(seed, index + 1);
    if draw.is_multiple_of(8) {
        return INFINITE;
    }
    ((draw / 8) % (spread + 1)) as i64
}

/// A multigraph of either kind with parallel edges, self-loops, zero capacities and
/// infinite edges, small enough for the oracle. The properties below and
/// [`every_kind_of_result_occurs`] draw from this one distribution.
fn network_from(seed: u64) -> Network<i64> {
    let node_count = 2 + (scrambled(seed, 1000) % 6) as u32;
    let edge_count = (scrambled(seed, 1001) % 15) as usize;
    let end = |index: usize| (scrambled(seed, index) % u64::from(node_count)) as u32;
    let ends: Vec<(u32, u32)> = (0..edge_count)
        .map(|index| (end(1100 + index), end(1200 + index)))
        .collect();
    let capacities: Vec<i64> = (0..edge_count).map(|index| capacity_from(seed, index)).collect();
    let source = end(1300);
    let sink = (source + 1 + (scrambled(seed, 1301) % u64::from(node_count - 1)) as u32) % node_count;
    if scrambled(seed, 1302).is_multiple_of(2) {
        Network::directed(node_count, &ends, &capacities, source, sink)
    } else {
        Network::undirected(node_count, &ends, &capacities, source, sink)
    }
}

/// Asserts that a result names the cuts the oracle found, by value and by set.
fn assert_agrees_with_the_oracle<C: Cost + Copy>(network: &Network<C>) {
    let oracle = network.oracle();
    match (network.solve(), oracle) {
        (FlowOutcome::Optimal(found), Some(summary)) => {
            assert_eq!(found.value, summary.value);
            assert_eq!(found.closest_to_source, summary.closest_to_source);
            assert_eq!(found.closest_to_sink, summary.closest_to_sink);
            assert_eq!(found.is_cut_unique, summary.count == 1);
        }
        (FlowOutcome::Infeasible { .. }, None) => {}
        (outcome, oracle) => panic!("{outcome:?} disagrees with {oracle:?}"),
    }
}

/// Asserts that the checker accepts a result, with every certificate it comes with.
fn assert_passes_its_checks<C: Cost + Copy>(network: &Network<C>) {
    let instance = network.instance();
    match network.solve() {
        FlowOutcome::Optimal(found) => {
            assert_eq!(instance.check_cut(&found.flows, &found.closest_to_source), Ok(()));
            assert_eq!(instance.check_cut(&found.flows, &found.closest_to_sink), Ok(()));
            let claimed = Solution::new(found.flows, found.value).unwrap();
            assert_eq!(instance.check(&claimed), Ok(()));
        }
        FlowOutcome::Infeasible { path } => assert_eq!(instance.check_path(&path), Ok(())),
    }
}

/// A multigraph of either kind with a few hundred edges, too large for the oracle, with
/// parallel edges, self-loops, zero capacities and an infinite capacity about one time
/// in eight.
fn large_network_from(seed: u64) -> Network<i64> {
    let node_count = 20 + (scrambled(seed, 1000) % 60) as u32;
    let edge_count = 100 + (scrambled(seed, 1001) % 300) as usize;
    let end = |index: usize| (scrambled(seed, index) % u64::from(node_count)) as u32;
    let mut ends: Vec<(u32, u32)> = Vec::with_capacity(edge_count);
    for index in 0..edge_count {
        let is_parallel = index > 0 && scrambled(seed, 1400 + index).is_multiple_of(5);
        let drawn = (end(1100 + index), end(5000 + index));
        ends.push(if is_parallel { ends[index - 1] } else { drawn });
    }
    let capacities: Vec<i64> = (0..edge_count).map(|index| capacity_from(seed, index)).collect();
    let source = end(1300);
    let sink = (source + 1 + (scrambled(seed, 1301) % u64::from(node_count - 1)) as u32) % node_count;
    if scrambled(seed, 1302).is_multiple_of(2) {
        Network::directed(node_count, &ends, &capacities, source, sink)
    } else {
        Network::undirected(node_count, &ends, &capacities, source, sink)
    }
}

/// Asserts that push-relabel, with each selection, gives Dinic's outcome, value, closest
/// cuts and uniqueness, with certificates that pass their checks.
fn assert_push_relabel_agrees_with_dinic<C: Cost + Copy>(network: &Network<C>) {
    let instance = network.instance();
    for selection in [Selection::HighestLabel, Selection::Fifo] {
        match (network.push_relabel(selection), network.solve()) {
            (FlowOutcome::Optimal(found), FlowOutcome::Optimal(dinic)) => {
                assert_eq!(found.value, dinic.value, "{selection:?}");
                assert_eq!(found.closest_to_source, dinic.closest_to_source, "{selection:?}");
                assert_eq!(found.closest_to_sink, dinic.closest_to_sink, "{selection:?}");
                assert_eq!(found.is_cut_unique, dinic.is_cut_unique, "{selection:?}");
                assert_eq!(instance.check_cut(&found.flows, &found.closest_to_source), Ok(()));
                assert_eq!(instance.check_cut(&found.flows, &found.closest_to_sink), Ok(()));
                let claimed = Solution::new(found.flows, found.value).unwrap();
                assert_eq!(instance.check(&claimed), Ok(()));
            }
            (FlowOutcome::Infeasible { path }, FlowOutcome::Infeasible { path: dinic }) => {
                assert_eq!(path.len(), dinic.len(), "{selection:?}");
                assert_eq!(instance.check_path(&path), Ok(()));
            }
            (found, dinic) => panic!("{selection:?} found {found:?}, but Dinic {dinic:?}"),
        }
    }
}

/// Scales the capacities that count towards the range rule as far as it allows.
fn scaled_to_the_limit(network: &Network<i64>) -> Network<i64> {
    let factor = LARGEST_TOTAL / network.total().max(1);
    let scaled = network
        .ends()
        .iter()
        .zip(&network.capacities)
        .map(|(&[first, second], &capacity)| {
            if first == second || capacity == INFINITE {
                capacity
            } else {
                capacity * factor
            }
        })
        .collect();
    network.with_capacities(scaled)
}

fn as_float(capacity: i64) -> f64 {
    if capacity == INFINITE {
        f64::INFINITY
    } else {
        capacity as f64
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn results_agree_with_the_oracle(seed in any::<u64>()) {
        assert_agrees_with_the_oracle(&network_from(seed));
    }

    #[test]
    fn results_pass_their_checks(seed in any::<u64>()) {
        assert_passes_its_checks(&network_from(seed));
    }

    /// On a true maximum flow, `check_cut` accepts exactly the sets of minimum value.
    #[test]
    fn every_set_of_nodes_is_judged_by_its_value(seed in any::<u64>()) {
        let network = network_from(seed);
        if let FlowOutcome::Optimal(found) = network.solve() {
            let instance = network.instance();
            for side in network.sides() {
                let is_accepted = instance.check_cut(&found.flows, &side).is_ok();
                prop_assert_eq!(is_accepted, network.value_of(&side) == Some(found.value), "{:?}", side);
            }
        }
    }

    #[test]
    fn permuting_the_edges_keeps_the_optimal_value(seed in any::<u64>(), salt in any::<u64>()) {
        let network = network_from(seed);
        let permuted = network.permuted(salt);
        assert_passes_its_checks(&permuted);
        match (network.solve(), permuted.solve()) {
            (FlowOutcome::Optimal(first), FlowOutcome::Optimal(second)) => {
                prop_assert_eq!(first.value, second.value);
                prop_assert_eq!(first.closest_to_source, second.closest_to_source);
                prop_assert_eq!(first.closest_to_sink, second.closest_to_sink);
            }
            (FlowOutcome::Infeasible { .. }, FlowOutcome::Infeasible { .. }) => {}
            (first, second) => prop_assert!(false, "{:?} differs from {:?}", first, second),
        }
    }

    #[test]
    fn a_repeated_call_returns_an_equal_result(seed in any::<u64>(), other in any::<u64>()) {
        let network = network_from(seed);
        prop_assert_eq!(network.solve(), network.solve());

        let mut workspace = FlowWorkspace::new();
        workspace.maximum_flow(&network_from(other).instance());
        let status = workspace.maximum_flow(&network.instance());
        match network.solve() {
            FlowOutcome::Optimal(found) => {
                prop_assert_eq!(status, FlowStatus::Optimal);
                prop_assert_eq!(workspace.flows(), found.flows);
                prop_assert_eq!(workspace.value(), found.value);
                prop_assert_eq!(workspace.closest_to_source(), found.closest_to_source);
                prop_assert_eq!(workspace.closest_to_sink(), found.closest_to_sink);
                prop_assert_eq!(workspace.is_cut_unique(), found.is_cut_unique);
                prop_assert_eq!(workspace.phases(), found.phases);
                prop_assert!(workspace.infinite_path().is_empty());
            }
            FlowOutcome::Infeasible { path } => {
                prop_assert_eq!(status, FlowStatus::Infeasible);
                prop_assert_eq!(workspace.infinite_path(), path);
            }
        }
    }

    #[test]
    fn capacities_at_the_limit_of_the_range_stay_exact(seed in any::<u64>()) {
        let network = scaled_to_the_limit(&network_from(seed));
        assert_agrees_with_the_oracle(&network);
        assert_passes_its_checks(&network);
    }

    /// The second algorithm of the crate gives the same size on a unit network.
    #[test]
    fn a_unit_flow_equals_a_maximum_matching(seed in any::<u64>()) {
        let left = 1 + (scrambled(seed, 1) % 8) as u32;
        let right = 1 + (scrambled(seed, 2) % 8) as u32;
        let edges = (scrambled(seed, 3) % u64::from(left * right + 1)) as u32;
        let RandomBipartite { graph, sides } = random_bipartite(left, right, edges, seed).unwrap();
        let matching = maximum_bipartite_matching(&graph, &sides).unwrap();

        let (source, sink) = (left + right, left + right + 1);
        let mut ends: Vec<(u32, u32)> = graph
            .edges()
            .iter()
            .map(|&[first, second]| (first.index() as u32, second.index() as u32))
            .collect();
        ends.extend((0..left).map(|node| (source, node)));
        ends.extend((left..left + right).map(|node| (node, sink)));
        let network = Network::directed(sink + 1, &ends, &vec![1; ends.len()], source, sink);

        prop_assert_eq!(network.optimal().value, matching.edges.len() as i64);
    }

    #[test]
    fn integer_valued_floats_stay_exact(seed in any::<u64>()) {
        let network = network_from(seed);
        let floats = network.map(as_float);
        assert_agrees_with_the_oracle(&floats);
        assert_passes_its_checks(&floats);
        match (network.solve(), floats.solve()) {
            (FlowOutcome::Optimal(exact), FlowOutcome::Optimal(found)) => {
                prop_assert_eq!(as_float(exact.value), found.value);
                prop_assert_eq!(exact.flows.into_iter().map(as_float).collect::<Vec<f64>>(), found.flows);
            }
            (FlowOutcome::Infeasible { path: exact }, FlowOutcome::Infeasible { path: found }) => {
                prop_assert_eq!(exact, found);
            }
            (exact, found) => prop_assert!(false, "{:?} differs from {:?}", exact, found),
        }
    }

    #[test]
    fn fractional_capacities_stay_close_to_the_oracle(seed in any::<u64>()) {
        let network = network_from(seed).map(|capacity| as_float(capacity) / 7.0);
        match (network.solve(), network.oracle()) {
            (FlowOutcome::Optimal(found), Some(summary)) => {
                prop_assert!((found.value - summary.value).abs() < 1e-9, "{} {}", found.value, summary.value);
            }
            (FlowOutcome::Infeasible { .. }, None) => {}
            (outcome, oracle) => prop_assert!(false, "{:?} disagrees with {:?}", outcome, oracle),
        }
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn push_relabel_agrees_with_dinic(seed in any::<u64>()) {
        assert_push_relabel_agrees_with_dinic(&network_from(seed));
    }

    #[test]
    fn push_relabel_agrees_with_dinic_on_larger_multigraphs(seed in any::<u64>()) {
        assert_push_relabel_agrees_with_dinic(&large_network_from(seed));
    }

    #[test]
    fn permuting_the_edges_keeps_the_push_relabel_value(seed in any::<u64>(), salt in any::<u64>()) {
        let network = large_network_from(seed);
        let permuted = network.permuted(salt);
        for selection in [Selection::HighestLabel, Selection::Fifo] {
            match (network.push_relabel(selection), permuted.push_relabel(selection)) {
                (FlowOutcome::Optimal(first), FlowOutcome::Optimal(second)) => {
                    prop_assert_eq!(first.value, second.value);
                }
                (FlowOutcome::Infeasible { .. }, FlowOutcome::Infeasible { .. }) => {}
                (first, second) => prop_assert!(false, "{:?} differs from {:?}", first, second),
            }
        }
    }

    #[test]
    fn a_repeated_push_relabel_returns_an_equal_result(seed in any::<u64>(), other in any::<u64>()) {
        let network = network_from(seed);
        for selection in [Selection::HighestLabel, Selection::Fifo] {
            prop_assert_eq!(network.push_relabel(selection), network.push_relabel(selection));

            let mut workspace = PushRelabelWorkspace::new();
            workspace.maximum_flow(&large_network_from(other).instance(), selection);
            let status = workspace.maximum_flow(&network.instance(), selection);
            match network.push_relabel(selection) {
                FlowOutcome::Optimal(found) => {
                    prop_assert_eq!(status, FlowStatus::Optimal);
                    prop_assert_eq!(workspace.flows(), found.flows);
                    prop_assert_eq!(workspace.value(), found.value);
                    prop_assert_eq!(workspace.closest_to_source(), found.closest_to_source);
                    prop_assert_eq!(workspace.closest_to_sink(), found.closest_to_sink);
                    prop_assert_eq!(workspace.is_cut_unique(), found.is_cut_unique);
                    prop_assert_eq!(workspace.phases(), found.phases);
                    prop_assert!(workspace.infinite_path().is_empty());
                }
                FlowOutcome::Infeasible { path } => {
                    prop_assert_eq!(status, FlowStatus::Infeasible);
                    prop_assert_eq!(workspace.infinite_path(), path);
                }
            }
        }
    }

    /// Infinite capacities count as twice the total here, and an undirected residual
    /// reaches four times it.
    #[test]
    fn push_relabel_at_the_limit_of_the_range_stays_exact(seed in any::<u64>()) {
        assert_push_relabel_agrees_with_dinic(&scaled_to_the_limit(&network_from(seed)));
        assert_push_relabel_agrees_with_dinic(&scaled_to_the_limit(&large_network_from(seed)));
    }

    #[test]
    fn push_relabel_on_integer_valued_floats_stays_exact(seed in any::<u64>()) {
        let network = large_network_from(seed);
        let floats = network.map(as_float);
        assert_push_relabel_agrees_with_dinic(&floats);
        for selection in [Selection::HighestLabel, Selection::Fifo] {
            match (network.push_relabel(selection), floats.push_relabel(selection)) {
                (FlowOutcome::Optimal(exact), FlowOutcome::Optimal(found)) => {
                    prop_assert_eq!(as_float(exact.value), found.value);
                    prop_assert_eq!(exact.flows.into_iter().map(as_float).collect::<Vec<f64>>(), found.flows);
                }
                (FlowOutcome::Infeasible { path: exact }, FlowOutcome::Infeasible { path: found }) => {
                    prop_assert_eq!(exact, found);
                }
                (exact, found) => prop_assert!(false, "{:?} differs from {:?}", exact, found),
            }
        }
    }
}

/// Keeps the larger push-relabel properties from passing because their generator misses
/// a case.
#[test]
fn larger_multigraphs_give_every_kind_of_result() {
    let (mut infeasible, mut positive_values, mut tied, mut several_phases) = (0, 0, 0, 0);
    for index in 0..300 {
        match large_network_from(scrambled(31, index)).push_relabel(Selection::HighestLabel) {
            FlowOutcome::Optimal(found) => {
                positive_values += u32::from(found.value > 0);
                tied += u32::from(!found.is_cut_unique);
                several_phases += u32::from(found.phases > 1);
            }
            FlowOutcome::Infeasible { .. } => infeasible += 1,
        }
    }
    let counts = [infeasible, positive_values, tied, several_phases];
    assert!(counts.iter().all(|&count| count > 20), "{counts:?}");
}

/// The search must not pump flow around a cycle of infinite arcs that the source does
/// not reach along infinite arcs.
#[test]
fn push_relabel_keeps_a_cycle_of_infinite_arcs_in_range() {
    let ends = [(0, 1), (1, 2), (2, 3), (3, 1), (2, 4), (3, 4)];
    let capacities = [LARGEST_TOTAL - 4, INFINITE, INFINITE, INFINITE, 2, 2];
    let network = Network::directed(5, &ends, &capacities, 0, 4);

    for selection in [Selection::HighestLabel, Selection::Fifo] {
        let FlowOutcome::Optimal(found) = network.push_relabel(selection) else {
            panic!("edge 0 is finite");
        };
        assert_eq!(found.value, 4);
    }
    assert_push_relabel_agrees_with_dinic(&network);
}

/// Both residuals of edge 1 stay infinite, so the flow it carries must come from the
/// flows kept per edge. The source set is nodes 0 and 1, so it also routes through it.
#[test]
fn push_relabel_routes_flow_along_an_undirected_infinite_edge() {
    let ends = [(1, 0), (2, 1), (2, 3), (1, 3)];
    let network = Network::undirected(4, &ends, &[INFINITE, 3, 2, 1], 0, 3);

    for selection in [Selection::HighestLabel, Selection::Fifo] {
        let FlowOutcome::Optimal(found) = network.push_relabel(selection) else {
            panic!("no infinite path joins the terminals");
        };
        assert_eq!(found.value, 3);
        assert_eq!(found.flows[0], -3);
        assert_eq!(found.closest_to_source, [true, true, true, false]);
    }
    assert_push_relabel_agrees_with_dinic(&network);
}

#[test]
fn push_relabel_finds_an_infinite_path_on_either_kind() {
    let ends = [(0, 1), (1, 2), (0, 2)];
    let capacities = [INFINITE, INFINITE, 1];
    for network in [
        Network::directed(3, &ends, &capacities, 0, 2),
        Network::undirected(3, &ends, &capacities, 0, 2),
    ] {
        for selection in [Selection::HighestLabel, Selection::Fifo] {
            let FlowOutcome::Infeasible { path } = network.push_relabel(selection) else {
                panic!("edges 0 and 1 join the terminals");
            };
            assert_eq!(path, [arc(0), arc(2)]);
        }
    }
}

#[test]
fn a_new_push_relabel_workspace_has_empty_results() {
    let workspace = PushRelabelWorkspace::<i64>::new();

    assert!(workspace.flows().is_empty());
    assert_eq!(workspace.value(), 0);
    assert!(workspace.closest_to_source().is_empty());
    assert!(workspace.infinite_path().is_empty());
    assert_eq!(workspace.phases(), 0);
}

/// Keeps the properties above from passing because the generator misses a case.
#[test]
fn every_kind_of_result_occurs() {
    let (mut unique, mut tied, mut infeasible, mut several_phases) = (0, 0, 0, 0);
    let (mut negative_flows, mut positive_values) = (0, 0);
    for index in 0..2000 {
        match network_from(scrambled(29, index)).solve() {
            FlowOutcome::Optimal(found) => {
                unique += u32::from(found.is_cut_unique);
                tied += u32::from(!found.is_cut_unique);
                several_phases += u32::from(found.phases > 1);
                negative_flows += u32::from(found.flows.iter().any(|&flow| flow < 0));
                positive_values += u32::from(found.value > 0);
            }
            FlowOutcome::Infeasible { .. } => infeasible += 1,
        }
    }
    let counts = [
        unique,
        tied,
        infeasible,
        several_phases,
        negative_flows,
        positive_values,
    ];
    assert!(counts.iter().all(|&count| count > 20), "{counts:?}");
}

/// The arcs 0→1, 0→2, 1→2, 1→3 and 2→3, all of capacity one, whose optimum is 2.
fn diamond() -> Network<i64> {
    let ends = [(0, 1), (0, 2), (1, 2), (1, 3), (2, 3)];
    Network::directed(4, &ends, &[1; 5], 0, 3)
}

/// A path from node 0 to node 2 with these capacities.
fn path(capacities: [i64; 2]) -> Network<i64> {
    Network::directed(3, &[(0, 1), (1, 2)], &capacities, 0, 2)
}

#[test]
fn a_flow_finds_its_way_around_an_earlier_push() {
    // A shortest path through edge 2 would block both others, which only a reverse arc
    // can undo.
    let ends = [(0, 1), (0, 2), (1, 2), (1, 3), (2, 3)];
    let network = Network::directed(4, &ends, &[3_i64, 2, 1, 2, 3], 0, 3);

    let found = network.optimal();

    assert_eq!(found.value, 5);
    assert_eq!(found.flows, [3, 2, 1, 2, 3]);
}

#[test]
fn no_path_gives_a_value_of_zero() {
    let network = Network::directed(3, &[(1, 0), (2, 1)], &[4_i64, 4], 0, 2);

    let found = network.optimal();

    assert_eq!(found.value, 0);
    assert_eq!(found.flows, [0, 0]);
    assert_eq!(found.phases, 0);
}

#[test]
fn parallel_edges_each_keep_their_own_flow_and_a_self_loop_carries_none() {
    let network = Network::directed(2, &[(0, 1), (0, 0), (0, 1), (1, 1)], &[2, 9, 3, INFINITE], 0, 1);

    let found = network.optimal();

    assert_eq!(found.value, 5);
    assert_eq!(found.flows, [2, 0, 3, 0]);
}

#[test]
fn a_zero_capacity_hides_an_edge() {
    let found = Network::directed(2, &[(0, 1), (0, 1)], &[0_i64, 3], 0, 1).optimal();

    assert_eq!(found.value, 3);
    assert_eq!(found.flows, [0, 3]);
}

#[test]
fn an_undirected_edge_carries_flow_against_its_stored_direction() {
    let network = Network::undirected(3, &[(1, 0), (2, 1)], &[4_i64, 2], 0, 2);

    let found = network.optimal();

    assert_eq!(found.value, 2);
    assert_eq!(found.flows, [-2, -2]);
    assert_passes_its_checks(&network);
}

#[test]
fn flow_into_the_source_lowers_the_value() {
    let network = Network::directed(3, &[(0, 1), (1, 0), (1, 2)], &[3_i64, 1, 2], 0, 2);
    let instance = network.instance();

    let circling = vec![3, 1, 2];

    assert_eq!(instance.recompute_cost(&circling), Ok(2));
    assert_eq!(instance.check_cut(&circling, &[true, true, false]), Ok(()));
}

#[test]
fn check_proves_no_optimality_and_a_blocking_flow_passes_no_cut() {
    let network = diamond();
    let instance = network.instance();
    assert_eq!(network.optimal().value, 2);
    let blocking = vec![1, 0, 1, 0, 1];

    assert_eq!(instance.check(&Solution::new(blocking.clone(), 1).unwrap()), Ok(()));
    for side in network.sides() {
        assert!(instance.check_cut(&blocking, &side).is_err(), "{side:?}");
    }
}

#[test]
fn a_cut_larger_than_the_flow_is_refused() {
    let network = path([4, 2]);

    assert_eq!(
        network.instance().check_cut(&[2, 2], &[true, false, false]),
        Err(Violation::CutValue)
    );
}

#[test]
fn a_cut_through_an_infinite_edge_is_refused() {
    let network = path([INFINITE, 2]);

    assert_eq!(
        network.instance().check_cut(&[2, 2], &[true, false, false]),
        Err(Violation::InfiniteCut { edge: edge(0) })
    );
}

#[test]
fn tampered_flows_are_refused() {
    let network = path([4, 2]);
    let instance = network.instance();

    assert_eq!(
        instance.recompute_cost(&vec![1, 2]),
        Err(Violation::Unbalanced { node: node(1) })
    );
    assert_eq!(
        instance.recompute_cost(&vec![3, 3]),
        Err(Violation::OverCapacity { edge: edge(1) })
    );
    assert_eq!(
        instance.recompute_cost(&vec![2]),
        Err(Violation::FlowCount { edges: 2, flows: 1 })
    );
    assert_eq!(
        instance.check(&Solution::new(vec![2, 2], 3).unwrap()),
        Err(CheckError::WrongCost {
            claimed: 3,
            recomputed: 2
        })
    );
}

#[test]
fn a_reversed_cycle_is_refused_on_a_directed_graph_only() {
    let ends = [(0, 1), (1, 2), (2, 0)];
    let reversed = vec![-1, -1, -1];

    let directed = Network::directed(4, &ends, &[1_i64; 3], 0, 3);
    let undirected = Network::undirected(4, &ends, &[1_i64; 3], 0, 3);

    assert_eq!(
        directed.instance().recompute_cost(&reversed),
        Err(Violation::NegativeFlow { edge: edge(0) })
    );
    assert_eq!(undirected.instance().recompute_cost(&reversed), Ok(0));
}

#[test]
fn a_negative_flow_on_an_undirected_edge_is_held_to_the_capacity() {
    let network = Network::undirected(3, &[(0, 1), (1, 0)], &[1_i64, 3], 0, 2);

    assert_eq!(
        network.instance().recompute_cost(&vec![-2, 2]),
        Err(Violation::OverCapacity { edge: edge(0) })
    );
}

#[test]
fn a_self_loop_may_not_carry_flow() {
    let network = Network::directed(2, &[(0, 0), (0, 1)], &[5_i64, 1], 0, 1);

    assert_eq!(
        network.instance().recompute_cost(&vec![1, 1]),
        Err(Violation::SelfLoop { edge: edge(0) })
    );
}

#[test]
fn forged_huge_flows_are_refused_without_a_panic() {
    let network = Network::undirected(2, &[(0, 1), (0, 1)], &[INFINITE, INFINITE], 0, 1);
    let instance = network.instance();

    assert_eq!(
        instance.recompute_cost(&vec![i64::MAX - 1, i64::MAX - 1]),
        Err(Violation::FlowRange { node: node(0) })
    );
    for forged in [i64::MIN, -i64::MAX, i64::MAX] {
        assert_eq!(
            instance.recompute_cost(&vec![0, forged]),
            Err(Violation::InvalidFlow { edge: edge(1) })
        );
    }
}

#[test]
fn invalid_float_flows_are_refused() {
    let network = Network::undirected(2, &[(0, 1)], &[f64::INFINITY], 0, 1);
    let instance = network.instance();

    for forged in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            instance.recompute_cost(&vec![forged]),
            Err(Violation::InvalidFlow { edge: edge(0) })
        );
    }
}

#[test]
fn a_cut_must_separate_the_terminals() {
    let network = path([4, 2]);
    let instance = network.instance();

    assert_eq!(
        instance.check_cut(&[2, 2], &[true, true]),
        Err(Violation::SideCount { nodes: 3, flags: 2 })
    );
    assert_eq!(
        instance.check_cut(&[2, 2], &[false, true, false]),
        Err(Violation::SourceOutside)
    );
    assert_eq!(
        instance.check_cut(&[2, 2], &[true, true, true]),
        Err(Violation::SinkInside)
    );
}

#[test]
fn a_bad_path_is_refused() {
    let network = Network::directed(
        4,
        &[(0, 1), (1, 2), (0, 2), (3, 0)],
        &[INFINITE, INFINITE, 1, INFINITE],
        0,
        2,
    );
    let instance = network.instance();

    assert_eq!(instance.check_path(&[arc(0), arc(2)]), Ok(()));
    assert_eq!(instance.check_path(&[]), Err(Violation::PathEnds));
    assert_eq!(instance.check_path(&[arc(0)]), Err(Violation::PathEnds));
    assert_eq!(
        instance.check_path(&[arc(4)]),
        Err(Violation::FiniteArc { arc: arc(4) })
    );
    assert_eq!(
        instance.check_path(&[arc(2)]),
        Err(Violation::BrokenPath { arc: arc(2) })
    );
    assert_eq!(
        instance.check_path(&[arc(8)]),
        Err(Violation::UnknownArc { arc: arc(8) })
    );
    // Edge 3 enters the source, so its backward arc leaves the source, with no capacity.
    assert_eq!(
        instance.check_path(&[arc(7)]),
        Err(Violation::FiniteArc { arc: arc(7) })
    );
}

#[test]
fn tied_cuts_lie_at_each_end_of_a_path() {
    let found = path([2, 2]).optimal();

    assert_eq!(found.closest_to_source, [true, false, false]);
    assert_eq!(found.closest_to_sink, [true, true, false]);
    assert!(!found.is_cut_unique);
}

#[test]
fn a_single_narrowest_edge_gives_a_unique_cut() {
    let found = path([5, 2]).optimal();

    assert_eq!(found.closest_to_source, [true, true, false]);
    assert_eq!(found.closest_to_sink, [true, true, false]);
    assert!(found.is_cut_unique);
}

#[test]
fn an_isolated_node_makes_the_cut_not_unique() {
    let network = Network::directed(3, &[(0, 1)], &[1_i64], 0, 1);

    let found = network.optimal();

    assert_eq!(found.closest_to_source, [true, false, false]);
    assert_eq!(found.closest_to_sink, [true, false, true]);
    assert!(!found.is_cut_unique);
    assert_eq!(network.oracle().unwrap().count, 2);
}

#[test]
fn undirected_cuts_count_edges_in_both_directions() {
    let network = Network::undirected(3, &[(1, 0), (2, 1)], &[2_i64, 2], 0, 2);

    let found = network.optimal();

    assert_eq!(found.closest_to_source, [true, false, false]);
    assert_eq!(found.closest_to_sink, [true, true, false]);
}

#[test]
fn the_fixture_has_tied_cuts_at_both_ends() {
    let file = max::read(include_bytes!("fixtures/flow-max.dimacs")).unwrap();
    let instance = Instance::directed(&file.graph, &file.capacities, file.source, file.sink).unwrap();

    let FlowOutcome::Optimal(found) = maximum_flow(&instance) else {
        panic!("every capacity is finite");
    };

    assert_eq!(found.value, 5);
    assert_eq!(found.closest_to_source, [true, false, false, false]);
    assert_eq!(found.closest_to_sink, [true, true, true, false]);
}

#[test]
fn an_all_infinite_path_is_infeasible_on_either_kind() {
    let ends = [(0, 1), (1, 2), (0, 2)];
    let capacities = [INFINITE, INFINITE, 1];
    for network in [
        Network::directed(3, &ends, &capacities, 0, 2),
        Network::undirected(3, &ends, &capacities, 0, 2),
    ] {
        let path = network.infinite_path();

        assert_eq!(path, [arc(0), arc(2)]);
        assert_eq!(network.instance().check_path(&path), Ok(()));
        assert_eq!(network.oracle(), None);
    }
}

#[test]
fn the_infinite_path_is_a_shortest_one() {
    let ends = [(0, 1), (1, 2), (2, 3), (0, 3)];
    let network = Network::directed(4, &ends, &[INFINITE; 4], 0, 3);

    assert_eq!(network.infinite_path(), [arc(6)]);
}

#[test]
fn an_undirected_infinite_path_may_run_against_its_edges() {
    let network = Network::undirected(3, &[(1, 0), (2, 1)], &[INFINITE, INFINITE], 0, 2);

    let path = network.infinite_path();

    assert_eq!(path, [arc(1), arc(3)]);
    assert_eq!(network.instance().check_path(&path), Ok(()));
}

#[test]
fn a_directed_infinite_path_the_wrong_way_is_not_infeasible() {
    let network = Network::directed(3, &[(2, 1), (1, 0)], &[INFINITE, INFINITE], 0, 2);

    let found = network.optimal();

    assert_eq!(found.value, 0);
    assert_eq!(found.closest_to_source, [true, false, false]);
    assert_eq!(found.closest_to_sink, [true, true, false]);
    assert!(!found.is_cut_unique);
}

/// Both residuals of such an edge stay infinite, so only a flow kept per edge can say
/// what it carries.
#[test]
fn an_undirected_infinite_edge_that_carries_flow_passes_its_checks() {
    let network = Network::undirected(4, &[(0, 1), (2, 1), (2, 3)], &[3, INFINITE, 2], 0, 3);

    let found = network.optimal();

    assert_eq!(found.value, 2);
    assert_eq!(found.flows, [2, -2, 2]);
    assert_passes_its_checks(&network);
}

#[test]
fn a_cut_avoids_an_infinite_edge_for_a_finite_one() {
    let found = path([INFINITE, 3]).optimal();

    assert_eq!(found.value, 3);
    assert_eq!(found.closest_to_source, [true, true, false]);
}

#[test]
fn a_later_solve_replaces_an_infinite_path() {
    let infeasible = path([INFINITE, INFINITE]);
    let feasible = path([4, 2]);
    let mut workspace = FlowWorkspace::new();

    assert_eq!(workspace.maximum_flow(&infeasible.instance()), FlowStatus::Infeasible);
    assert_eq!(workspace.infinite_path().len(), 2);
    assert_eq!(workspace.maximum_flow(&feasible.instance()), FlowStatus::Optimal);
    assert!(workspace.infinite_path().is_empty());
    assert_eq!(workspace.value(), 2);
}

#[test]
fn a_new_workspace_has_empty_results() {
    let workspace = FlowWorkspace::<i64>::new();

    assert!(workspace.flows().is_empty());
    assert_eq!(workspace.value(), 0);
    assert!(workspace.closest_to_source().is_empty());
    assert_eq!(workspace.phases(), 0);
}

#[test]
fn the_range_check_has_exact_boundaries() {
    let one_edge = |capacity: i64| Network::directed(2, &[(0, 1)], &[capacity], 0, 1);
    let two_edges = |first: i64, second: i64| Network::undirected(2, &[(0, 1), (0, 1)], &[first, second], 0, 1);

    assert_eq!(one_edge(LARGEST_TOTAL).optimal().value, LARGEST_TOTAL);
    assert_eq!(
        one_edge(LARGEST_TOTAL + 1).checked_instance().err(),
        Some(FlowError::Overflow)
    );
    assert_eq!(two_edges(LARGEST_TOTAL - 5, 5).optimal().value, LARGEST_TOTAL);
    assert_eq!(
        two_edges(LARGEST_TOTAL - 4, 5).checked_instance().err(),
        Some(FlowError::Overflow)
    );
}

#[test]
fn infinite_capacities_and_self_loops_do_not_count_towards_the_range() {
    let ends = [(0, 1), (0, 1), (0, 0)];
    let network = Network::directed(2, &ends, &[LARGEST_TOTAL, INFINITE, LARGEST_TOTAL + 1], 0, 2 - 1);

    assert!(network.checked_instance().is_ok());

    let ends = [(0, 1), (1, 2), (1, 1)];
    let network = Network::directed(3, &ends, &[INFINITE, LARGEST_TOTAL, INFINITE - 1], 0, 2);
    assert_eq!(network.optimal().value, LARGEST_TOTAL);
}

/// An undirected edge's residual reaches twice its capacity here.
#[test]
fn undirected_residuals_stay_exact_at_the_limit() {
    let capacity = LARGEST_TOTAL / 3;
    let ends = [(0, 1), (2, 1), (2, 3)];
    let network = Network::undirected(4, &ends, &[capacity; 3], 0, 3);

    assert_eq!(network.optimal().value, capacity);
    assert_passes_its_checks(&network);
}

#[test]
fn floats_follow_the_same_range_rule() {
    let parallel = |capacity: f64| Network::directed(2, &[(0, 1), (0, 1)], &[capacity; 2], 0, 1);

    let found = parallel(f64::MAX / 8.0).optimal();
    assert_eq!(found.value, f64::MAX / 4.0);

    assert_eq!(
        parallel(f64::MAX / 2.0).checked_instance().err(),
        Some(FlowError::Overflow)
    );
}

#[test]
fn bad_input_gives_each_error() {
    let graph = Digraph::from_edges(2, &[0, 1], &[1, 1]).unwrap();
    let (source, sink) = (node(0), node(1));

    assert_eq!(
        Instance::directed(&graph, &[1_i64], source, sink).err(),
        Some(FlowError::CapacityCount {
            expected: 2,
            capacities: 1
        })
    );
    assert_eq!(
        Instance::directed(&graph, &[1_i64, -1], source, sink).err(),
        Some(FlowError::InvalidCapacity { edge: edge(1) })
    );
    assert_eq!(
        Instance::directed(&graph, &[1.0, f64::NAN], source, sink).err(),
        Some(FlowError::InvalidCapacity { edge: edge(1) })
    );
    assert_eq!(
        Instance::directed(&graph, &[f64::NEG_INFINITY, 1.0], source, sink).err(),
        Some(FlowError::InvalidCapacity { edge: edge(0) })
    );
    assert_eq!(
        Instance::directed(&graph, &[1_i64, 1], source, node(2)).err(),
        Some(FlowError::UnknownNode { node: node(2) })
    );
    assert_eq!(
        Instance::directed(&graph, &[1_i64, 1], source, source).err(),
        Some(FlowError::SameTerminals { node: source })
    );

    let empty = Graph::from_edges(0, &[], &[]).unwrap();
    assert_eq!(
        Instance::<i64>::undirected(&empty, &[], source, source).err(),
        Some(FlowError::UnknownNode { node: source })
    );
}

#[test]
fn the_oracle_counts_the_minimum_cuts() {
    let summary = path([2, 2]).oracle().unwrap();

    assert_eq!(
        summary,
        CutSummary {
            value: 2,
            closest_to_source: vec![true, false, false],
            closest_to_sink: vec![true, true, false],
            count: 2,
        }
    );
    assert_eq!(diamond().oracle().unwrap().value, 2);
    assert_eq!(
        Network::undirected(2, &[(0, 1), (1, 0)], &[3_i64, 4], 0, 1)
            .oracle()
            .unwrap()
            .value,
        7
    );
}

#[test]
fn the_oracle_returns_nothing_if_every_cut_holds_an_infinite_edge() {
    assert_eq!(path([INFINITE, INFINITE]).oracle(), None);
}

#[test]
fn the_oracle_refuses_too_many_nodes() {
    let at_limit = Network::<i64>::directed(MAX_CUT_NODES, &[], &[], 0, 1);
    let past_limit = Network::<i64>::directed(MAX_CUT_NODES + 1, &[], &[], 0, 1);

    assert_eq!(at_limit.oracle().unwrap().count, 1 << (MAX_CUT_NODES - 2));
    assert_eq!(
        minimum_cut(&past_limit.instance()),
        Err(BruteForceError::TooManyCutNodes {
            nodes: MAX_CUT_NODES + 1
        })
    );
}

#[test]
fn violations_and_errors_explain_themselves() {
    let messages = [
        Violation::FlowCount { edges: 2, flows: 1 }.to_string(),
        Violation::InvalidFlow { edge: edge(1) }.to_string(),
        Violation::SelfLoop { edge: edge(1) }.to_string(),
        Violation::NegativeFlow { edge: edge(1) }.to_string(),
        Violation::OverCapacity { edge: edge(1) }.to_string(),
        Violation::FlowRange { node: node(1) }.to_string(),
        Violation::Unbalanced { node: node(1) }.to_string(),
        Violation::SideCount { nodes: 2, flags: 1 }.to_string(),
        Violation::SourceOutside.to_string(),
        Violation::SinkInside.to_string(),
        Violation::InfiniteCut { edge: edge(1) }.to_string(),
        Violation::CutValue.to_string(),
        Violation::UnknownArc { arc: arc(1) }.to_string(),
        Violation::BrokenPath { arc: arc(1) }.to_string(),
        Violation::FiniteArc { arc: arc(1) }.to_string(),
        Violation::PathEnds.to_string(),
        FlowError::CapacityCount {
            expected: 2,
            capacities: 1,
        }
        .to_string(),
        FlowError::InvalidCapacity { edge: edge(1) }.to_string(),
        FlowError::UnknownNode { node: node(1) }.to_string(),
        FlowError::SameTerminals { node: node(1) }.to_string(),
        FlowError::Overflow.to_string(),
        BruteForceError::TooManyCutNodes { nodes: 19 }.to_string(),
    ];

    assert_eq!(messages[0], "1 flows do not match 2 edges");
    assert_eq!(messages[6], "the flows at node 1 do not balance");
    assert_eq!(messages[20], "the capacities could overflow the cost type");
    assert_eq!(messages[21], "19 nodes exceed the limit of 18");
    let mut distinct = messages.to_vec();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), messages.len());
}

#[test]
fn lexicographic_parallel_capacities_can_overflow_before_cancellation() {
    let m = (1_i64 << 62) + 1;
    let graph = Digraph::from_edges(2, &[0; 3], &[1; 3]).unwrap();
    let capacities = [[0, m], [0, m], [1, -m]].map(campion_core::Lex::new);
    assert_eq!(
        Instance::directed(&graph, &capacities, node(0), node(1)).unwrap_err(),
        FlowError::Overflow
    );
}
