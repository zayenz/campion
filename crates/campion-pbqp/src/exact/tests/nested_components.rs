//! Tests of decomposition during search ([`Config::dds`]): generated
//! instances whose cyclic cores a hub joins, so that they split below the
//! root, and small generated instances, against brute force, with and
//! without warm starts and node limits; AND nodes closed by an infeasible
//! component and by a cutoff; nested AND nodes and the sibling branches
//! after them; limit stops inside components; the solves that never split
//! below the root; and repeated runs.

use campion_core::{Limits, StopReason};

use super::portfolios::threads;
use super::*;

/// [`Config::DFS_BAB_WDEG_EDAC_DDS`] without its RN seed, so that nothing
/// bounds the root and a hub, once decided, leaves its cores whole.
const UNSEEDED_DDS: Config = Config {
    seed: None,
    ..Config::DFS_BAB_WDEG_EDAC_DDS
};

/// Configurations that split below the root: the named one, unseeded under
/// both branching modes, with RII during search, and under LLVM's rule.
const DDS: [Config; 5] = [
    Config::DFS_BAB_WDEG_EDAC_DDS,
    UNSEEDED_DDS,
    Config {
        branching: Branching::DWay,
        ..UNSEEDED_DDS
    },
    Config {
        dds: true,
        ..Config::DFS_BAB_WDEG_EDAC_RII
    },
    Config {
        dds: true,
        ..Config::DFS_BAB
    },
];

/// The draw of one hub-joined instance. Node 0 is the hub, with two
/// options; nodes 1–3 and 4–6 are two triangles of nodes with two or three
/// options. The hub is joined to nodes 1, 2 and 4, and to each of 3, 5 and
/// 6 that `links` picks. Costs run from −3 to 9, and about one in ten is ∞,
/// but only where every option keeps a finite unary cost and a finite pair
/// on each edge, so that an unbounded root decides nothing.
///
/// Every matrix between options 0 and 1 is kept from being a sum of unary
/// costs, so no edge vanishes: a hub edge costs from 1 to 9 on the diagonal
/// and 0 off it, and a triangle edge costs from 1 to 9 on the diagonal and 0
/// or ∞ off it, so every triangle wants its first two options to differ.
/// The hub then has the fewest options per edge, and the lowest id among
/// the nodes that tie, so dom/wdeg branches on it first, and either value
/// leaves the triangles apart.
///
/// If `beside` holds diagonals, a third triangle, nodes 7–9 with two
/// options, stands apart from the rest, with those costs on the diagonals
/// of its edges and 0 off them. The root then splits, and the hub's
/// component, searched first, splits again inside its component search.
#[derive(Debug, Clone)]
struct Hubbed {
    sizes: Vec<usize>,
    unary: Vec<Vec<Option<i64>>>,
    links: Vec<bool>,
    matrices: Vec<Vec<Option<i64>>>,
    beside: Option<Vec<i64>>,
}

/// The triangles' edges, then the hub's, as pairs of nodes; the matrix of
/// edge i is the draw's i-th.
const EDGES: [(usize, usize); 12] = [
    (1, 2),
    (2, 3),
    (1, 3),
    (4, 5),
    (5, 6),
    (4, 6),
    (0, 1),
    (0, 2),
    (0, 4),
    (0, 3),
    (0, 5),
    (0, 6),
];

/// The edges before this index are always present; the others only if the
/// draw links them.
const ALWAYS: usize = 9;

fn cost() -> impl Strategy<Value = Option<i64>> {
    prop_oneof![9 => (-3..=9_i64).prop_map(Some), 1 => Just(None)]
}

fn hubbed() -> impl Strategy<Value = Hubbed> {
    (
        prop::collection::vec(2..=3_usize, 6),
        prop::collection::vec(prop::collection::vec(cost(), 3), 7),
        prop::collection::vec(any::<bool>(), EDGES.len() - ALWAYS),
        prop::collection::vec(prop::collection::vec(cost(), 9), EDGES.len()),
        prop::option::of(prop::collection::vec(1..=9_i64, 6)),
    )
        .prop_map(|(sizes, unary, links, matrices, beside)| Hubbed {
            sizes: std::iter::once(2).chain(sizes).collect(),
            unary,
            links,
            matrices,
            beside,
        })
}

impl Hubbed {
    fn instance(&self) -> Instance<i64> {
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = (0..self.sizes.len())
            .map(|node| {
                let costs = (0..self.sizes[node])
                    .map(|option| match self.unary[node][option] {
                        Some(cost) => cost,
                        None if option == 2 => INF,
                        None => 0,
                    })
                    .collect();
                builder.add_node(costs).unwrap()
            })
            .collect();
        for (index, &(first, second)) in EDGES.iter().enumerate() {
            if index >= ALWAYS && !self.links[index - ALWAYS] {
                continue;
            }
            let (rows, cols) = (self.sizes[first], self.sizes[second]);
            let is_hub = first == 0;
            let costs = (0..rows * cols)
                .map(|entry| {
                    let (row, col) = (entry / cols, entry % cols);
                    let drawn = self.matrices[index][entry];
                    match (row < 2 && col < 2, row == col) {
                        (true, true) => drawn.unwrap_or(9).clamp(1, 9),
                        (true, false) if is_hub => 0,
                        (true, false) => drawn.map_or(INF, |_| 0),
                        (false, _) => drawn.unwrap_or(0),
                    }
                })
                .collect();
            let matrix = builder.add_matrix(rows, cols, costs).unwrap();
            builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
        }
        if let Some(diagonals) = &self.beside {
            let apart: Vec<NodeId> = (0..3).map(|_| builder.add_node(vec![0, 0]).unwrap()).collect();
            for (index, (first, second)) in [(0, 1), (1, 2), (0, 2)].into_iter().enumerate() {
                let [one, two] = [diagonals[2 * index], diagonals[2 * index + 1]];
                let matrix = builder.add_matrix(2, 2, vec![one, 0, 0, two]).unwrap();
                builder.add_edge(apart[first], apart[second], matrix).unwrap();
            }
        }
        builder.build().unwrap()
    }
}

/// The inputs with a warm start drawn among the finite assignments, if
/// `warm_start` picks one, and a node limit.
fn inputs_of(instance: &Instance<i64>, warm_start: Option<Index>, node_limit: Option<u64>) -> Inputs {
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
        ..Inputs::default()
    }
}

/// Solves `instance` under `config` and `inputs`, watching its progress,
/// and checks it against the brute-force `optimum`: a solve without a node
/// limit proves it, and a limited one claims nothing that contradicts it
/// and stays within the limit. Every lower bound it reported is at most the
/// optimum, every solution is priced as the checker prices it, and it
/// reports splits below the root.
fn check_solve(
    instance: &Instance<i64>,
    config: Config,
    inputs: &Inputs,
    optimum: Option<i64>,
) -> Result<Solved<i64>, TestCaseError> {
    let mut progress = Progress::default();
    let solved = solve_observed(instance, config, inputs, &mut progress).unwrap();
    let outcome = &solved.report.outcome;
    match inputs.limits.nodes {
        None => prop_assert_eq!(proven_optimum(instance, outcome), optimum, "{:?}", config),
        Some(limit) => {
            assert_claims_hold(instance, outcome, optimum);
            prop_assert!(solved.report.statistics.nodes <= limit, "{:?}", config);
        }
    }
    if let Some(optimum) = optimum {
        for bound in &progress.bounds {
            prop_assert!(
                *bound <= optimum,
                "bound {} above {} under {:?}",
                bound,
                optimum,
                config
            );
        }
    }
    for (cost, assignment) in &progress.solutions {
        prop_assert_eq!(instance.recompute_cost(assignment), Ok(*cost));
    }
    prop_assert!(solved.nested_splits.is_some(), "{:?}", config);
    Ok(solved)
}

proptest! {
    #![proptest_config(property_config())]

    /// Every configuration that splits below the root agrees with brute
    /// force on hub-joined cores, alone and beside a separate triangle, with
    /// and without a warm start and a node limit, and the unseeded search
    /// without either splits below the root.
    #[test]
    fn hub_joined_cores_agree_with_brute_force(
        draw in hubbed(),
        warm_start in prop::option::of(any::<Index>()),
        node_limit in prop::option::of(1..=60_u64),
    ) {
        let instance = draw.instance();
        let optimum = optimum(&instance);
        let unlimited = check_solve(&instance, UNSEEDED_DDS, &Inputs::default(), optimum)?;
        let splits = unlimited.nested_splits.unwrap();
        prop_assert!(splits.and_nodes >= 1, "{:?}", splits);
        prop_assert!(splits.components >= 2 * splits.and_nodes, "{:?}", splits);
        let inputs = inputs_of(&instance, warm_start, node_limit);
        for config in DDS {
            check_solve(&instance, config, &inputs, optimum)?;
        }
    }

    /// The same holds on the small instances of every generator.
    #[test]
    fn generated_instances_agree_with_brute_force(
        instance in instances(|draw| draw),
        node_limit in prop::option::of(1..=60_u64),
    ) {
        let optimum = optimum(&instance);
        let inputs = inputs_of(&instance, None, node_limit);
        for config in DDS {
            check_solve(&instance, config, &inputs, optimum)?;
        }
    }
}

/// The shrunk instance on which a component search left its lower bound
/// behind: after the first hub option's AND node closed, that bound floored the
/// hub's other option, which holds the optimum, and the solve reported 16.
#[test]
fn an_and_node_leaves_no_floor_to_the_hubs_other_option() {
    let mut matrices = vec![vec![Some(0); 9]; EDGES.len()];
    for (edge, entry, cost) in [
        (0, 2, Some(-1)),
        (0, 4, None),
        (1, 4, Some(1)),
        (1, 5, Some(2)),
        (4, 4, Some(5)),
        (5, 0, Some(4)),
        (6, 0, Some(4)),
        (7, 0, Some(3)),
        (7, 2, Some(3)),
        (7, 5, Some(-1)),
        (8, 0, Some(3)),
    ] {
        matrices[edge][entry] = cost;
    }
    let unary = [
        [3, 5, 0],
        [2, 0, 0],
        [0, 0, 0],
        [0, 0, 0],
        [0, 3, 0],
        [4, -2, 0],
        [7, 7, 0],
    ];
    let draw = Hubbed {
        sizes: vec![2, 2, 3, 2, 2, 3, 2],
        unary: unary.map(|costs| costs.map(Some).to_vec()).to_vec(),
        links: vec![false, false, true],
        matrices,
        beside: None,
    };
    let instance = draw.instance();
    assert_eq!(optimum(&instance), Some(13));
    for config in DDS {
        let solved = solve_default(&instance, config);
        assert_eq!(
            proven_optimum(&instance, &solved.report.outcome),
            Some(13),
            "{config:?}"
        );
    }
}

/// An instance from the unary costs of its nodes and its edges, each a
/// pair of nodes with a row-major cost matrix.
fn build<C: Cost + Copy + 'static>(unary: &[Vec<C>], edges: &[(usize, usize, Vec<C>)]) -> Instance<C> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = unary
        .iter()
        .map(|costs| builder.add_node(costs.clone()).unwrap())
        .collect();
    for (first, second, costs) in edges {
        let matrix = builder
            .add_matrix(unary[*first].len(), unary[*second].len(), costs.clone())
            .unwrap();
        builder.add_edge(nodes[*first], nodes[*second], matrix).unwrap();
    }
    builder.build().unwrap()
}

/// Returns the edges of a triangle on `nodes`, each with `matrix`.
fn triangle_edges(nodes: [usize; 3], matrix: &[i64]) -> Vec<(usize, usize, Vec<i64>)> {
    let [first, second, third] = nodes;
    [(first, second), (second, third), (first, third)]
        .map(|(first, second)| (first, second, matrix.to_vec()))
        .to_vec()
}

/// A hub, node 0, joins two triangles. Under hub option 0 the first
/// triangle, nodes 1–3, loses its third option and must give its first two
/// options different values on every edge, which no assignment of a
/// triangle does, but arc consistency cannot see. Under option 1, which
/// costs 5, a node takes its third option at 1 per edge. The second
/// triangle, nodes 4–6, wants its options to differ and pays 1.
fn odd_unless_hub() -> Instance<i64> {
    let mut edges = triangle_edges([1, 2, 3], &[INF, 0, 1, 0, INF, 1, 1, 1, 1]);
    edges.extend(triangle_edges([4, 5, 6], &[1, 0, 0, 1]));
    edges.extend([1, 2, 3].map(|node| (0, node, vec![0, 0, INF, 0, 0, 0])));
    edges.push((0, 4, vec![1, 0, 0, 1]));
    let mut unary = vec![vec![0, 5]];
    unary.extend(std::iter::repeat_n(vec![0, 0, 0], 3));
    unary.extend(std::iter::repeat_n(vec![0, 0], 3));
    build(&unary, &edges)
}

/// The hub's option 0 is branched on first, and the AND node below it
/// closes on its infeasible triangle; the optimum lies under option 1.
#[test]
fn an_infeasible_component_closes_its_and_node() {
    let instance = odd_unless_hub();
    let optimum = optimum(&instance);
    assert_eq!(optimum, Some(5 + 2 + 1));
    for config in [UNSEEDED_DDS, Config::DFS_BAB_WDEG_EDAC_DDS] {
        let solved = solve_default(&instance, config);
        assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum, "{config:?}");
        let splits = solved.nested_splits.unwrap();
        assert!(splits.and_nodes >= 2, "{config:?}: {splits:?}");
    }
}

/// An optimal warm start leaves the components of every AND node nothing
/// to beat, so a component ends in a cutoff, which closes its AND node, and
/// the warm start is proved optimal.
#[test]
fn a_cutoff_under_a_feasible_incumbent_closes_its_and_node() {
    let instance = odd_unless_hub();
    let warm_start = least_optimal(&instance).unwrap();
    let inputs = Inputs {
        warm_start: Some(warm_start.clone()),
        ..Inputs::default()
    };
    let solved = solve(&instance, UNSEEDED_DDS, &inputs).unwrap();
    assert_eq!(solved.report.outcome.status(), Status::Optimal);
    assert_eq!(
        solved.report.outcome.solution().unwrap().cost(),
        instance.recompute_cost(&warm_start).unwrap()
    );
    assert!(solved.nested_splits.unwrap().and_nodes >= 1);
}

/// Returns a generator of costs from 0 to 9 that `seed` picks.
fn seeded_costs(seed: u64) -> impl FnMut() -> i64 {
    let mut state = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        i64::try_from((state >> 33) % 10).unwrap()
    }
}

/// Two levels of hubs over triangles of two-option nodes, with costs that
/// `seed` picks. Hub 0 joins hubs 1 and 2 and one node of each of the four
/// triangles, nodes 3–5, 6–8, 9–11 and 12–14. Hub 1 joins two nodes of the
/// first triangle and one of the second, and hub 2 does the same for the
/// last two. Every edge costs from 1 to 9 when its options agree and 0
/// otherwise, so none is a sum of unary costs and every triangle is odd.
/// Hub 0 has the fewest options per edge, and once it is decided, each
/// hub has the lowest id among the nodes of its block that tie.
fn two_levels(seed: u64) -> Instance<i64> {
    two_levels_in(seed, |cost| cost)
}

/// [`two_levels`] in the cost type that `to_cost` converts to.
fn two_levels_in<C: Cost + Copy + 'static>(seed: u64, to_cost: fn(i64) -> C) -> Instance<C> {
    let mut next = seeded_costs(seed);
    let mut matrix = || vec![1 + next() % 9, 0, 0, 1 + next() % 9];
    let mut edges = Vec::new();
    for first in [3, 6, 9, 12] {
        for (one, other) in [(0, 1), (1, 2), (0, 2)] {
            edges.push((first + one, first + other, matrix()));
        }
    }
    for (hub, nodes) in [(1, [3, 4, 6]), (2, [9, 10, 12])] {
        for node in nodes {
            edges.push((hub, node, matrix()));
        }
    }
    for node in [1, 2, 5, 8, 11, 14] {
        edges.push((0, node, matrix()));
    }
    let mut next = seeded_costs(seed.wrapping_add(1));
    let unary: Vec<Vec<C>> = (0..15)
        .map(|_| vec![to_cost(next() - 3), to_cost(next() - 3)])
        .collect();
    let edges: Vec<_> = edges
        .into_iter()
        .map(|(first, second, costs)| (first, second, costs.into_iter().map(to_cost).collect()))
        .collect();
    build(&unary, &edges)
}

/// The two-level instance whose search finds its first solution under hub
/// 0's option 0 and its optimum under option 1.
const SIBLINGS: u64 = 31;

/// The AND node under hub 0's first branch nests AND nodes in its
/// components, finishes, and leaves the solve running: the search returns
/// to hub 0's other branch, from the state it left, and proves the
/// optimum there.
#[test]
fn nested_and_nodes_restore_the_sibling_branch() {
    let instance = two_levels(SIBLINGS);
    let optimum = optimum(&instance);
    let mut progress = Progress::default();
    let solved = solve_observed(&instance, UNSEEDED_DDS, &Inputs::default(), &mut progress).unwrap();
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum);
    assert_eq!(solved.stop, StopReason::Completed);
    // At most one AND node below each of hub 0's two branches lies outside
    // a component.
    let splits = solved.nested_splits.unwrap();
    assert!(splits.and_nodes >= 3, "{splits:?}");
    assert_eq!(splits.components, 2 * splits.and_nodes);
    let hub_options: Vec<_> = progress.solutions.iter().map(|(_, assignment)| assignment[0]).collect();
    assert_eq!(hub_options, [0, 1]);
    assert_eq!(progress.solutions.last().map(|(cost, _)| Some(*cost)), Some(optimum));
}

/// Every node limit up to the unlimited search's nodes gives a sound
/// result. Below 13 nodes no AND node has a leaf of every component, so
/// no solution appears. At 13, the limit stops the last component of
/// nested AND nodes after its first leaf, and the leaf that the components
/// make up is offered at every level up to the root's component.
#[test]
fn limit_stops_with_and_without_every_component_witnessed() {
    let instance = two_levels(SIBLINGS);
    let optimum = optimum(&instance);
    let unlimited = solve_default(&instance, UNSEEDED_DDS).report.statistics.nodes;
    let limited = |nodes| Inputs {
        limits: Limits {
            time: None,
            nodes: Some(nodes),
        },
        ..Inputs::default()
    };
    for nodes in 1..=unlimited {
        check_solve(&instance, UNSEEDED_DDS, &limited(nodes), optimum).unwrap();
    }
    let unwitnessed = solve(&instance, UNSEEDED_DDS, &limited(12)).unwrap();
    assert_eq!(unwitnessed.report.outcome.status(), Status::Unknown);
    let witnessed = solve(&instance, UNSEEDED_DDS, &limited(13)).unwrap();
    assert_eq!(witnessed.stop, StopReason::NodeLimit);
    assert_eq!(witnessed.report.outcome.status(), Status::Feasible);
    assert_eq!(witnessed.report.outcome.solution().unwrap().cost(), 45);
}

/// Two runs give the same result, node counts and splits included, with
/// and without a node limit.
#[test]
fn repeated_runs_agree() {
    let instance = two_levels(SIBLINGS);
    for nodes in [None, Some(13), Some(20)] {
        let inputs = Inputs {
            limits: Limits { time: None, nodes },
            ..Inputs::default()
        };
        let run = || {
            let solved = solve(&instance, UNSEEDED_DDS, &inputs).unwrap();
            let report = solved.report;
            (
                report.outcome,
                report.statistics.nodes,
                solved.stop,
                solved.components,
                solved.nested_splits,
            )
        };
        assert_eq!(run(), run(), "under {nodes:?}");
    }
}

/// HBFS, Luby restarts, the LAP clique bound, a discrepancy limit, more
/// than one thread, proof mode, a portfolio of two workers and f64 costs
/// never split below the root: each reports no nested splits, and where it
/// runs one search, the same result and nodes as without the flag.
#[test]
fn solves_that_never_split_below_the_root_report_none() {
    let instance = two_levels(SIBLINGS);
    let plain = Config {
        dds: false,
        ..UNSEEDED_DDS
    };
    let same = |dds: Config, inputs: &Inputs| {
        let split = solve(&instance, dds, inputs).unwrap();
        let unsplit = solve(&instance, Config { dds: false, ..dds }, inputs).unwrap();
        assert_eq!(split.nested_splits, None, "{dds:?}");
        assert_eq!(split.report.outcome, unsplit.report.outcome, "{dds:?}");
        assert_eq!(
            split.report.statistics.nodes, unsplit.report.statistics.nodes,
            "{dds:?}"
        );
    };
    let defaults = Inputs::default();
    same(with_hbfs(UNSEEDED_DDS), &defaults);
    same(with_luby(UNSEEDED_DDS), &defaults);
    same(
        Config {
            lap: true,
            ..UNSEEDED_DDS
        },
        &defaults,
    );
    let limited = Inputs {
        discrepancy_limit: Some(2),
        ..Inputs::default()
    };
    same(UNSEEDED_DDS, &limited);
    let two = Inputs {
        threads: threads(2),
        ..Inputs::default()
    };
    same(UNSEEDED_DDS, &two);

    let proved = |config| {
        let (mut opb, mut log) = (Vec::new(), Vec::new());
        let solved = crate::proof::solve_exact(&instance, config, &defaults, &mut opb, &mut log).unwrap();
        (solved, opb, log)
    };
    let (split, split_opb, split_log) = proved(UNSEEDED_DDS);
    let (unsplit, unsplit_opb, unsplit_log) = proved(plain);
    assert_eq!(split.nested_splits, None);
    assert_eq!(split.report.outcome, unsplit.report.outcome);
    assert_eq!(split.report.statistics.nodes, unsplit.report.statistics.nodes);
    assert_eq!((split_opb, split_log), (unsplit_opb, unsplit_log));

    let portfolio: Portfolio = "pbqp.dfs_bab_wdeg_edac_dds, pbqp.dfs_bab_wdeg_edac_dds(threads=2)"
        .parse()
        .unwrap();
    let solved = solve_portfolio(&instance, &portfolio, &two).unwrap();
    assert_eq!(solved.nested_splits, None);
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum(&instance));

    let instance = two_levels_in(SIBLINGS, |cost| cost as f64);
    let split = solve_default(&instance, UNSEEDED_DDS);
    let unsplit = solve_default(&instance, plain);
    assert_eq!(split.nested_splits, None);
    assert_eq!(split.report.outcome, unsplit.report.outcome);
    assert_eq!(split.report.statistics.nodes, unsplit.report.statistics.nodes);
}
