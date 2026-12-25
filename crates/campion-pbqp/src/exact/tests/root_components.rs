//! Tests of the root split into independent components: generated
//! disconnected instances against brute force, with and without warm starts
//! and node limits, at one and several threads; budget stops, cutoffs and
//! infeasible components; and the configurations that never split.

use campion_core::{Lex, Limits, StopReason};

use super::portfolios::threads;
use super::*;

/// Configurations whose DFS splits a stable root into components: both
/// branching modes and several orderings, with the RN seed and without, and
/// with RII, dead-end elimination, the alternating DAC root, improving
/// substitutions, bucket elimination and a local-search seed.
const SPLITTING: [Config; 11] = [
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
    let mut state = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        i64::try_from((state >> 33) % 10).unwrap()
    };
    let unary = (0..3).map(|_| (0..options).map(|_| next()).collect()).collect();
    let edges = [(0, 1), (1, 2), (0, 2)]
        .map(|(first, second)| (first, second, (0..options * options).map(|_| next()).collect()))
        .to_vec();
    Part { unary, edges }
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
        Config::DFS_BAB_WDEG_EDAC_LAP,
    ] {
        assert_eq!(solve_default(&instance, config).components, None, "{config:?}");
    }
    let limited = Inputs {
        discrepancy_limit: Some(100),
        ..Inputs::default()
    };
    assert_eq!(solve(&instance, Config::DFS_BAB, &limited).unwrap().components, None);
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
