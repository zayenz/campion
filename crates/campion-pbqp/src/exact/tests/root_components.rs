//! Tests of the root split into independent components: generated
//! disconnected instances against brute force, with and without warm starts
//! and node limits, at one and several threads; interference parts under the
//! LAP clique bound, whose cliques can span components; budget stops, cutoffs
//! and infeasible components; and the configurations that never split.

use campion_core::{Lex, Limits, StopReason};

use super::portfolios::threads;
use super::*;

const UNSEEDED_LAP: Config = Config {
    seed: None,
    ..Config::DFS_BAB_WDEG_EDAC_LAP
};

/// Configurations whose DFS splits a stable root into components: both
/// branching modes and several orderings, with the RN seed and without, and
/// with RII, dead-end elimination, the alternating DAC root, improving
/// substitutions, bucket elimination, a local-search seed and the LAP clique
/// bound.
const SPLITTING: [Config; 13] = [
    Config::DFS_BAB,
    UNSEEDED[0],
    UNSEEDED[1],
    CONFIGS[9],
    Config::DFS_BAB_WDEG_EDAC,
    Config::DFS_BAB_WDEG_EDAC_RII,
    Config::DFS_BAB_WDEG_EDAC_DEE,
    Config::DFS_BAB_WDEG_EDAC_ALT,
    Config::DFS_BAB_WDEG_EDAC_SUBST,
    Config::DFS_BAB_WDEG_EDAC_BE,
    Config::DFS_BAB_WDEG_EDAC_LS,
    Config::DFS_BAB_WDEG_EDAC_LAP,
    UNSEEDED_LAP,
];

/// The LAP clique bound seeded and unseeded, in both branching modes, and on
/// AC*, which leaves the slot the most to add.
const CLIQUE_BOUNDS: [Config; 4] = [
    Config::DFS_BAB_WDEG_EDAC_LAP,
    UNSEEDED_LAP,
    Config {
        branching: Branching::DWay,
        ..UNSEEDED_LAP
    },
    Config {
        consistency: Consistency::AcStar,
        ..UNSEEDED_LAP
    },
];

/// The draw of one generated disconnected instance: each node's component
/// label and unary costs, and a cost matrix for each pair of nodes, used
/// only when both nodes share a label and the pair is joined.
#[derive(Debug, Clone)]
struct Disconnected {
    labels: Vec<usize>,
    unary: Vec<Vec<Option<i64>>>,
    joined: Vec<bool>,
    matrices: Vec<Vec<Option<i64>>>,
}

/// Two or three groups of three or four nodes, at most `MAX_NODES` in all,
/// and an isolated node or none, with their ids shuffled. Nodes have 2 or 3
/// options. Pairs within a group are joined with probability 0.85, so that
/// most groups are cliques, which R0 and RI leave whole. Costs run from −3
/// to 9, so the offset is often nonzero, and about one in ten is ∞.
const MAX_NODES: usize = 9;

fn cost() -> impl Strategy<Value = Option<i64>> {
    prop_oneof![9 => (-3..=9_i64).prop_map(Some), 1 => Just(None)]
}

fn disconnected() -> impl Strategy<Value = Disconnected> {
    (prop::collection::vec(3..=4_usize, 2..=3), 0..=1_usize)
        .prop_flat_map(|(sizes, isolated)| {
            let mut labels = Vec::new();
            for (label, &size) in sizes.iter().enumerate() {
                let room = MAX_NODES - isolated - labels.len();
                labels.extend(std::iter::repeat_n(label, size.min(room)));
            }
            labels.extend((0..isolated).map(|index| sizes.len() + index));
            let nodes = labels.len();
            (
                Just(labels).prop_shuffle(),
                prop::collection::vec(2..=3_usize, nodes),
                prop::collection::vec(prop::bool::weighted(0.85), nodes * (nodes - 1) / 2),
            )
        })
        .prop_flat_map(|(labels, sizes, joined)| {
            let unary: Vec<_> = sizes.iter().map(|&size| prop::collection::vec(cost(), size)).collect();
            let mut matrices = Vec::new();
            for first in 0..sizes.len() {
                for second in first + 1..sizes.len() {
                    matrices.push(prop::collection::vec(cost(), sizes[first] * sizes[second]));
                }
            }
            (Just(labels), unary, Just(joined), matrices)
        })
        .prop_map(|(labels, unary, joined, matrices)| Disconnected {
            labels,
            unary,
            joined,
            matrices,
        })
}

impl Disconnected {
    fn instance(&self) -> Instance<i64> {
        let to_cost = |cost: &Option<i64>| cost.unwrap_or(INF);
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = self
            .unary
            .iter()
            .map(|costs| builder.add_node(costs.iter().map(to_cost).collect()).unwrap())
            .collect();
        let mut pair = 0;
        for first in 0..nodes.len() {
            for second in first + 1..nodes.len() {
                if self.joined[pair] && self.labels[first] == self.labels[second] {
                    let rows = self.unary[first].len();
                    let cols = self.unary[second].len();
                    let costs = self.matrices[pair].iter().map(to_cost).collect();
                    let matrix = builder.add_matrix(rows, cols, costs).unwrap();
                    builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
                }
                pair += 1;
            }
        }
        builder.build().unwrap()
    }
}

/// The inputs of one generated solve: a warm start drawn among the finite
/// assignments, if `warm_start` picks one, a node limit and a thread count.
fn inputs_of(
    instance: &Instance<i64>,
    warm_start: Option<Index>,
    node_limit: Option<u64>,
    thread_count: usize,
) -> Inputs {
    let finite = finite_assignments(instance);
    let warm_start = warm_start
        .filter(|_| !finite.is_empty())
        .map(|index| index.get(&finite).assignment.clone());
    Inputs {
        warm_start,
        limits: Limits {
            time: None,
            nodes: node_limit,
        },
        threads: threads(thread_count),
        ..Inputs::default()
    }
}

/// Checks a solve of `instance` against its brute-force `optimum`: a solve
/// without a limit proves it, and a limited one claims nothing that brute
/// force contradicts, so it is never `Infeasible` on a feasible instance,
/// its solution's cost is the checker's, and its bound is at most the
/// optimum. A limited solve visits no more nodes than the limit allows.
fn check_against_brute_force(
    instance: &Instance<i64>,
    config: Config,
    inputs: &Inputs,
    optimum: Option<i64>,
) -> Result<(), TestCaseError> {
    let solved = solve(instance, config, inputs).unwrap();
    let outcome = &solved.report.outcome;
    if let Some(counts) = solved.components {
        prop_assert!(counts.proved <= counts.count, "{:?}", counts);
    }
    if inputs.limits.nodes.is_none() {
        prop_assert_eq!(proven_optimum(instance, outcome), optimum, "{:?}", config);
    } else {
        check_partial_claims(instance, outcome, optimum)?;
    }
    if let Some(limit) = inputs.limits.nodes {
        prop_assert!(solved.report.statistics.nodes <= limit, "{:?}", config);
    }
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    /// Every splitting configuration agrees with brute force on generated
    /// disconnected instances, sequentially and in parallel, with and
    /// without a warm start and a node limit.
    #[test]
    fn disconnected_instances_agree_with_brute_force(
        draw in disconnected(),
        warm_start in prop::option::of(any::<Index>()),
        node_limit in prop::option::of(1..=40_u64),
        threads in 1..=3_usize,
    ) {
        let instance = draw.instance();
        let optimum = optimum(&instance);
        let inputs = inputs_of(&instance, warm_start, node_limit, threads);
        for config in SPLITTING {
            check_against_brute_force(&instance, config, &inputs, optimum)?;
        }
    }
}

/// Nodes that share registers: per node, the cost of spilling, option 0, and
/// then of each register, and per pair of nodes, what sharing a register
/// costs them.
#[derive(Debug, Clone)]
struct RegisterPart {
    costs: Vec<Vec<i64>>,
    sharing: Vec<i64>,
}

/// Three or four nodes with one or two registers. Most pairs interfere, so
/// that the part holds cliques, and a cost on the others opens a gap that no
/// bound sees at the root.
fn register_part() -> impl Strategy<Value = RegisterPart> {
    let spill = prop_oneof![9 => 1..=12_i64, 1 => Just(INF)];
    let sharing = prop_oneof![2 => Just(INF), 1 => 0..=9_i64];
    (3..=4_usize, 1..=2_usize)
        .prop_flat_map(move |(nodes, registers)| {
            let costs = (spill.clone(), prop::collection::vec(0..=2_i64, registers))
                .prop_map(|(spill, registers)| std::iter::once(spill).chain(registers).collect());
            (
                prop::collection::vec(costs, nodes),
                prop::collection::vec(sharing.clone(), nodes * (nodes - 1) / 2),
            )
        })
        .prop_map(|(costs, sharing)| RegisterPart { costs, sharing })
}

/// The instance of `parts`, with their nodes numbered part after part. If
/// `spans`, every node has one more option, which costs it ∞, and every two
/// nodes forbid each other's: the parts still fall apart, but their nodes
/// form cliques together.
fn register_parts(parts: &[RegisterPart], spans: bool) -> Instance<i64> {
    let mut builder = Instance::builder();
    let mut nodes: Vec<(usize, NodeId, usize)> = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        for costs in &part.costs {
            let mut costs = costs.clone();
            costs.extend(spans.then_some(INF));
            let size = costs.len();
            nodes.push((index, builder.add_node(costs).unwrap(), size));
        }
    }
    let mut sharing: Vec<_> = parts.iter().map(|part| part.sharing.iter()).collect();
    for (position, &(part, first, rows)) in nodes.iter().enumerate() {
        for &(other_part, second, cols) in &nodes[position + 1..] {
            let shared = (part == other_part).then(|| *sharing[part].next().unwrap());
            if shared.is_none() && !spans {
                continue;
            }
            let costs = (0..rows * cols)
                .map(|entry| match (entry / cols, entry % cols) {
                    (row, col) if spans && row + 1 == rows && col + 1 == cols => INF,
                    (row, col) if row == col && row > 0 => shared.unwrap_or(0),
                    _ => 0,
                })
                .collect();
            let matrix = builder.add_matrix(rows, cols, costs).unwrap();
            builder.add_edge(first, second, matrix).unwrap();
        }
    }
    builder.build().unwrap()
}

/// The brute-force optimum of `parts` and an assignment that attains it, or
/// `None` if one of them is infeasible. No live option of a part conflicts
/// with another part, so each is solved on its own.
fn parts_optimum(parts: &[RegisterPart]) -> Option<(i64, Assignment)> {
    let mut optimum = (0, Vec::new());
    for part in parts {
        let instance = register_parts(std::slice::from_ref(part), false);
        let report = brute_force::solve(&instance, Limits::default()).unwrap();
        let solution = report.outcome.solution()?;
        optimum.0 += solution.cost();
        optimum.1.extend(solution.assignment());
    }
    Some(optimum)
}

/// The warm start of a generated solve of register parts.
#[derive(Debug, Clone)]
enum Start {
    Cold,
    Optimal,
    /// The optimum but for one node that spills, which costs little more and
    /// so leaves a tight cutoff.
    OneSpilled(Index),
}

fn start() -> impl Strategy<Value = Start> {
    prop_oneof![
        1 => Just(Start::Cold),
        1 => Just(Start::Optimal),
        2 => any::<Index>().prop_map(Start::OneSpilled),
    ]
}

proptest! {
    #![proptest_config(property_config())]

    /// The LAP clique bound agrees with brute force on parts that each hold
    /// cliques, and on cliques that span the parts, sequentially and in
    /// parallel, with and without an assumption, a warm start and a node
    /// limit. An interrupted solve claims no more than the optimum and no less
    /// than the root alone, and an observer hears no bound above the optimum.
    #[test]
    fn clique_bounds_of_disconnected_parts_agree_with_brute_force(
        parts in prop::collection::vec(register_part(), 2..=4),
        spans in any::<bool>(),
        assumed in prop::option::of((any::<Index>(), any::<Index>(), any::<Index>())),
        start in start(),
        node_limit in prop::option::of(1..=30_u64),
        thread_count in 1..=3_usize,
    ) {
        let instance = register_parts(&parts, spans);
        let mut restricted = parts.clone();
        let assumptions: Vec<Decision> = assumed
            .map(|(part, node, option)| {
                let part = part.index(parts.len());
                let node = node.index(parts[part].costs.len());
                let costs = &mut restricted[part].costs[node];
                let option = option.index(costs.len());
                for (_, cost) in costs.iter_mut().enumerate().filter(|&(other, _)| other != option) {
                    *cost = INF;
                }
                let earlier: usize = parts[..part].iter().map(|part| part.costs.len()).sum();
                Decision::Assign { node: NodeId::new(earlier + node), option }
            })
            .into_iter()
            .collect();
        let best = parts_optimum(&restricted);
        let optimum = best.as_ref().map(|&(cost, _)| cost);
        let warm_start = match (best, start) {
            (None, _) | (_, Start::Cold) => None,
            (Some((_, assignment)), Start::Optimal) => Some(assignment),
            (Some((_, mut assignment)), Start::OneSpilled(node)) => {
                *node.get_mut(&mut assignment) = 0;
                let restricted = register_parts(&restricted, spans);
                Some(assignment).filter(|assignment| restricted.recompute_cost(assignment).is_ok())
            }
        };
        let inputs = Inputs {
            warm_start,
            assumptions,
            limits: Limits { time: None, nodes: node_limit },
            threads: threads(thread_count),
            ..Inputs::default()
        };
        let root_only = Inputs {
            limits: Limits { time: None, nodes: Some(1) },
            ..inputs.clone()
        };
        for config in CLIQUE_BOUNDS {
            check_against_brute_force(&instance, config, &inputs, optimum)?;
            let mut progress = Progress::default();
            let solved = solve_observed(&instance, config, &inputs, &mut progress).unwrap();
            for bound in progress.bounds {
                prop_assert!(optimum.is_none_or(|optimum| bound <= optimum), "{} under {:?}", bound, config);
            }
            let root = solve(&instance, config, &root_only).unwrap();
            let bounds = (root.report.outcome.bound(), solved.report.outcome.bound());
            if let (Some(root), Some(bound)) = bounds {
                prop_assert!(root <= bound, "{} falls to {} under {:?}", root, bound, config);
            }
        }
    }
}

/// Fixing a component can move cost of the later ones into c₀, which the
/// clique slot over them then no longer holds. The last part here gives up
/// its slot so under a cutoff one spill above the optimum, and counting the
/// old slot on top would lift a bound above the optimum.
#[test]
fn a_fixing_moves_the_slot_of_later_components_into_the_constant() {
    let part = |costs: [[i64; 2]; 3], sharing: [i64; 3]| RegisterPart {
        costs: costs.map(Vec::from).into(),
        sharing: sharing.into(),
    };
    let parts = [
        part([[1, 0], [1, 0], [1, 0]], [INF, INF, 1]),
        part([[1, 1], [2, 0], [1, 0]], [1, 1, INF]),
        part([[1, 0], [1, 0], [INF, 0]], [INF, INF, INF]),
        part([[1, 1], [8, 0], [1, 0]], [INF, INF, INF]),
    ];
    let instance = register_parts(&parts, false);
    let (optimum, assignment) = parts_optimum(&parts).unwrap();
    for spilled in 0..assignment.len() {
        let mut warm_start = assignment.clone();
        warm_start[spilled] = 0;
        if instance.recompute_cost(&warm_start).is_err() {
            continue;
        }
        let inputs = Inputs {
            warm_start: Some(warm_start),
            ..Inputs::default()
        };
        for config in CLIQUE_BOUNDS {
            let mut progress = Progress::default();
            let solved = solve_observed(&instance, config, &inputs, &mut progress).unwrap();
            assert_eq!(proven_optimum(&instance, &solved.report.outcome), Some(optimum));
            assert!(
                progress.bounds.iter().all(|&bound| bound <= optimum),
                "{:?} above {optimum} with node {spilled} spilled under {config:?}",
                progress.bounds
            );
        }
    }
}

/// On several threads each component's search leaves room for the slots of
/// the others but not for its own, which would close it before its optimum.
#[test]
fn parallel_components_keep_their_own_slot_in_the_budget() {
    let clique = |spills: [i64; 3]| RegisterPart {
        costs: spills.map(|spill| vec![spill, 0]).into(),
        sharing: vec![INF; 3],
    };
    let parts = [clique([4, 5, 1]), clique([1; 3]), clique([1; 3])];
    let instance = register_parts(&parts, false);
    for config in CLIQUE_BOUNDS {
        for count in 1..=3 {
            let inputs = Inputs {
                threads: threads(count),
                ..Inputs::default()
            };
            let solved = solve(&instance, config, &inputs).unwrap();
            assert_eq!(
                proven_optimum(&instance, &solved.report.outcome),
                Some(9),
                "{config:?} on {count} threads"
            );
        }
    }
}

/// Propagation inside a component can lower the clique slot by more than it
/// raises c₀. The root's bound still holds, so no node limit reports less.
#[test]
fn no_node_limit_reports_a_bound_below_the_root() {
    let part = |costs: &[&[i64]], sharing: &[i64]| RegisterPart {
        costs: costs.iter().map(|&costs| costs.to_vec()).collect(),
        sharing: sharing.to_vec(),
    };
    let parts = [
        part(&[&[1, 0], &[1, 0], &[1, 0]], &[INF; 3]),
        part(&[&[8, 1, 0], &[9, 1, 1], &[12, 1, 0], &[8, 0, 0]], &[INF; 6]),
        part(&[&[2, 1], &[3, 0], &[4, 1], &[7, 2]], &[INF, INF, INF, 4, INF, INF]),
    ];
    let instance = register_parts(&parts, true);
    for config in CLIQUE_BOUNDS {
        for count in 1..=3 {
            let bound = |nodes| {
                let inputs = Inputs {
                    threads: threads(count),
                    ..limited(None, nodes)
                };
                solve(&instance, config, &inputs).unwrap().report.outcome.bound()
            };
            let root = bound(1);
            assert!(root.is_some());
            for nodes in 2..=40 {
                assert!(bound(nodes) >= root, "{config:?} on {count} threads at {nodes} nodes");
            }
        }
    }
}

/// One component of an instance: the unary costs of its nodes, and its edges
/// as pairs of its own node indices with row-major cost matrices.
struct Part<C> {
    unary: Vec<Vec<C>>,
    edges: Vec<(usize, usize, Vec<C>)>,
}

impl<C: Cost + Copy + 'static> Part<C> {
    /// The instance of this part alone.
    fn instance(&self) -> Instance<C> {
        disjoint(std::slice::from_ref(self))
    }
}

/// The instance whose components are `parts`, with their nodes numbered
/// part after part.
fn disjoint<C: Cost + Copy + 'static>(parts: &[Part<C>]) -> Instance<C> {
    let mut builder = Instance::builder();
    for part in parts {
        let nodes: Vec<NodeId> = part
            .unary
            .iter()
            .map(|costs| builder.add_node(costs.clone()).unwrap())
            .collect();
        for (first, second, costs) in &part.edges {
            let matrix = builder
                .add_matrix(part.unary[*first].len(), part.unary[*second].len(), costs.clone())
                .unwrap();
            builder.add_edge(nodes[*first], nodes[*second], matrix).unwrap();
        }
    }
    builder.build().unwrap()
}

/// A triangle of two-option nodes, each with the unary costs `unary`,
/// whose edges all have the row-major matrix `matrix`.
fn triangle<C: Cost + Copy>(unary: [C; 2], matrix: [C; 4]) -> Part<C> {
    Part {
        unary: vec![unary.to_vec(); 3],
        edges: [(0, 1), (1, 2), (0, 2)]
            .map(|(first, second)| (first, second, matrix.to_vec()))
            .to_vec(),
    }
}

/// A triangle that wants its options to differ but has only two, so two of
/// its nodes agree: on option 0 for 3, its optimum, or on option 1 for 4.
fn odd_triangle(unary: i64) -> Part<i64> {
    triangle([unary, unary], [3, 0, 0, 4])
}

/// A triangle that wants its options equal, at no cost.
fn even_triangle() -> Part<i64> {
    triangle([0, 0], [0, 3, 3, 0])
}

/// Three odd triangles, whose first node's unary costs of −7 make the
/// offset −7: the optimum is 3 · 3 − 7 = 2. The root's c₀ is 0, so each
/// triangle adds its own optimum of 3 to it.
fn three_odd_triangles() -> Instance<i64> {
    let mut first = odd_triangle(0);
    first.unary[0] = vec![-7, -7];
    disjoint(&[first, odd_triangle(0), odd_triangle(0)])
}

/// An assignment of [`three_odd_triangles`] that costs one more than the
/// optimum: its last triangle agrees on option 1.
const ONE_ABOVE: [usize; 9] = [0, 0, 1, 0, 0, 1, 1, 1, 0];

/// Returns the inputs with `warm_start` and a limit of `nodes`.
fn limited(warm_start: Option<&[usize]>, nodes: u64) -> Inputs {
    Inputs {
        warm_start: warm_start.map(<[usize]>::to_vec),
        limits: Limits {
            time: None,
            nodes: Some(nodes),
        },
        ..Inputs::default()
    }
}

/// The node limits from 1 to 400 under which `config` stops, with its result.
fn stopped_solves(instance: &Instance<i64>, config: Config, warm_start: Option<&[usize]>) -> Vec<(u64, Solved<i64>)> {
    let optimum = optimum(instance);
    (1..=400)
        .map(|nodes| (nodes, solve(instance, config, &limited(warm_start, nodes)).unwrap()))
        .inspect(|(_, solved)| assert_claims_hold(instance, &solved.report.outcome, optimum))
        .filter(|(_, solved)| solved.stop == StopReason::NodeLimit)
        .collect()
}

/// A tight warm start, a nonzero offset and a node limit inside the second
/// component: the result is the warm start or better, with the root's c₀
/// plus the first component's optimum as its bound, and never infeasible.
#[test]
fn a_budget_stop_is_never_infeasible() {
    let instance = three_odd_triangles();
    assert_eq!(instance.offset(), -7);
    assert_eq!(optimum(&instance), Some(2));
    assert_eq!(instance.recompute_cost(&ONE_ABOVE.to_vec()), Ok(3));
    let in_second: Vec<_> = stopped_solves(&instance, Config::DFS_BAB, Some(&ONE_ABOVE))
        .into_iter()
        .filter(|(_, solved)| solved.components.is_some_and(|counts| counts.proved == 1))
        .collect();
    let (_, first) = in_second.first().expect("some limit stops in the second component");
    // The first limit stops the second component before its first node.
    assert_eq!(first.report.outcome.bound(), Some(3 - 7));
    for (nodes, solved) in &in_second {
        let outcome = &solved.report.outcome;
        assert_eq!(outcome.status(), Status::Feasible, "at {nodes} nodes");
        assert!(outcome.solution().unwrap().cost() <= 3, "at {nodes} nodes");
        assert!(outcome.bound() >= Some(3 - 7), "at {nodes} nodes");
        assert_eq!(solved.components, Some(ComponentCounts { count: 3, proved: 1 }));
    }
}

/// An optimal warm start leaves the odd triangle no budget to beat, so its
/// search ends in a cutoff, and the incumbent is proved optimal.
#[test]
fn a_cutoff_under_the_incumbent_proves_it_optimal() {
    let instance = disjoint(&[odd_triangle(-1), even_triangle()]);
    let warm_start = vec![0, 0, 1, 1, 1, 1];
    let cost = instance.recompute_cost(&warm_start).unwrap();
    assert_eq!(optimum(&instance), Some(cost));
    let inputs = Inputs {
        warm_start: Some(warm_start),
        ..Inputs::default()
    };
    let solved = solve(&instance, Config::DFS_BAB, &inputs).unwrap();
    assert_eq!(solved.report.outcome.status(), Status::Optimal);
    assert_eq!(solved.report.outcome.solution().unwrap().cost(), cost);
    let counts = solved.components.unwrap();
    assert_eq!(counts.count, 2);
    assert!(counts.proved >= 1);
}

/// Returns a triangle of `options`-option nodes with costs from 0 to 9 that
/// `seed` picks.
fn seeded_triangle(options: usize, seed: u64) -> Part<i64> {
    let mut next = seeded_costs(seed);
    let unary = (0..3).map(|_| (0..options).map(|_| next(10)).collect()).collect();
    let edges = [(0, 1), (1, 2), (0, 2)]
        .map(|(first, second)| (first, second, (0..options * options).map(|_| next(10)).collect()))
        .to_vec();
    Part { unary, edges }
}

/// Returns a generator of the costs that `seed` picks, each from 0 to below
/// the count it is called with.
fn seeded_costs(seed: u64) -> impl FnMut(u64) -> i64 {
    let step = |state: u64| {
        state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407)
    };
    let mut state = step(seed);
    move |count| {
        state = step(state);
        i64::try_from((state >> 33) % count).unwrap()
    }
}

/// Returns a clique of four nodes with three registers that forbid each other
/// and an expensive spill, and two nodes beside it that dislike sharing a
/// register with it and with each other, with costs that `seed` picks: a part
/// that the LAP clique bound does not prove at its root.
fn seeded_clique(seed: u64) -> Part<i64> {
    const NODES: usize = 6;
    const OPTIONS: usize = 4;
    let mut next = seeded_costs(seed);
    let unary = (0..NODES)
        .map(|_| {
            let mut costs: Vec<i64> = (0..OPTIONS).map(|_| next(3)).collect();
            costs[0] = 6 + next(6);
            costs
        })
        .collect();
    let mut edges = Vec::new();
    for first in 0..NODES {
        for second in first + 1..NODES {
            let shared = if second < 4 { INF } else { 2 };
            let costs = (0..OPTIONS * OPTIONS)
                .map(|entry| match (entry / OPTIONS, entry % OPTIONS) {
                    (row, col) if row == col && row > 0 => shared,
                    _ => next(4),
                })
                .collect();
            edges.push((first, second, costs));
        }
    }
    Part { unary, edges }
}

/// Under the LAP clique bound, a union of parts that each need search takes at
/// most the nodes of the parts alone and one per fixing, not their product,
/// on one thread, and no more than the parts alone on several, with the same
/// result at every thread count above one.
#[test]
fn clique_bound_nodes_add_up_over_the_components() {
    let run = |instance: &Instance<i64>, count| {
        let inputs = Inputs {
            threads: threads(count),
            ..Inputs::default()
        };
        let solved = solve(instance, UNSEEDED_LAP, &inputs).unwrap();
        let found = proven_optimum(instance, &solved.report.outcome).unwrap();
        (found, solved.report.statistics.nodes, solved.components)
    };
    let parts: Vec<_> = [1, 4, 11, 27].map(seeded_clique).into();
    let alone: Vec<(i64, u64)> = parts
        .iter()
        .map(|part| {
            let instance = part.instance();
            let (found, nodes, _) = run(&instance, 1);
            assert_eq!(Some(found), optimum(&instance));
            assert!(nodes >= 15, "each part needs search: {nodes} nodes");
            (found, nodes)
        })
        .collect();
    for count in 2..=parts.len() {
        let instance = disjoint(&parts[..count]);
        let optimum: i64 = alone[..count].iter().map(|&(found, _)| found).sum();
        let sum: u64 = alone[..count].iter().map(|&(_, nodes)| nodes).sum();
        let split = Some(ComponentCounts {
            count: count as u32,
            proved: count as u32,
        });

        let (found, nodes, components) = run(&instance, 1);
        assert_eq!((found, components), (optimum, split));
        let fixings = count as u64 - 1;
        assert!(nodes <= sum + fixings, "{count} parts: {nodes} nodes against {sum}");
        let unsplit = Inputs {
            discrepancy_limit: Some(u64::MAX),
            ..Inputs::default()
        };
        let whole = solve(&instance, UNSEEDED_LAP, &unsplit).unwrap();
        assert_eq!(proven_optimum(&instance, &whole.report.outcome), Some(optimum));
        assert!(whole.report.statistics.nodes > 2 * (sum + fixings), "{count} parts");

        let parallel = run(&instance, 2);
        assert_eq!((parallel.0, parallel.2), (optimum, split));
        assert!(parallel.1 <= sum, "{count} parts: {} nodes against {sum}", parallel.1);
        for threads in [3, 8] {
            assert_eq!(run(&instance, threads), parallel, "{count} parts on {threads} threads");
        }
    }
}

/// A node limit inside a component leaves the LAP clique bound with a lower
/// bound between the optimum and the sum of the optima of the proved
/// components and the root bounds of the others.
#[test]
fn an_interrupted_clique_bound_covers_the_unsearched_components() {
    let parts = [1, 4, 11].map(seeded_clique);
    let instance = disjoint(&parts);
    let floors = [0, 1, 2, 3].map(|proved| {
        let bounds = parts.iter().enumerate().map(|(index, part)| {
            let part = part.instance();
            if index < proved {
                return optimum(&part).unwrap();
            }
            let root = solve(&part, UNSEEDED_LAP, &limited(None, 1)).unwrap();
            root.report.outcome.bound().unwrap()
        });
        bounds.sum::<i64>()
    });
    assert!(floors.is_sorted_by(|lower, higher| lower < higher), "{floors:?}");
    let mut stopped = [0; 3];
    for nodes in 1..=60 {
        let solved = solve(&instance, UNSEEDED_LAP, &limited(None, nodes)).unwrap();
        let Some(counts) = solved.components.filter(|_| solved.stop == StopReason::NodeLimit) else {
            continue;
        };
        let proved = counts.proved as usize;
        let bound = solved.report.outcome.bound().unwrap();
        assert!(
            (floors[proved]..=floors[3]).contains(&bound),
            "{bound} outside {floors:?} at {nodes} nodes"
        );
        stopped[proved] += 1;
    }
    assert!(stopped.iter().all(|&count| count > 0), "{stopped:?}");
}

/// Sixteen triangles of four-option nodes, 2⁹⁶ assignments in all, are each
/// solved on their own.
#[test]
fn easy_components_beyond_two_to_the_thirty_are_proved_optimal() {
    let parts: Vec<_> = (0..16).map(|seed| seeded_triangle(4, seed)).collect();
    let expected: i64 = parts.iter().map(|part| optimum(&part.instance()).unwrap()).sum();
    let instance = disjoint(&parts);
    let solved = solve_default(&instance, CONFIGS[0]);
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), Some(expected));
    assert_eq!(solved.components, Some(ComponentCounts { count: 16, proved: 16 }));
    assert!(solved.report.statistics.nodes < 10_000);
}

/// Nodes with one finite option leave no component to search.
#[test]
fn an_all_fixed_instance_has_no_components() {
    let fixed = Part {
        unary: vec![vec![2, INF], vec![INF, -1], vec![INF, INF, 4]],
        edges: vec![(0, 1, vec![1, 2, 3, 4]), (1, 2, vec![0, 0, 0, 5, 6, 7])],
    };
    let instance = fixed.instance();
    // Without a seed, which would leave nothing cheaper and fail the root.
    let solved = solve_default(&instance, CONFIGS[0]);
    assert_eq!(
        proven_optimum(&instance, &solved.report.outcome),
        Some(2 - 1 + 4 + 2 + 7)
    );
    assert_eq!(solved.components, Some(ComponentCounts { count: 0, proved: 0 }));
}

/// A five-cycle that must alternate two options, which arc consistency
/// cannot refute, beside an easy triangle: the solve is infeasible.
#[test]
fn an_infeasible_component_makes_the_solve_infeasible() {
    let cycle = || Part {
        unary: vec![vec![0, 1]; 5],
        edges: (0..5)
            .map(|node| (node, (node + 1) % 5, vec![INF, 0, 0, INF]))
            .collect(),
    };
    for parts in [[cycle(), odd_triangle(0)], [odd_triangle(0), cycle()]] {
        let instance = disjoint(&parts);
        assert_eq!(optimum(&instance), None);
        let solved = solve_default(&instance, Config::DFS_BAB);
        assert_eq!(solved.report.outcome.status(), Status::Infeasible);
        assert!(
            solved
                .components
                .is_some_and(|counts| counts.count == 2 && counts.proved >= 1)
        );
    }
}

/// A limit inside the last component, with every component witnessed by
/// the warm start, gives the warm start or better and a bound above the
/// first two components' optima; without an incumbent, a limit inside the
/// first component gives `Unknown` with a bound.
#[test]
fn limit_stops_with_and_without_witnesses() {
    let instance = three_odd_triangles();
    let in_last: Vec<_> = stopped_solves(&instance, Config::DFS_BAB, Some(&ONE_ABOVE))
        .into_iter()
        .filter(|(_, solved)| solved.components.is_some_and(|counts| counts.proved == 2))
        .collect();
    assert!(!in_last.is_empty(), "some limit stops in the last component");
    for (nodes, solved) in &in_last {
        let outcome = &solved.report.outcome;
        assert_eq!(outcome.status(), Status::Feasible, "at {nodes} nodes");
        assert!(outcome.bound() >= Some(6 - 7), "at {nodes} nodes");
    }

    let unseeded = CONFIGS[0];
    let in_first: Vec<_> = stopped_solves(&instance, unseeded, None)
        .into_iter()
        .filter(|(_, solved)| solved.components.is_some_and(|counts| counts.proved == 0))
        .collect();
    assert!(!in_first.is_empty(), "some limit stops in the first component");
    for (nodes, solved) in &in_first {
        let outcome = &solved.report.outcome;
        assert_eq!(outcome.status(), Status::Unknown, "at {nodes} nodes");
        assert!(outcome.bound().is_some_and(|bound| bound <= 2), "at {nodes} nodes");
    }
}

/// Three triangles of three-option nodes and an isolated node.
fn three_seeded_triangles() -> Instance<i64> {
    let isolated = Part {
        unary: vec![vec![-2, 5]],
        edges: Vec::new(),
    };
    disjoint(&[
        seeded_triangle(3, 1),
        isolated,
        seeded_triangle(3, 2),
        seeded_triangle(3, 3),
    ])
}

/// One thread repeats itself, and every thread count above one gives the
/// same result, node counts included, with and without a node limit. Every
/// finished solve proves the brute-force optimum.
#[test]
fn sequential_and_parallel_composition_are_deterministic() {
    let instance = three_seeded_triangles();
    let optimum = optimum(&instance);
    for nodes in [None, Some(5), Some(12), Some(40)] {
        let inputs = |count| Inputs {
            limits: Limits { time: None, nodes },
            threads: threads(count),
            ..Inputs::default()
        };
        // Everything but the elapsed time.
        let run = |count| {
            let solved = solve(&instance, CONFIGS[9], &inputs(count)).unwrap();
            assert_claims_hold(&instance, &solved.report.outcome, optimum);
            if nodes.is_none() {
                assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum);
            }
            assert!(solved.components.is_some_and(|counts| counts.count == 3));
            let report = solved.report;
            (report.outcome, report.statistics.nodes, solved.stop, solved.components)
        };
        assert_eq!(run(1), run(1), "under {nodes:?}");
        let parallel = run(2);
        for count in [4, 8] {
            assert_eq!(run(count), parallel, "{count} threads under {nodes:?}");
        }
    }
}

/// With many more components than threads, so that each thread searches
/// several in an order that depends on the thread count, every splitting
/// configuration gives the same result at every thread count above one,
/// node counts included, with and without a node limit, and a finished
/// solve proves the sum of the components' optima.
#[test]
fn many_components_agree_at_every_thread_count_above_one() {
    let parts: Vec<_> = (0..24)
        .zip([3, 4].into_iter().cycle())
        .map(|(seed, options)| seeded_triangle(options, seed))
        .collect();
    let expected: i64 = parts.iter().map(|part| optimum(&part.instance()).unwrap()).sum();
    let instance = disjoint(&parts);
    for config in SPLITTING {
        for nodes in [None, Some(30), Some(200)] {
            let run = |count| {
                let inputs = Inputs {
                    limits: Limits { time: None, nodes },
                    threads: threads(count),
                    ..Inputs::default()
                };
                let solved = solve(&instance, config, &inputs).unwrap();
                if nodes.is_none() {
                    assert_eq!(proven_optimum(&instance, &solved.report.outcome), Some(expected));
                }
                let report = solved.report;
                (report.outcome, report.statistics.nodes, solved.stop, solved.components)
            };
            let parallel = run(2);
            for count in [3, 4, 8] {
                assert_eq!(run(count), parallel, "{config:?} on {count} threads under {nodes:?}");
            }
        }
    }
}

/// An assumption on a component's node restricts the optimum to the
/// assignments that satisfy it, and one that conflicts with a node that has
/// one finite option fails the root before any split.
#[test]
fn assumptions_restrict_the_components() {
    let instance = three_seeded_triangles();
    let assumption = Decision::Assign {
        node: NodeId::new(5),
        option: 2,
    };
    let restricted = finite_assignments(&instance)
        .into_iter()
        .filter(|priced| priced.assignment[5] == 2)
        .map(|priced| priced.cost.plus(instance.offset()))
        .min();
    let inputs = Inputs {
        assumptions: vec![assumption],
        ..Inputs::default()
    };
    let solved = solve(&instance, Config::DFS_BAB, &inputs).unwrap();
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), restricted);
    assert_eq!(solved.report.outcome.solution().unwrap().assignment()[5], 2);
    assert!(solved.components.is_some());

    let mut fixed = odd_triangle(0);
    fixed.unary.push(vec![1, INF]);
    let instance = disjoint(&[fixed, odd_triangle(0)]);
    let inputs = Inputs {
        assumptions: vec![Decision::Assign {
            node: NodeId::new(3),
            option: 1,
        }],
        ..Inputs::default()
    };
    let solved = solve(&instance, Config::DFS_BAB, &inputs).unwrap();
    assert_eq!(solved.report.outcome.status(), Status::Infeasible);
    assert_eq!(solved.components, None);
}

/// Records the solutions it receives, and stops the solve at the first.
#[derive(Default)]
struct StopAtFirst {
    solutions: Vec<(i64, Vec<usize>)>,
}

impl Observer<i64> for StopAtFirst {
    fn on_solution(&mut self, cost: i64, assignment: &[usize]) -> ControlFlow<()> {
        self.solutions.push((cost, assignment.to_vec()));
        ControlFlow::Break(())
    }
}

/// An observer that stops at the first solution stops the whole solve, and
/// receives only complete assignments that the checker prices as reported.
#[test]
fn an_observer_stops_the_whole_solve() {
    let instance = disjoint(&[seeded_triangle(3, 4), seeded_triangle(3, 5), seeded_triangle(4, 6)]);
    for count in [1, 2] {
        let inputs = Inputs {
            threads: threads(count),
            ..Inputs::default()
        };
        let mut observer = StopAtFirst::default();
        let solved = solve_observed(&instance, CONFIGS[0], &inputs, &mut observer).unwrap();
        assert_eq!(observer.solutions.len(), 1, "on {count} threads");
        for (cost, assignment) in &observer.solutions {
            assert_eq!(instance.recompute_cost(assignment), Ok(*cost));
        }
        if count == 1 {
            assert_eq!(solved.stop, StopReason::External);
            assert_eq!(solved.report.outcome.status(), Status::Feasible);
        }
    }
}

/// The configurations and solves that keep the root whole report no
/// components.
#[test]
fn unsplit_solves_report_no_components() {
    let instance = three_odd_triangles();
    assert!(solve_default(&instance, Config::DFS_BAB).components.is_some());
    for config in [
        Config::HBFS_WDEG_EDAC,
        Config::DFS_BAB_WDEG_EDAC_LUBY,
        Config::DFS_BAB_WDEG_VAC,
        Config {
            vac: Config::DFS_BAB_WDEG_VAC.vac,
            ..Config::DFS_BAB_WDEG_EDAC_LAP
        },
        Config {
            strategy: Config::DFS_BAB_WDEG_EDAC_LUBY.strategy,
            ..Config::DFS_BAB_WDEG_EDAC_LAP
        },
        Config {
            symmetry: true,
            ..Config::DFS_BAB_WDEG_EDAC_LAP
        },
    ] {
        assert_eq!(solve_default(&instance, config).components, None, "{config:?}");
    }
    let limited = Inputs {
        discrepancy_limit: Some(100),
        ..Inputs::default()
    };
    for config in [Config::DFS_BAB, Config::DFS_BAB_WDEG_EDAC_LAP] {
        assert_eq!(solve(&instance, config, &limited).unwrap().components, None);
    }
    let several = Inputs {
        threads: threads(4),
        ..Inputs::default()
    };
    let solved = solve_portfolio(&instance, &Portfolio::default(), &several).unwrap();
    assert_eq!(solved.components, None);

    let to_f64 = |part: Part<i64>| Part {
        unary: part
            .unary
            .iter()
            .map(|costs| costs.iter().map(|&cost| cost as f64).collect())
            .collect(),
        edges: part
            .edges
            .into_iter()
            .map(|(first, second, costs)| (first, second, costs.into_iter().map(|cost| cost as f64).collect()))
            .collect(),
    };
    let instance = disjoint(&[to_f64(odd_triangle(0)), to_f64(odd_triangle(1))]);
    assert_eq!(solve_default(&instance, Config::DFS_BAB).components, None);
}

/// A lexicographic instance splits and proves the brute-force optimum.
#[test]
fn a_lexicographic_instance_splits() {
    let lex = |costs: [[i64; 2]; 4]| costs.map(Lex::new);
    let first = triangle(
        [Lex::new([0, 1]), Lex::new([0, 0])],
        lex([[1, 0], [0, 0], [0, 0], [0, 5]]),
    );
    let second = triangle(
        [Lex::new([0, 0]), Lex::new([0, 2])],
        lex([[0, 3], [0, 0], [0, 0], [1, -1]]),
    );
    let instance = disjoint(&[first, second]);
    let solved = solve_default(&instance, Config::DFS_BAB);
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum(&instance));
    assert!(solved.components.is_some_and(|counts| counts.count == 2));
}

/// The shrunk instance on which a component search, without its pruning
/// scope, pruned options of the other component against its own best cost
/// and reported 6 for an optimum of 5.
#[test]
fn a_component_never_prunes_another() {
    let triangle = Part::<i64> {
        unary: vec![vec![0, 0], vec![0, 0], vec![0, 0], vec![1, 0]],
        edges: vec![
            (1, 2, vec![0, 0, 0, -1]),
            (1, 3, vec![0, 0, 0, 1]),
            (2, 3, vec![4, 0, 0, 0]),
        ],
    };
    let square = Part {
        unary: vec![vec![9, 5], vec![5, 3], vec![0, 3], vec![-3, 0]],
        edges: vec![
            (0, 1, vec![0, -2, -1, 1]),
            (0, 3, vec![0, 0, 1, 0]),
            (1, 2, vec![-2, 3, -1, 0]),
            (1, 3, vec![0, 0, 0, 4]),
            (2, 3, vec![0, 0, 0, -1]),
        ],
    };
    let instance = disjoint(&[triangle, square]);
    let solved = solve_default(&instance, CONFIGS[9]);
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), Some(5));
    assert!(solved.components.is_some_and(|counts| counts.count == 2));
}
