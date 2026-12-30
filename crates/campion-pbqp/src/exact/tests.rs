use std::num::NonZeroU64;
use std::ops::ControlFlow;
use std::sync::Mutex;
use std::time::Duration;

use campion_core::{Outcome, Status};
use campion_testkit::{assert_claims_hold, best_accepted_cost, property_config, proven_optimum};
use proptest::prelude::*;
use proptest::sample::Index;
// Explicit, so that it wins over the glob import of exact::Strategy.
use proptest::strategy::Strategy;
use proptest::test_runner::TestCaseError;

use super::*;
use crate::brute_force;
use crate::generators::{Grid, Isel, Pairwise, Regalloc, grid, isel, regalloc};
use crate::model::NodeId;
use crate::search::events::{RecordedSearch, SearchEvent, SearchEventKind, SearchRecorder};
use crate::search::ordering::{Failure, NodeOrder, WeightedDegree};
use crate::testing::{finite_assignments, generated};
use crate::working::{EliminationRule, Event, EventKind, NoObserver, WorkingGraph};

const INF: i64 = i64::MAX;

const fn unseeded(branching: Branching, order: Order) -> Config {
    Config {
        branching,
        order,
        seed: None,
        local_search: None,
        rii: Rii::Off,
        rm: false,
        consistency: Consistency::AcStar,
        dee: Dee::Off,
        vac: None,
        lap: false,
        subst: false,
        bucket_elimination: false,
        dds: false,
        symmetry: false,
        strategy: super::Strategy::Dfs,
    }
}

const fn with_dee(config: Config) -> Config {
    Config {
        dee: Dee::Restricted,
        ..config
    }
}

const fn with_fdac(config: Config) -> Config {
    Config {
        consistency: Consistency::Fdac { root: RootDac::Once },
        ..config
    }
}

const fn with_edac(config: Config, budget: u64) -> Config {
    Config {
        consistency: Consistency::Edac {
            budget,
            root: RootDac::Once,
        },
        ..config
    }
}

const fn with_hbfs(config: Config) -> Config {
    Config {
        strategy: super::Strategy::Hbfs,
        ..config
    }
}

/// Returns `config` restarting on the Luby schedule with a unit of one
/// failure, so that small instances restart.
const fn with_luby(config: Config) -> Config {
    Config {
        strategy: super::Strategy::LubyDfs { unit: NonZeroU64::MIN },
        ..config
    }
}

/// Both branching modes under every ordering without a seed, so that the
/// search does the work, both modes under FDAC and under EDAC, one of them
/// with a budget of one repair so that EAC falls back to FDAC during search,
/// the named configurations, some of them with RII during search, HBFS in
/// both branching modes, Luby restarts in both branching modes with a
/// unit of one failure, so that small instances restart, the alternating
/// DAC root under DFS and HBFS, and dead-end elimination under AC*, FDAC and
/// EDAC, with DFS and HBFS, with RII, and with the root's check of every
/// pair, improving substitutions at the root, bucket elimination at the
/// root, RII at the root only, and decomposition during search.
const CONFIGS: [Config; 44] = [
    unseeded(Branching::Binary, Order::Rule(Selection::Llvm)),
    unseeded(Branching::Binary, Order::Rule(Selection::Ratio)),
    unseeded(Branching::Binary, Order::Rule(Selection::MaxDegree)),
    unseeded(Branching::DWay, Order::Rule(Selection::Llvm)),
    unseeded(Branching::DWay, Order::Rule(Selection::Ratio)),
    unseeded(Branching::DWay, Order::Rule(Selection::MaxDegree)),
    Config::DFS_BAB,
    Config::DFS_BAB_RII,
    unseeded(Branching::Binary, Order::WeightedDegree),
    unseeded(Branching::DWay, Order::WeightedDegree),
    Config::DFS_BAB_WDEG,
    with_fdac(unseeded(Branching::Binary, Order::Rule(Selection::Llvm))),
    with_fdac(unseeded(Branching::DWay, Order::Rule(Selection::MaxDegree))),
    Config::DFS_BAB_FDAC,
    with_edac(unseeded(Branching::Binary, Order::Rule(Selection::Llvm)), 10_000),
    with_edac(unseeded(Branching::DWay, Order::Rule(Selection::MaxDegree)), 1),
    Config::DFS_BAB_EDAC,
    Config::DFS_BAB_RATIO,
    Config::DFS_BAB_MAX_DEGREE,
    Config::DFS_BAB_WDEG_FDAC,
    Config::DFS_BAB_WDEG_EDAC,
    Config::DFS_BAB_WDEG_FDAC_RII,
    Config::DFS_BAB_WDEG_EDAC_RII,
    Config::HBFS_WDEG_EDAC,
    with_hbfs(unseeded(Branching::Binary, Order::WeightedDegree)),
    with_hbfs(with_edac(unseeded(Branching::DWay, Order::Rule(Selection::Llvm)), 1)),
    Config::DFS_BAB_WDEG_EDAC_LUBY,
    with_luby(unseeded(Branching::Binary, Order::WeightedDegree)),
    with_luby(with_edac(unseeded(Branching::DWay, Order::Rule(Selection::Llvm)), 1)),
    Config::DFS_BAB_WDEG_FDAC_ALT,
    Config::DFS_BAB_WDEG_EDAC_ALT,
    with_hbfs(Config::DFS_BAB_WDEG_EDAC_ALT),
    Config::DFS_BAB_WDEG_EDAC_DEE,
    Config::DFS_BAB_WDEG_EDAC_DEE_SNS,
    with_dee(unseeded(Branching::DWay, Order::Rule(Selection::Llvm))),
    with_dee(with_fdac(unseeded(Branching::Binary, Order::WeightedDegree))),
    with_dee(Config::HBFS_WDEG_EDAC),
    with_dee(Config::DFS_BAB_WDEG_EDAC_RII),
    Config::DFS_BAB_WDEG_EDAC_LS,
    Config::DFS_BAB_WDEG_EDAC_SUBST,
    Config::DFS_BAB_WDEG_EDAC_BE,
    Config::DFS_BAB_WDEG_EDAC_RII_ROOT,
    Config::DFS_BAB_WDEG_EDAC_DDS,
    Config::DFS_BAB_WDEG_EDAC_SYM,
];

/// The configurations with dead-end elimination.
const DEE: [Config; 6] = [
    CONFIGS[32],
    CONFIGS[33],
    CONFIGS[34],
    CONFIGS[35],
    CONFIGS[36],
    CONFIGS[37],
];

/// The configurations searched by HBFS.
const HBFS: [Config; 3] = [CONFIGS[23], CONFIGS[24], CONFIGS[25]];

/// The configurations that restart.
const LUBY: [Config; 3] = [CONFIGS[26], CONFIGS[27], CONFIGS[28]];

/// The configurations ordered by dom/wdeg, whose ordering keeps state across
/// the search, and across restarts.
const WEIGHTED: [Config; 5] = [CONFIGS[8], CONFIGS[9], Config::DFS_BAB_WDEG, CONFIGS[26], CONFIGS[27]];

/// One unseeded configuration of each branching mode.
const UNSEEDED: [Config; 2] = [CONFIGS[0], CONFIGS[4]];

/// The configurations that enforce FDAC or EDAC.
const DIRECTIONAL: [Config; 9] = [
    CONFIGS[11],
    CONFIGS[12],
    Config::DFS_BAB_FDAC,
    CONFIGS[14],
    CONFIGS[15],
    Config::DFS_BAB_EDAC,
    Config::DFS_BAB_WDEG_FDAC_ALT,
    Config::DFS_BAB_WDEG_EDAC_ALT,
    CONFIGS[31],
];

/// Instances of every generator, small enough for brute force.
fn instances<C: Cost + Copy + 'static>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
    let regalloc = (
        (2..=6_usize, 3..=10_u32, 1..=5_u32, 1..=2_usize),
        (0..=100_u32, 0..=100_u32, 0..=100_u32, 1..=9_u32, any::<u64>()),
    )
        .prop_map(
            move |(
                (nodes, program_points, max_live_range, registers),
                (single_percent, remat_percent, coalesce_percent, max_cost, seed),
            )| {
                let parameters = Regalloc {
                    nodes,
                    program_points,
                    max_live_range,
                    registers,
                    single_percent,
                    remat_percent,
                    coalesce_percent,
                    max_cost,
                };
                regalloc(&parameters, seed, to_cost).unwrap()
            },
        );
    let pairwise = prop_oneof![
        Just(Pairwise::Potts),
        (1..=2_usize).prop_map(|truncation| Pairwise::TruncatedLinear { truncation }),
        Just(Pairwise::Random),
    ];
    let grid = (1..=3_usize, 1..=3_usize, 1..=3_usize, 1..=9_u32, pairwise, any::<u64>()).prop_map(
        move |(width, height, labels, max_cost, pairwise, seed)| {
            let parameters = Grid {
                width,
                height,
                labels,
                max_cost,
                pairwise,
            };
            grid(&parameters, seed, to_cost).unwrap()
        },
    );
    let isel = (
        2..=6_usize,
        1..=3_usize,
        1..=3_usize,
        0..=2_usize,
        0..=100_u32,
        1..=9_u32,
        any::<u64>(),
    )
        .prop_map(
            move |(nodes, kinds, max_patterns, max_operands, convertible_percent, max_cost, seed)| {
                let parameters = Isel {
                    nodes,
                    kinds,
                    max_patterns,
                    max_operands,
                    convertible_percent,
                    max_cost,
                };
                isel(&parameters, seed, to_cost).unwrap()
            },
        );
    prop_oneof![generated(to_cost), regalloc, grid, isel]
}

fn optimum<C: Cost + Copy>(instance: &Instance<C>) -> Option<C> {
    let report = brute_force::solve(instance, Limits::default()).unwrap();
    proven_optimum(instance, &report.outcome)
}

/// The lexicographically least optimal assignment of `instance`, if it is
/// feasible.
fn least_optimal(instance: &Instance<i64>) -> Option<Assignment> {
    let finite = finite_assignments(instance);
    let lowest = finite.iter().map(|priced| priced.cost).min()?;
    // `finite_assignments` lists assignments in lexicographic order.
    finite
        .into_iter()
        .find(|priced| priced.cost == lowest)
        .map(|priced| priced.assignment)
}

fn solve_default<C: ExactCost + Copy>(instance: &Instance<C>, config: Config) -> Solved<C> {
    solve(instance, config, &Inputs::default()).unwrap()
}

/// Returns the certificate of the root bound of `solved`, a solve of
/// `instance` under `config`, and checks that the bound is the certificate's.
/// A solve without one must run RII or RM, have ended at a root that failed,
/// or have proved the instance infeasible, an outcome that holds no bound.
fn root_certificate<'a>(
    instance: &Instance<i64>,
    solved: &'a Solved<i64>,
    config: Config,
) -> Result<Option<&'a Certificate>, TestCaseError> {
    let Some(root) = solved.root_bound() else {
        if config.rii == Rii::Off && !config.rm {
            let ended_at_root = solved.report.statistics.nodes == 1;
            prop_assert!(
                match solved.report.outcome {
                    Outcome::Optimal { .. } => ended_at_root,
                    Outcome::Infeasible => true,
                    Outcome::Feasible { .. } | Outcome::Unknown { .. } => false,
                },
                "{:?}: {:?}",
                config,
                solved.report
            );
        }
        return Ok(None);
    };
    prop_assert_eq!(root.value, root.witness.bound() + instance.offset());
    Ok(Some(&root.witness))
}

/// Solves with a fresh incumbent and returns the result with every search
/// event.
fn solve_recorded<C: ExactCost + Copy>(
    instance: &Instance<C>,
    config: Config,
    stop: Stop,
    inputs: &Inputs,
) -> (Solved<C>, Vec<RecordedSearch<C>>) {
    let incumbent = Incumbent::new();
    let mut recorder = SearchRecorder::default();
    let solved = solve_shared(
        instance,
        config,
        stop,
        inputs,
        &incumbent,
        &mut recorder,
        &mut Unobserved,
        NoObserver,
    )
    .unwrap();
    (solved, recorder.0)
}

fn lower_bounds<C: Copy>(events: &[RecordedSearch<C>]) -> Vec<C> {
    events
        .iter()
        .filter_map(|event| match event {
            RecordedSearch::LowerBound { bound } => Some(*bound),
            _ => None,
        })
        .collect()
}

fn solutions<C: Copy>(events: &[RecordedSearch<C>]) -> Vec<(C, Assignment)> {
    events
        .iter()
        .filter_map(|event| match event {
            RecordedSearch::Solution { cost, assignment } => Some((*cost, assignment.clone())),
            _ => None,
        })
        .collect()
}

/// Returns the cutoff that a path event carries, or `None` for another
/// event.
fn cutoff<C: Copy>(event: &RecordedSearch<C>) -> Option<C> {
    match event {
        RecordedSearch::Open { upper_bound, .. }
        | RecordedSearch::Branch { upper_bound, .. }
        | RecordedSearch::Prune { upper_bound, .. }
        | RecordedSearch::Fail { upper_bound, .. }
        | RecordedSearch::Leaf { upper_bound, .. }
        | RecordedSearch::Close { upper_bound, .. }
        | RecordedSearch::Suspend { upper_bound, .. }
        | RecordedSearch::Park { upper_bound, .. }
        | RecordedSearch::Restore { upper_bound, .. }
        | RecordedSearch::Discard { upper_bound, .. } => Some(*upper_bound),
        RecordedSearch::Solution { .. }
        | RecordedSearch::LowerBound { .. }
        | RecordedSearch::Cut { .. }
        | RecordedSearch::Restart => None,
    }
}

/// Checks that each branch, prune, close and suspended branch carries the c₀
/// of the node that opened at its path, that a pruned branch's or discarded
/// open node's bound reached the cutoff while a restored one's did not, and
/// that the cutoffs of path events never rise.
fn check_path_costs(events: &[RecordedSearch<i64>]) -> Result<(), TestCaseError> {
    let mut opened: Vec<(&[Decision], i64)> = Vec::new();
    let mut last_cutoff = INF;
    for event in events {
        let Some(upper_bound) = cutoff(event) else {
            continue;
        };
        prop_assert!(upper_bound <= last_cutoff, "the cutoff rose in {event:?}");
        last_cutoff = upper_bound;
        let opened_with = |path: &[Decision]| opened.iter().rev().find(|(open, _)| *open == path).map(|&(_, c)| c);
        match event {
            RecordedSearch::Open { path, constant, .. } => {
                opened.retain(|(open, _)| open.len() < path.len());
                opened.push((path, *constant));
            }
            RecordedSearch::Branch { path, constant, .. }
            | RecordedSearch::Close { path, constant, .. }
            | RecordedSearch::Suspend { path, constant, .. }
            | RecordedSearch::Park { path, constant, .. } => {
                prop_assert_eq!(opened_with(path), Some(*constant), "{:?}", event);
            }
            RecordedSearch::Prune {
                path, bound, constant, ..
            } => {
                prop_assert_eq!(opened_with(path), Some(*constant), "{:?}", event);
                prop_assert!(*bound >= upper_bound, "{:?}", event);
            }
            RecordedSearch::Restore { bound, .. } => prop_assert!(*bound < upper_bound, "{:?}", event),
            RecordedSearch::Discard { bound, .. } => prop_assert!(*bound >= upper_bound, "{:?}", event),
            _ => {}
        }
    }
    Ok(())
}

/// Checks that the frames nest: `Open` pushes one, `Close` or `Park` pops
/// the top one and `Restart` empties the stack, and a frame's suspended
/// branches come just before its `Park`.
fn check_frames<C: std::fmt::Debug>(events: &[RecordedSearch<C>]) -> Result<(), TestCaseError> {
    let mut stack: Vec<&[Decision]> = Vec::new();
    let mut suspending: Option<&[Decision]> = None;
    for event in events {
        if let RecordedSearch::Suspend { path, .. } = event {
            prop_assert_eq!(stack.last().copied(), Some(path.as_slice()), "{:?}", event);
            prop_assert!(suspending.is_none_or(|frame| frame == path), "{:?}", event);
            suspending = Some(path);
            continue;
        }
        if let Some(frame) = suspending.take() {
            let parks = matches!(event, RecordedSearch::Park { path, .. } if path == frame);
            prop_assert!(parks, "{:?} follows the suspended branches of {:?}", event, frame);
        }
        match event {
            RecordedSearch::Open { path, .. } => stack.push(path),
            RecordedSearch::Close { path, .. } | RecordedSearch::Park { path, .. } => {
                prop_assert_eq!(stack.pop(), Some(path.as_slice()), "{:?}", event);
            }
            RecordedSearch::Restart => stack.clear(),
            _ => {}
        }
    }
    Ok(())
}

/// Returns the search nodes below the root that the events show: each
/// branch and each restored open node.
fn nodes_below_root<C>(events: &[RecordedSearch<C>]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, RecordedSearch::Branch { .. } | RecordedSearch::Restore { .. }))
        .count()
}

/// Checks the open nodes of an exhausted search: each suspended branch is
/// restored or discarded exactly once, and only suspended branches are, in
/// order of non-decreasing bound.
fn check_open_nodes<C: Copy + PartialOrd + std::fmt::Debug>(events: &[RecordedSearch<C>]) -> Result<(), TestCaseError> {
    let mut open: Vec<(&[Decision], Decision)> = Vec::new();
    let mut last_restored: Option<C> = None;
    for event in events {
        match event {
            RecordedSearch::Suspend { path, decision, .. } => open.push((path, *decision)),
            RecordedSearch::Restore {
                path, decision, bound, ..
            }
            | RecordedSearch::Discard {
                path, decision, bound, ..
            } => {
                let index = open.iter().position(|&(open, held)| open == path && held == *decision);
                let Some(index) = index else {
                    return Err(TestCaseError::fail(format!("{event:?} was never suspended")));
                };
                open.swap_remove(index);
                if matches!(event, RecordedSearch::Restore { .. }) {
                    prop_assert!(last_restored.is_none_or(|last| last <= *bound), "{:?}", event);
                    last_restored = Some(*bound);
                }
            }
            _ => {}
        }
    }
    prop_assert!(open.is_empty(), "never restored or discarded: {:?}", open);
    Ok(())
}

/// Checks that every configuration proves the brute-force optimum, and that
/// a second run repeats the result and node count.
fn check_optimum<C: ExactCost + Copy>(instance: &Instance<C>) -> Result<(), TestCaseError> {
    let expected = optimum(instance);
    for config in CONFIGS {
        let solved = solve_default(instance, config);
        prop_assert_eq!(proven_optimum(instance, &solved.report.outcome), expected);
        let again = solve_default(instance, config);
        prop_assert_eq!(&again.report.outcome, &solved.report.outcome);
        prop_assert_eq!(again.report.statistics.nodes, solved.report.statistics.nodes);
    }
    Ok(())
}

/// Checks that a limited solve claims nothing that brute force contradicts:
/// it proves only the optimum, and any lower bound is at most the optimum.
fn check_partial_claims<W>(
    instance: &Instance<i64>,
    outcome: &Outcome<i64, Assignment, W>,
    optimum: Option<i64>,
) -> Result<(), TestCaseError> {
    assert_claims_hold(instance, outcome, optimum);
    Ok(())
}

/// Checks the search events of an unlimited solve: one branch per search node
/// below the root, path events whose c₀ and cutoff agree, improving solutions
/// of strictly decreasing cost that the checker prices as reported, and lower
/// bounds that never decrease and stay at most the optimum, ending at it.
fn check_events(instance: &Instance<i64>, config: Config) -> Result<(), TestCaseError> {
    let optimum = optimum(instance);
    let (solved, events) = solve_recorded(instance, config, Stop::AtFixpoint, &Inputs::default());
    let report = &solved.report;
    prop_assert_eq!(nodes_below_root(&events) as u64, report.statistics.nodes - 1);
    check_path_costs(&events)?;
    check_frames(&events)?;
    check_open_nodes(&events)?;

    let solutions = solutions(&events);
    prop_assert!(solutions.windows(2).all(|pair| pair[1].0 < pair[0].0));
    for (cost, assignment) in &solutions {
        prop_assert_eq!(instance.recompute_cost(assignment), Ok(*cost));
    }
    if let (Some((last, _)), Some(solution)) = (solutions.last(), report.outcome.solution()) {
        prop_assert_eq!(*last, solution.cost());
    }

    let bounds = lower_bounds(&events);
    prop_assert!(bounds.windows(2).all(|pair| pair[0] < pair[1]));
    if let Some(optimum) = optimum {
        prop_assert!(bounds.iter().all(|&bound| bound <= optimum));
        prop_assert_eq!(bounds.last(), Some(&optimum));
    }
    Ok(())
}

/// The complete graph on four nodes with three options, whose edges forbid
/// equal options: it has no proper three-colouring, and no reduction applies.
fn three_colouring_k4() -> Instance<i64> {
    let differ = vec![INF, 0, 0, 0, INF, 0, 0, 0, INF];
    complete_graph(&vec![vec![0, 0, 0]; 4], &differ)
}

/// The complete graph on four nodes with three options, whose edges cost 4
/// for equal options, with unary costs that leave the optimum to search.
fn soft_k4() -> Instance<i64> {
    let differ = vec![4, 0, 1, 0, 4, 0, 1, 0, 4];
    let unary = [vec![0, 2, 1], vec![1, 0, 2], vec![2, 1, 0], vec![0, 1, 1]];
    complete_graph(&unary, &differ)
}

fn complete_graph(unary: &[Vec<i64>], matrix: &[i64]) -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = unary
        .iter()
        .map(|costs| builder.add_node(costs.clone()).unwrap())
        .collect();
    let options = unary[0].len();
    let matrix = builder.add_matrix(options, options, matrix.to_vec()).unwrap();
    for first in 0..nodes.len() {
        for second in first + 1..nodes.len() {
            builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
        }
    }
    builder.build().unwrap()
}

/// [`soft_k4`] with a fifth node joined to nodes 0 and 1 only, which RII can
/// eliminate at the root, while the clique leaves the optimum to search.
fn soft_k4_with_a_degree_two_node() -> Instance<i64> {
    let differ = vec![4, 0, 1, 0, 4, 0, 1, 0, 4];
    let unary = [
        vec![0, 2, 1],
        vec![1, 0, 2],
        vec![2, 1, 0],
        vec![0, 1, 1],
        vec![1, 0, 1],
    ];
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = unary
        .iter()
        .map(|costs| builder.add_node(costs.clone()).unwrap())
        .collect();
    let matrix = builder.add_matrix(3, 3, differ).unwrap();
    for first in 0..4 {
        for second in first + 1..4 {
            builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
        }
    }
    builder.add_edge(nodes[4], nodes[0], matrix).unwrap();
    builder.add_edge(nodes[4], nodes[1], matrix).unwrap();
    builder.build().unwrap()
}

/// A 3×3 grid of two-option nodes with Potts edges, numbered row by row, on
/// which the alternating DAC passes raise the root bound from 25 to the
/// optimum, 26.
fn potts_grid() -> Instance<i64> {
    let unary = [[5, 3], [1, 6], [3, 2], [2, 1], [0, 6], [6, 7], [3, 0], [0, 7], [6, 1]];
    let edges = [
        (0, 1, 5),
        (0, 3, 3),
        (1, 2, 3),
        (1, 4, 7),
        (2, 5, 7),
        (3, 4, 7),
        (3, 6, 7),
        (4, 5, 7),
        (4, 7, 2),
        (5, 8, 4),
        (6, 7, 2),
        (7, 8, 7),
    ];
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = unary
        .iter()
        .map(|costs| builder.add_node(costs.to_vec()).unwrap())
        .collect();
    for (first, second, differ) in edges {
        let matrix = builder.add_matrix(2, 2, vec![0, differ, differ, 0]).unwrap();
        builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
    }
    builder.build().unwrap()
}

/// Draws an assumption on a node and option of the instance.
fn assumption(instance: &Instance<i64>, (node, option, assign): (Index, Index, bool)) -> Decision {
    let node = NodeId::new(node.index(instance.node_count()));
    let option = option.index(instance.domain_size(node));
    if assign {
        Decision::Assign { node, option }
    } else {
        Decision::Remove { node, option }
    }
}

/// When an [`Injector`] offers its solution.
#[derive(Debug, Clone, Copy)]
enum Trigger {
    /// At the first branch, before any leaf.
    FirstBranch,
    /// At the first improving solution that the search reports.
    FirstSolution,
}

/// Records the search events and, at its trigger, offers a solution to the
/// shared incumbent from outside the search, as another worker would.
struct Injector<'i> {
    incumbent: &'i Incumbent<i64, usize>,
    trigger: Trigger,
    solution: Assignment,
    cost: i64,
    recorder: SearchRecorder<i64>,
    /// How many events came before the offer, once it is made.
    offered_after: Option<usize>,
}

impl SearchObserver<i64> for Injector<'_> {
    fn observe(&mut self, event: SearchEvent<'_, i64>) {
        let fires = self.offered_after.is_none()
            && matches!(
                (self.trigger, event.kind),
                (Trigger::FirstBranch, SearchEventKind::Branch { .. })
                    | (Trigger::FirstSolution, SearchEventKind::Solution { .. })
            );
        self.recorder.observe(event);
        if fires {
            self.offered_after = Some(self.recorder.0.len());
            self.incumbent.offer(self.cost, &self.solution);
        }
    }
}

/// Solves under `inputs` with an injector that offers the least optimal
/// solution at `trigger`, and checks that the search adopts it: the result is
/// optimal and is the incumbent's solution, which is the injected one, every
/// path event after the offer carries its bound, and every lower bound is at
/// most the optimum. Returns the events and, if the offer was made, how many
/// came before it.
fn check_external_offer(
    instance: &Instance<i64>,
    config: Config,
    trigger: Trigger,
    inputs: &Inputs,
) -> Result<(Vec<RecordedSearch<i64>>, Option<usize>), TestCaseError> {
    let solution = least_optimal(instance).expect("the instance is feasible");
    let cost = instance.recompute_cost(&solution).unwrap();
    let incumbent = Incumbent::new();
    let mut injector = Injector {
        incumbent: &incumbent,
        trigger,
        solution: solution.clone(),
        cost,
        recorder: SearchRecorder::default(),
        offered_after: None,
    };
    let solved = solve_shared(
        instance,
        config,
        Stop::AtFixpoint,
        inputs,
        &incumbent,
        &mut injector,
        &mut Unobserved,
        NoObserver,
    )
    .unwrap();
    let Outcome::Optimal { solution: reported, .. } = &solved.report.outcome else {
        return Err(TestCaseError::fail(format!("{:?}", solved.report.outcome)));
    };
    prop_assert_eq!(reported.cost(), cost);
    prop_assert!(instance.check(reported).is_ok());
    let best = incumbent.best().unwrap();
    prop_assert_eq!(reported.assignment(), &best.assignment);
    let events = injector.recorder.0;
    prop_assert!(lower_bounds(&events).iter().all(|&bound| bound <= cost));
    let Some(offered_after) = injector.offered_after else {
        return Ok((events, None));
    };
    prop_assert_eq!(reported.assignment(), &solution);
    let adopted_bound = cost - instance.offset();
    for event in &events[offered_after..] {
        if let Some(upper_bound) = cutoff(event) {
            prop_assert_eq!(upper_bound, adopted_bound, "{:?}", event);
        }
    }
    Ok((events, Some(offered_after)))
}

/// Returns whether a search node opened after the first `offered_after`
/// events.
fn opened_after(events: &[RecordedSearch<i64>], offered_after: usize) -> bool {
    events[offered_after..]
        .iter()
        .any(|event| matches!(event, RecordedSearch::Open { .. }))
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn optimum_matches_brute_force_on_every_generator_i64(instance in instances(|draw| draw)) {
        check_optimum(&instance)?;
    }

    #[test]
    fn optimum_matches_brute_force_on_every_generator_dyadic_f64(
        instance in instances(|draw| draw as f64 / 8.0),
    ) {
        check_optimum(&instance)?;
    }

    #[test]
    fn node_limits_give_a_sound_partial_result(instance in instances(|draw| draw)) {
        let optimum = optimum(&instance);
        let configs = [CONFIGS[3], Config::DFS_BAB, CONFIGS[9], Config::DFS_BAB_WDEG];
        let directional = [CONFIGS[12], Config::DFS_BAB_FDAC, CONFIGS[15], Config::DFS_BAB_EDAC];
        for config in configs.into_iter().chain(directional).chain(HBFS).chain(LUBY).chain(DEE) {
            let nodes = solve_default(&instance, config).report.statistics.nodes;
            let mut limits = vec![1, nodes / 2, nodes.saturating_sub(1)];
            limits.retain(|&limit| (1..nodes).contains(&limit));
            limits.dedup();
            for limit in limits {
                let inputs = Inputs {
                    limits: Limits { nodes: Some(limit), ..Limits::default() },
                    ..Inputs::default()
                };
                let report = solve(&instance, config, &inputs).unwrap().report;
                prop_assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
                prop_assert_eq!(report.statistics.nodes, limit);
                prop_assert!(report.outcome.bound().is_some());
                check_partial_claims(&instance, &report.outcome, optimum)?;
            }
        }
    }

    #[test]
    fn weighted_degree_repeats_its_search(instance in instances(|draw| draw)) {
        for config in WEIGHTED {
            let full = solve_default(&instance, config).report;
            let repeat = solve_default(&instance, config).report;
            prop_assert_eq!(&repeat.outcome, &full.outcome);
            prop_assert_eq!(repeat.statistics.nodes, full.statistics.nodes);
            let inputs = Inputs {
                limits: Limits { nodes: Some((full.statistics.nodes / 2).max(1)), ..Limits::default() },
                ..Inputs::default()
            };
            let limited = solve(&instance, config, &inputs).unwrap().report;
            let repeat = solve(&instance, config, &inputs).unwrap().report;
            prop_assert_eq!(&repeat.outcome, &limited.outcome);
            prop_assert_eq!(repeat.statistics.nodes, limited.statistics.nodes);
        }
    }

    #[test]
    fn hbfs_repeats_its_search_under_a_node_limit(instance in instances(|draw| draw)) {
        for config in HBFS {
            let full = solve_default(&instance, config).report.statistics.nodes;
            for limit in [(full / 2).max(1), 1] {
                let inputs = Inputs {
                    limits: Limits { nodes: Some(limit), ..Limits::default() },
                    ..Inputs::default()
                };
                let limited = solve(&instance, config, &inputs).unwrap().report;
                let repeat = solve(&instance, config, &inputs).unwrap().report;
                prop_assert_eq!(&repeat.outcome, &limited.outcome);
                prop_assert_eq!(repeat.statistics.nodes, limited.statistics.nodes);
            }
        }
    }

    #[test]
    fn assumptions_restrict_the_solution(
        instance in generated(|draw| draw),
        draws in proptest::collection::vec(any::<(Index, Index, bool)>(), 1..=3),
    ) {
        let assumptions: Vec<Decision> = draws.into_iter().map(|draw| assumption(&instance, draw)).collect();
        let allowed: Vec<Assignment> = finite_assignments(&instance)
            .into_iter()
            .map(|priced| priced.assignment)
            .filter(|assignment| satisfies(assignment, &assumptions))
            .collect();
        let expected = best_accepted_cost(&instance, &allowed);
        let inputs = Inputs { assumptions: assumptions.clone(), ..Inputs::default() };
        // The named configuration seeds with RN, which ignores assumptions.
        for config in [Config::DFS_BAB, CONFIGS[4], CONFIGS[24]] {
            let outcome = solve(&instance, config, &inputs).unwrap().report.outcome;
            prop_assert_eq!(proven_optimum(&instance, &outcome), expected);
            if let Some(solution) = outcome.solution() {
                prop_assert!(satisfies(solution.assignment(), &assumptions));
            }
        }
    }

    #[test]
    fn the_root_bound_is_certified_and_bounds_every_allowed_assignment(
        instance in instances(|draw| draw),
        draws in proptest::collection::vec(any::<(Index, Index, bool)>(), 0..=2),
    ) {
        let assumptions: Vec<Decision> = draws.into_iter().map(|draw| assumption(&instance, draw)).collect();
        let costs: Vec<i64> = finite_assignments(&instance)
            .into_iter()
            .filter(|priced| satisfies(&priced.assignment, &assumptions))
            .map(|priced| priced.cost)
            .collect();
        for consistency in [Consistency::AcStar, Config::DFS_BAB_WDEG_EDAC_ALT.consistency] {
            let Some(root) = root_bound(&instance, consistency, &assumptions).unwrap() else {
                prop_assert!(costs.is_empty(), "{:?}", consistency);
                continue;
            };
            prop_assert_eq!(root.witness.check(&instance), Ok(()));
            prop_assert_eq!(root.value, root.witness.bound() + instance.offset());
            for &cost in &costs {
                prop_assert!(root.value <= cost, "{:?}: {} above {}", consistency, root.value, cost);
            }
        }
    }

    #[test]
    fn an_optimal_warm_start_finishes_optimal_without_improving_solutions(instance in instances(|draw| draw)) {
        let Some(warm_start) = least_optimal(&instance) else {
            return Ok(());
        };
        let inputs = Inputs { warm_start: Some(warm_start.clone()), ..Inputs::default() };
        for config in [Config::DFS_BAB, CONFIGS[4]] {
            let (solved, events) = solve_recorded(&instance, config, Stop::AtFixpoint, &inputs);
            let Outcome::Optimal { solution, .. } = &solved.report.outcome else {
                return Err(TestCaseError::fail(format!("{:?}", solved.report.outcome)));
            };
            prop_assert_eq!(solution.assignment(), &warm_start);
            prop_assert!(solutions(&events).is_empty());
        }
    }

    #[test]
    fn observer_sees_branches_improving_solutions_and_rising_bounds(instance in instances(|draw| draw)) {
        for config in UNSEEDED.into_iter().chain(HBFS).chain(LUBY) {
            check_events(&instance, config)?;
        }
    }

    #[test]
    fn root_certificate_checks(instance in instances(|draw| draw)) {
        let finite = finite_assignments(&instance);
        let certified = [Config::DFS_BAB, CONFIGS[4], CONFIGS[11], Config::DFS_BAB_FDAC, CONFIGS[14], CONFIGS[15], Config::DFS_BAB_EDAC, Config::HBFS_WDEG_EDAC, Config::DFS_BAB_WDEG_FDAC_ALT, Config::DFS_BAB_WDEG_EDAC_ALT, CONFIGS[31]];
        // Dead-end elimination moves no cost and keeps an optimum, so the
        // root's c₀ stays at most the optimum.
        for config in certified.into_iter().chain([CONFIGS[32], CONFIGS[33], CONFIGS[34], CONFIGS[35], CONFIGS[36]]) {
            let solved = solve_default(&instance, config);
            let Some(certificate) = root_certificate(&instance, &solved, config)? else {
                continue;
            };
            prop_assert_eq!(certificate.check(&instance), Ok(()));
            // A seeded root prunes options under the seed's bound, so the
            // certificate covers only the options that stay live. Without a
            // seed it bounds every finite assignment.
            let is_live = |assignment: &Assignment| {
                let mut options = assignment.iter().enumerate();
                options.all(|(node, &option)| certificate.domains[node].contains(option))
            };
            let covered = finite
                .iter()
                .filter(|priced| config.seed.is_none() || is_live(&priced.assignment));
            for priced in covered {
                prop_assert!(certificate.bound() + instance.offset() <= priced.cost);
            }
            // The root ended stable, below the seed's bound, which every
            // pruned option reaches, so the root bound is at most the optimum.
            if let Some(optimum) = finite.iter().map(|priced| priced.cost).min() {
                prop_assert!(certificate.bound() + instance.offset() <= optimum, "{:?}", config);
            }
        }
    }

    #[test]
    fn an_external_offer_during_the_solve_is_adopted(instance in instances(|draw| draw)) {
        if optimum(&instance).is_none() {
            return Ok(());
        }
        for config in UNSEEDED {
            for trigger in [Trigger::FirstBranch, Trigger::FirstSolution] {
                check_external_offer(&instance, config, trigger, &Inputs::default())?;
            }
        }
    }

    #[test]
    fn a_step_budget_keeps_claims_sound(instance in instances(|draw| draw), steps in 1..=4_u64) {
        let optimum = optimum(&instance);
        let configs = [CONFIGS[0], CONFIGS[4], Config::DFS_BAB, Config::DFS_BAB_RII, CONFIGS[9], Config::DFS_BAB_WDEG];
        for config in configs.into_iter().chain(DIRECTIONAL).chain(HBFS).chain(DEE) {
            let (solved, _) = solve_recorded(&instance, config, Stop::AfterSteps(steps), &Inputs::default());
            let outcome = &solved.report.outcome;
            check_partial_claims(&instance, outcome, optimum)?;
            // Without limits the root propagates, and an abandoned region
            // keeps a finite bound.
            if matches!(outcome.status(), Status::Feasible | Status::Unknown) {
                prop_assert!(outcome.bound().is_some());
            }
        }
    }
}

#[test]
fn three_colouring_k4_is_infeasible() {
    let instance = three_colouring_k4();
    for config in CONFIGS {
        let solved = solve_default(&instance, config);
        assert_eq!(solved.report.outcome, Outcome::Infeasible);
    }
}

#[test]
fn the_alternating_root_raises_the_root_bound_on_a_potts_grid() {
    let instance = potts_grid();
    // An unseeded solve that stops after the root reports its bound.
    let root_bound = |config: Config| {
        let inputs = Inputs {
            limits: Limits {
                nodes: Some(1),
                ..Limits::default()
            },
            ..Inputs::default()
        };
        let config = Config { seed: None, ..config };
        solve(&instance, config, &inputs).unwrap().report.outcome.bound()
    };
    assert_eq!(root_bound(Config::DFS_BAB_WDEG_EDAC), Some(25));
    assert_eq!(root_bound(Config::DFS_BAB_WDEG_EDAC_ALT), Some(26));
    assert_eq!(root_bound(Config::DFS_BAB_WDEG_FDAC), Some(25));
    assert_eq!(root_bound(Config::DFS_BAB_WDEG_FDAC_ALT), Some(26));
    assert_eq!(optimum(&instance), Some(26));
    for config in [Config::DFS_BAB_WDEG_EDAC, Config::DFS_BAB_WDEG_EDAC_ALT] {
        let outcome = solve_default(&instance, config).report.outcome;
        assert_eq!(proven_optimum(&instance, &outcome), Some(26));
    }
}

/// Counts the RII eliminations of a search graph's kernel events, split at
/// the stable root's history drop, which comes after every pass of the root
/// and before the first branch.
#[derive(Debug, Default)]
struct RiiEliminations {
    at_root: usize,
    below_root: usize,
    is_below_root: bool,
}

impl<C> working::Observer<C> for &mut RiiEliminations {
    fn observe(&mut self, event: Event<'_, C>) {
        match event.kind {
            EventKind::HistoryDropped { .. } => self.is_below_root = true,
            EventKind::NodeEliminated { elimination, .. }
                if matches!(elimination.rule, EliminationRule::DegreeTwo { .. }) =>
            {
                if self.is_below_root {
                    self.below_root += 1;
                } else {
                    self.at_root += 1;
                }
            }
            _ => {}
        }
    }
}

#[test]
fn rii_at_the_root_only_eliminates_at_the_root_and_never_below_it() {
    let instance = soft_k4_with_a_degree_two_node();
    let solve_counted = |config: Config| {
        let mut eliminations = RiiEliminations::default();
        let solved = solve_shared(
            &instance,
            config,
            Stop::AtFixpoint,
            &Inputs::default(),
            &Incumbent::new(),
            &mut SearchRecorder::default(),
            &mut Unobserved,
            &mut eliminations,
        )
        .unwrap();
        assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum(&instance));
        assert!(solved.report.statistics.nodes > 1, "{config:?} did not search");
        eliminations
    };
    let root_only = solve_counted(Config::DFS_BAB_WDEG_EDAC_RII_ROOT);
    assert!(root_only.at_root > 0, "{root_only:?}");
    assert_eq!(root_only.below_root, 0);
    // The same search with RII at every node eliminates below the root, so
    // the count above would see it.
    let during_search = solve_counted(Config::DFS_BAB_WDEG_EDAC_RII);
    assert!(during_search.below_root > 0, "{during_search:?}");
}

#[test]
fn branching_modes_and_orderings_agree() {
    for instance in [soft_k4(), three_colouring_k4()] {
        let expected = optimum(&instance);
        for config in CONFIGS {
            let report = solve_default(&instance, config).report;
            // Bucket elimination solves these narrow roots without branching.
            assert!(
                config.bucket_elimination || report.statistics.nodes > 1,
                "{config:?} did not branch"
            );
            assert_eq!(proven_optimum(&instance, &report.outcome), expected);
        }
    }
}

#[test]
fn observer_sees_a_solution_and_a_branch_on_a_fixed_instance() {
    let instance = soft_k4();
    for config in UNSEEDED {
        let (_, events) = solve_recorded(&instance, config, Stop::AtFixpoint, &Inputs::default());
        assert!(nodes_below_root(&events) > 0);
        assert!(!solutions(&events).is_empty());
        assert!(lower_bounds(&events).len() > 1, "the bound never rose: {events:?}");
        check_events(&instance, config).unwrap();
    }
}

#[test]
fn an_external_offer_is_adopted_on_a_fixed_instance() {
    let instance = soft_k4();
    for config in UNSEEDED {
        for trigger in [Trigger::FirstBranch, Trigger::FirstSolution] {
            let (events, offered_after) = check_external_offer(&instance, config, trigger, &Inputs::default()).unwrap();
            let offered_after = offered_after.expect("the trigger fired");
            assert!(
                opened_after(&events, offered_after),
                "{config:?} at {trigger:?} opened nothing after the offer"
            );
        }
    }
}

/// The search first adopts a worse warm start, and then an external offer of
/// the optimum at a later epoch.
#[test]
fn a_better_offer_after_an_adopted_one_is_adopted() {
    let instance = soft_k4();
    let optimum = optimum(&instance).unwrap();
    let worst = finite_assignments(&instance)
        .into_iter()
        .max_by_key(|priced| priced.cost)
        .unwrap();
    assert!(worst.cost > optimum);
    let inputs = Inputs {
        warm_start: Some(worst.assignment),
        ..Inputs::default()
    };
    for config in UNSEEDED {
        let (events, offered_after) = check_external_offer(&instance, config, Trigger::FirstBranch, &inputs).unwrap();
        let offered_after = offered_after.expect("the search branched");
        let before: Vec<i64> = events[..offered_after].iter().filter_map(cutoff).collect();
        assert!(
            !before.is_empty() && before.iter().all(|&bound| bound == worst.cost - instance.offset()),
            "{config:?} did not adopt the warm start before the offer: {events:?}"
        );
        assert!(
            opened_after(&events, offered_after),
            "{config:?} opened nothing after the offer"
        );
    }
}

/// Keeps the progress that a public observer receives, and stops at the
/// first solution if asked to.
#[derive(Default)]
struct Progress {
    solutions: Vec<(i64, Assignment)>,
    bounds: Vec<i64>,
    stops_at_solution: bool,
}

impl Observer<i64> for Progress {
    fn on_solution(&mut self, cost: i64, assignment: &[usize]) -> ControlFlow<()> {
        self.solutions.push((cost, assignment.to_vec()));
        if self.stops_at_solution {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn on_bound(&mut self, bound: i64) -> ControlFlow<()> {
        self.bounds.push(bound);
        ControlFlow::Continue(())
    }
}

#[test]
fn a_public_observer_sees_the_solutions_and_bounds_of_the_search() {
    let instance = soft_k4();
    for config in UNSEEDED {
        let (expected, events) = solve_recorded(&instance, config, Stop::AtFixpoint, &Inputs::default());
        let mut progress = Progress::default();
        let solved = solve_observed(&instance, config, &Inputs::default(), &mut progress).unwrap();
        assert_eq!(solved.report.outcome, expected.report.outcome);
        assert_eq!(progress.solutions, solutions(&events));
        assert_eq!(progress.bounds, lower_bounds(&events));
    }
}

#[test]
fn a_public_observer_stops_the_search() {
    let instance = soft_k4();
    let (_, events) = solve_recorded(&instance, UNSEEDED[0], Stop::AtFixpoint, &Inputs::default());
    let first_solution = events
        .iter()
        .position(|event| matches!(event, RecordedSearch::Solution { .. }))
        .unwrap();
    let mut progress = Progress {
        stops_at_solution: true,
        ..Progress::default()
    };
    let solved = solve_observed(&instance, UNSEEDED[0], &Inputs::default(), &mut progress).unwrap();
    assert!(matches!(solved.report.outcome, Outcome::Feasible { .. }));
    assert_eq!(progress.solutions, solutions(&events[..=first_solution]));
    // Nothing comes after the stop.
    assert_eq!(progress.bounds, lower_bounds(&events[..first_solution]));
}

#[test]
fn a_zero_time_limit_stops_before_the_root() {
    let instance = soft_k4();
    let inputs = Inputs {
        limits: Limits {
            time: Some(Duration::ZERO),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    let seeded = solve(&instance, Config::DFS_BAB, &inputs).unwrap();
    assert!(matches!(seeded.report.outcome, Outcome::Feasible { bound: None, .. }));
    assert_eq!(seeded.report.statistics.nodes, 0);

    let unseeded = solve(&instance, CONFIGS[0], &inputs).unwrap();
    assert_eq!(unseeded.report.outcome, Outcome::Unknown { bound: None });
}

#[test]
fn a_tampered_root_bound_certificate_is_rejected() {
    let instance = soft_k4();
    let root = root_bound(&instance, Config::DFS_BAB_EDAC.consistency, &[])
        .unwrap()
        .unwrap();
    assert_eq!(root.witness.check(&instance), Ok(()));
    assert!(root.value <= optimum(&instance).unwrap());

    let mut raised = root.witness.clone();
    raised.bound += 1;
    assert_eq!(raised.check(&instance), Err(Rejection::Bound));
    // AC* leaves node 0 an option of zero cost, which moving one more unit
    // into the bound makes negative.
    let mut moved = root.witness.clone();
    moved.projected[0] += 1;
    moved.bound += 1;
    assert!(matches!(moved.check(&instance), Err(Rejection::NegativeUnary { .. })));
}

#[test]
fn an_infeasible_root_has_no_root_bound_and_an_invalid_assumption_is_refused() {
    let mut builder = Instance::<i64>::builder();
    let nodes = [
        builder.add_node(vec![0, 1]).unwrap(),
        builder.add_node(vec![1, 0]).unwrap(),
    ];
    let forbidden = builder.add_matrix(2, 2, vec![INF; 4]).unwrap();
    builder.add_edge(nodes[0], nodes[1], forbidden).unwrap();
    let infeasible = builder.build().unwrap();
    assert_eq!(root_bound(&infeasible, Consistency::AcStar, &[]), Ok(None));

    let missing = Decision::Assign {
        node: NodeId::new(2),
        option: 0,
    };
    assert_eq!(
        root_bound(&infeasible, Consistency::AcStar, &[missing]),
        Err(SolveError::InvalidAssumption(missing))
    );
}

#[test]
fn invalid_inputs_are_refused() {
    let instance = soft_k4();
    let solve_with = |inputs: Inputs| solve(&instance, Config::DFS_BAB, &inputs).err();

    let missing_node = Decision::Assign {
        node: NodeId::new(4),
        option: 0,
    };
    let missing_option = Decision::Remove {
        node: NodeId::new(0),
        option: 3,
    };
    for assumption in [missing_node, missing_option] {
        let inputs = Inputs {
            assumptions: vec![assumption],
            ..Inputs::default()
        };
        assert_eq!(solve_with(inputs), Some(SolveError::InvalidAssumption(assumption)));
    }

    let short = Inputs {
        warm_start: Some(vec![0, 1, 2]),
        ..Inputs::default()
    };
    assert_eq!(
        solve_with(short),
        Some(SolveError::InvalidWarmStart(Violation::WrongLength {
            expected: 4,
            found: 3
        }))
    );

    let colouring = three_colouring_k4();
    let forbidden = Inputs {
        warm_start: Some(vec![0, 0, 1, 2]),
        ..Inputs::default()
    };
    assert!(matches!(
        solve(&colouring, Config::DFS_BAB, &forbidden),
        Err(SolveError::InvalidWarmStart(Violation::ForbiddenPair { .. }))
    ));

    let fixing = Decision::Assign {
        node: NodeId::new(0),
        option: 1,
    };
    let outside = Inputs {
        assumptions: vec![fixing],
        warm_start: Some(vec![0, 1, 2, 0]),
        ..Inputs::default()
    };
    assert_eq!(
        solve_with(outside),
        Some(SolveError::WarmStartOutsideAssumption(fixing))
    );
}

#[test]
fn each_named_configuration_has_its_id() {
    assert_eq!(Config::DFS_BAB.id(), Some("pbqp.dfs_bab"));
    assert_eq!(Config::DFS_BAB_RII.id(), Some("pbqp.dfs_bab_rii"));
    assert_eq!(Config::DFS_BAB_WDEG.id(), Some("pbqp.dfs_bab_wdeg"));
    assert_eq!(Config::DFS_BAB_FDAC.id(), Some("pbqp.dfs_bab_fdac"));
    assert_eq!(Config::DFS_BAB_EDAC.id(), Some("pbqp.dfs_bab_edac"));
    assert_eq!(Config::DFS_BAB_RATIO.id(), Some("pbqp.dfs_bab_ratio"));
    assert_eq!(Config::DFS_BAB_MAX_DEGREE.id(), Some("pbqp.dfs_bab_max_degree"));
    assert_eq!(Config::DFS_BAB_WDEG_FDAC.id(), Some("pbqp.dfs_bab_wdeg_fdac"));
    assert_eq!(Config::DFS_BAB_WDEG_EDAC.id(), Some("pbqp.dfs_bab_wdeg_edac"));
    assert_eq!(Config::DFS_BAB_WDEG_FDAC_RII.id(), Some("pbqp.dfs_bab_wdeg_fdac_rii"));
    assert_eq!(Config::DFS_BAB_WDEG_EDAC_RII.id(), Some("pbqp.dfs_bab_wdeg_edac_rii"));
    assert_eq!(Config::HBFS_WDEG_EDAC.id(), Some("pbqp.hbfs_wdeg_edac"));
    assert_eq!(Config::DFS_BAB_WDEG_EDAC_LUBY.id(), Some("pbqp.dfs_bab_wdeg_edac_luby"));
    assert_eq!(Config::PHBFS_WDEG_EDAC.id(), Some("pbqp.phbfs_wdeg_edac"));
    assert_eq!(Config::DFS_BAB_WDEG_FDAC_ALT.id(), Some("pbqp.dfs_bab_wdeg_fdac_alt"));
    assert_eq!(Config::DFS_BAB_WDEG_EDAC_ALT.id(), Some("pbqp.dfs_bab_wdeg_edac_alt"));
    assert_eq!(Config::DFS_BAB_WDEG_EDAC_DEE.id(), Some("pbqp.dfs_bab_wdeg_edac_dee"));
    assert_eq!(
        Config::DFS_BAB_WDEG_EDAC_DEE_SNS.id(),
        Some("pbqp.dfs_bab_wdeg_edac_dee_sns")
    );
    assert_eq!(Config::DHBFS_WDEG_EDAC.id(), Some("pbqp.dhbfs_wdeg_edac"));
    assert_eq!(
        Config::DFS_BAB_MAX_DEGREE_EDAC.id(),
        Some("pbqp.dfs_bab_max_degree_edac")
    );
    assert_eq!(Config::DFS_BAB_EDAC_LUBY.id(), Some("pbqp.dfs_bab_edac_luby"));
    assert_eq!(
        Config::DFS_BAB_MAX_DEGREE_EDAC_LUBY.id(),
        Some("pbqp.dfs_bab_max_degree_edac_luby")
    );
    assert_eq!(Config::HBFS_EDAC.id(), Some("pbqp.hbfs_edac"));
    assert_eq!(Config::HBFS_MAX_DEGREE_EDAC.id(), Some("pbqp.hbfs_max_degree_edac"));
    assert_eq!(Config::DFS_BAB_WDEG_VAC_ROOT.id(), Some("pbqp.dfs_bab_wdeg_vac_root"));
    assert_eq!(Config::DFS_BAB_WDEG_VAC.id(), Some("pbqp.dfs_bab_wdeg_vac"));
    assert_eq!(Config::DFS_BAB_WDEG_EDAC_LAP.id(), Some("pbqp.dfs_bab_wdeg_edac_lap"));
    assert_eq!(
        Config::DFS_BAB_WDEG_EDAC_SUBST.id(),
        Some("pbqp.dfs_bab_wdeg_edac_subst")
    );
    assert_eq!(Config::DFS_BAB_WDEG_EDAC_BE.id(), Some("pbqp.dfs_bab_wdeg_edac_be"));
    assert_eq!(
        Config::DFS_BAB_WDEG_EDAC_RII_ROOT.id(),
        Some("pbqp.dfs_bab_wdeg_edac_rii_root")
    );
    assert_eq!(Config::DFS_BAB_WDEG_EDAC_DDS.id(), Some("pbqp.dfs_bab_wdeg_edac_dds"));
    assert_eq!(CONFIGS[34].id(), None);
    for (config, id) in Config::NAMED {
        assert_eq!(Config::from_id(id), Some(config));
    }
    assert_eq!(CONFIGS[31].id(), None);
    assert_eq!(CONFIGS[27].id(), None);
    assert_eq!(CONFIGS[11].id(), None);
    assert_eq!(CONFIGS[24].id(), None);
    let other_budget = Config {
        consistency: Consistency::Edac {
            budget: 1,
            root: RootDac::Once,
        },
        ..Config::DFS_BAB
    };
    assert_eq!(other_budget.id(), None);
    assert_eq!(CONFIGS[0].id(), None);
    assert_eq!(CONFIGS[8].id(), None);
}

/// An HBFS search whose incumbent comes to prune an open node: the node is
/// discarded, with its bound at the cutoff, and the search proves the optimum.
#[test]
fn hbfs_discards_an_open_node_that_the_incumbent_prunes() {
    let parameters = Regalloc {
        nodes: 8,
        program_points: 10,
        max_live_range: 5,
        registers: 2,
        single_percent: 50,
        remat_percent: 30,
        coalesce_percent: 20,
        max_cost: 9,
    };
    let instance = regalloc(&parameters, 79, |draw| draw).unwrap();
    let config = Config::HBFS_WDEG_EDAC;
    let (solved, events) = solve_recorded(&instance, config, Stop::AtFixpoint, &Inputs::default());
    assert!(
        events
            .iter()
            .any(|event| matches!(event, RecordedSearch::Discard { .. })),
        "{events:?}"
    );
    assert_eq!(solved.report.outcome.status(), Status::Optimal);
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum(&instance));
    check_events(&instance, config).unwrap();
}

/// dom/wdeg that logs, for each node it selects, how many failures it had
/// learned from, so that a test can see what a restarted run inherits.
#[derive(Clone)]
struct LearningLog<'l> {
    order: WeightedDegree,
    failures: u64,
    selections: &'l Mutex<Vec<u64>>,
}

impl NodeOrder for LearningLog<'_> {
    fn select<C: Cost, Obs: working::Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        candidates: impl Iterator<Item = NodeId>,
    ) -> Option<NodeId> {
        let node = self.order.select(graph, candidates);
        if node.is_some() {
            self.selections.lock().unwrap().push(self.failures);
        }
        node
    }

    fn record_failure<C: Cost, Obs: working::Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        failure: Failure,
    ) {
        self.failures += 1;
        self.order.record_failure(graph, failure);
    }
}

#[test]
fn a_restart_keeps_the_learned_weights_and_the_incumbent() {
    let instance = soft_k4();
    let config = CONFIGS[27];
    let incumbent = Incumbent::new();
    let mut view = IncumbentView::new(&instance, &incumbent);
    let mut recorder = SearchRecorder::default();
    let selections = Mutex::new(Vec::new());
    let order = LearningLog {
        order: WeightedDegree::default(),
        failures: 0,
        selections: &selections,
    };
    let setup = Setup {
        branching: config.branching,
        settings: Settings::new(search_classes(config)),
        root_dac: root_dac(config.consistency),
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
    };
    let control = Control::new(Limits::default(), CancelSignal::default());
    let super::Strategy::LubyDfs { unit } = config.strategy else {
        unreachable!("the configuration restarts");
    };
    let solved = dfs::run(
        &instance,
        setup,
        order,
        &[],
        &control,
        &mut view,
        &mut recorder,
        NoObserver,
        Some(unit),
        None,
        None,
        Composition::Unsplit,
    );
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum(&instance));

    // Each `Open` follows one selection. The root that each restart opens
    // again is chosen by the ordering that learned every failure before it,
    // and branches first on the incumbent's option.
    let selections = selections.into_inner().unwrap();
    let mut opened = 0;
    let mut failures = 0;
    let mut best: Option<Assignment> = None;
    let mut restarts = 0;
    let mut events = recorder.0.iter().peekable();
    while let Some(event) = events.next() {
        match event {
            RecordedSearch::Open { .. } => opened += 1,
            RecordedSearch::Fail { .. } => failures += 1,
            RecordedSearch::Solution { assignment, .. } => best = Some(assignment.clone()),
            RecordedSearch::Restart => {
                restarts += 1;
                assert!(matches!(events.next(), Some(RecordedSearch::Open { path, .. }) if path.is_empty()));
                assert_eq!(selections[opened], failures);
                opened += 1;
                let incumbent = best
                    .as_ref()
                    .expect("soft_k4 finds a solution before its first failure");
                let first =
                    events.find(|event| matches!(event, RecordedSearch::Branch { .. } | RecordedSearch::Prune { .. }));
                if let Some(RecordedSearch::Branch {
                    decision: Decision::Assign { node, option },
                    ..
                }) = first
                {
                    assert_eq!(*option, incumbent[node.index()]);
                } else {
                    panic!("the restarted root first assigns the incumbent's option, not {first:?}");
                }
            }
            _ => {}
        }
    }
    assert!(restarts > 1, "a unit of one failure restarts soft_k4");
}

/// The local-search seed offers RN's solution, then descent's improvements
/// on it, and branch and bound starts with descent's cost as its cutoff.
#[test]
fn the_local_search_seed_tightens_the_first_cutoff() {
    let parameters = crate::generators::Uniform {
        nodes: 30,
        max_options: 4,
        edge_percent: 30,
        forbidden_percent: 2,
        max_magnitude: 100,
    };
    let seed = Config::DFS_BAB_WDEG_EDAC_LS.local_search.unwrap();
    let descent = crate::local_search::Config {
        method: seed.method,
        seed: 0,
    };
    let moves = Limits {
        nodes: Some(seed.moves.get()),
        ..Limits::default()
    };
    // The first instance on which descent improves on RN.
    let (instance, rn_cost, descent_cost) = (0..)
        .find_map(|draw| {
            let instance = crate::generators::uniform(&parameters, draw, |cost| cost).unwrap();
            let rn = heuristic::solve(&instance, heuristic::Config::RN_LLVM);
            let rn_cost = rn.outcome.solution()?.cost();
            let improved = crate::local_search::solve(&instance, descent, moves);
            let descent_cost = improved.outcome.solution()?.cost();
            (descent_cost < rn_cost).then_some((instance, rn_cost, descent_cost))
        })
        .unwrap();

    let mut recorder = SearchRecorder::default();
    let inputs = Inputs {
        limits: Limits {
            nodes: Some(1),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    solve_shared(
        &instance,
        Config::DFS_BAB_WDEG_EDAC_LS,
        Stop::AtFixpoint,
        &inputs,
        &Incumbent::new(),
        &mut recorder,
        &mut Unobserved,
        NoObserver,
    )
    .unwrap();
    let events = recorder.0;
    let first_path = events.iter().position(|event| cutoff(event).is_some()).unwrap();
    let seeded: Vec<i64> = solutions(&events[..first_path])
        .into_iter()
        .map(|(cost, _)| cost)
        .collect();
    assert_eq!(seeded.first(), Some(&rn_cost));
    assert_eq!(seeded.last(), Some(&descent_cost));
    assert_eq!(cutoff(&events[first_path]), Some(descent_cost - instance.offset()));
}

mod bucket_elimination;
mod cancellation;
mod clique_slot;
mod configuration_text;
mod deterministic_hbfs;
mod discrepancies;
mod nested_components;
mod parallel_hbfs;
mod portfolios;
mod primal_workers;
mod range_faults;
mod root_components;
mod substitution;
mod symmetry;
mod vac;
