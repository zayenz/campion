//! Tests of register symmetry ([`Config::symmetry`]): the optimum and every
//! removal against brute force on every generator and on register-allocation
//! instances under assumptions, warm starts and limits, no removal after a
//! closure that holds a cut or a stopped propagation, the removals on a
//! pigeonhole clique, the unsplit solve and the refusals.

use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};

use super::clique_slot::{flat_sized, interference, pigeonhole};
use super::*;
use crate::exact::Strategy as Search;
use crate::testing::Priced;

const SYM: Config = Config::DFS_BAB_WDEG_EDAC_SYM;
const UNSEEDED_SYM: Config = Config { seed: None, ..SYM };

/// Register symmetry seeded and unseeded, with a local-search seed, beside
/// the LAP clique bound, VAC at the root and below it, RII at the root and
/// during search, RM and bucket elimination, under each other ordering, and
/// under AC* alone.
const SYMMETRIC: [Config; 13] = [
    SYM,
    UNSEEDED_SYM,
    Config {
        local_search: Config::DFS_BAB_WDEG_EDAC_LS.local_search,
        ..SYM
    },
    Config {
        seed: None,
        symmetry: true,
        ..Config::DFS_BAB
    },
    Config {
        lap: true,
        ..UNSEEDED_SYM
    },
    Config {
        vac: Some(Vac {
            scale: NonZeroU32::new(1000).expect("the scale is not zero"),
            depth: 2,
        }),
        ..UNSEEDED_SYM
    },
    Config {
        rii: Rii::Root,
        ..UNSEEDED_SYM
    },
    Config {
        rii: Rii::Search,
        ..UNSEEDED_SYM
    },
    Config {
        rm: true,
        ..UNSEEDED_SYM
    },
    Config {
        bucket_elimination: true,
        ..UNSEEDED_SYM
    },
    Config {
        order: Order::Rule(Selection::Llvm),
        ..UNSEEDED_SYM
    },
    Config {
        order: Order::Rule(Selection::Ratio),
        ..UNSEEDED_SYM
    },
    Config {
        order: Order::Rule(Selection::MaxDegree),
        ..UNSEEDED_SYM
    },
];

/// A one-worker portfolio of the LAP clique bound with register symmetry.
const LAP_SYM: &str = "pbqp.dfs_bab_wdeg_edac_lap(sym=on)";

/// A portfolio whose symmetric workers adopt the regions that the default
/// configuration closed.
const SHARING: &str = "share=on; pbqp.dfs_bab_wdeg_edac_sym, pbqp.dfs_bab_wdeg_edac(seed=none), \
                       pbqp.dfs_bab_wdeg_edac_lap(sym=on)";

/// The limits that a drawn solve stops or cuts at.
#[derive(Debug, Clone, Copy)]
struct DrawnLimits {
    discrepancies: u64,
    nodes: u64,
    /// The steps after which each propagation stops.
    steps: u64,
}

fn drawn_limits() -> impl Strategy<Value = DrawnLimits> {
    (0..=2_u64, 1..=12_u64, 1..=4_u64).prop_map(|(discrepancies, nodes, steps)| DrawnLimits {
        discrepancies,
        nodes,
        steps,
    })
}

/// Checks that every configuration of [`SYMMETRIC`], [`LAP_SYM`] and
/// [`SHARING`] prove the least cost of the assignments that satisfy
/// `inputs`' assumptions; that under each of `limits`, every configuration
/// claims nothing that this cost contradicts; and that every removal of
/// these solves keeps the rule ([`check_removals`]).
fn check(instance: &Instance<i64>, inputs: &Inputs, limits: DrawnLimits) -> Result<(), TestCaseError> {
    let finite = allowed_assignments(instance, &inputs.assumptions);
    let allowed: Vec<Assignment> = finite.iter().map(|priced| priced.assignment.clone()).collect();
    let expected = best_accepted_cost(instance, &allowed);
    let cut = Inputs {
        discrepancy_limit: Some(limits.discrepancies),
        ..inputs.clone()
    };
    let few_nodes = Inputs {
        limits: Limits {
            nodes: Some(limits.nodes),
            ..Limits::default()
        },
        ..inputs.clone()
    };
    for config in SYMMETRIC {
        let (solved, events) = solve_recorded(instance, config, Stop::AtFixpoint, inputs);
        let found = proven_optimum(instance, &solved.report.outcome);
        prop_assert_eq!(found, expected, "{:?}", config);
        check_removals(&finite, config, &events)?;
        for (stop, inputs) in [
            (Stop::AtFixpoint, &cut),
            (Stop::AtFixpoint, &few_nodes),
            (Stop::AfterSteps(limits.steps), inputs),
        ] {
            let (solved, events) = solve_recorded(instance, config, stop, inputs);
            check_partial_claims(instance, &solved.report.outcome, expected)?;
            check_removals(&finite, config, &events)?;
        }
    }
    for (portfolio, threads) in [(LAP_SYM, 1), (SHARING, 3)] {
        let portfolio: Portfolio = portfolio.parse().unwrap();
        let inputs = Inputs {
            threads: NonZeroUsize::new(threads).expect("a portfolio has a thread"),
            ..inputs.clone()
        };
        let solved = solve_portfolio(instance, &portfolio, &inputs).unwrap();
        prop_assert_eq!(proven_optimum(instance, &solved.report.outcome), expected);
    }
    Ok(())
}

/// Returns the finite assignments of `instance` that satisfy `assumptions`.
fn allowed_assignments(instance: &Instance<i64>, assumptions: &[Decision]) -> Vec<Priced<i64>> {
    let mut finite = finite_assignments(instance);
    finite.retain(|priced| satisfies(&priced.assignment, assumptions));
    finite
}

/// Checks each option that `config` removed beside a branch's own in the
/// solve that recorded `events`. No assignment of `finite`, the ones that
/// the solve's assumptions allow, takes the option, satisfies the path's
/// `Assign` decisions and costs less than both the cutoff and the bound of
/// every region abandoned before. And the closure that the removal follows
/// holds no cut and no stopped propagation.
fn check_removals(finite: &[Priced<i64>], config: Config, events: &[RecordedSearch<i64>]) -> Result<(), TestCaseError> {
    for after in removals_after_closures(events) {
        prop_assert!(after.is_clean() || after.removed == 0, "{:?}: {:?}", config, after);
    }
    let scale = config.vac.map_or(1, |vac| i64::from(vac.scale.get()));
    let mut abandoned = INF;
    for (index, event) in events.iter().enumerate() {
        let (path, bound, upper_bound) = match event {
            RecordedSearch::Cut { bound, .. } => {
                abandoned = abandoned.min(*bound);
                continue;
            }
            RecordedSearch::Branch {
                path,
                bound,
                upper_bound,
                ..
            } => (path, *bound, *upper_bound),
            _ => continue,
        };
        let Some(reached) = reached_path(events, index) else {
            abandoned = abandoned.min(bound);
            continue;
        };
        let assigned: Vec<Decision> = path
            .iter()
            .copied()
            .filter(|decision| matches!(decision, Decision::Assign { .. }))
            .collect();
        for removal in &reached[path.len() + 1..] {
            let lost = finite.iter().find(|priced| {
                priced.cost * scale < upper_bound.min(abandoned)
                    && satisfies(&priced.assignment, &assigned)
                    && !removal.permits(priced.assignment[removal.node().index()])
            });
            prop_assert!(
                lost.is_none(),
                "{:?}: {:?} below {:?} loses {:?}",
                config,
                removal,
                path,
                lost
            );
        }
    }
    Ok(())
}

/// The random draws of a solve's assumptions and warm start.
#[derive(Debug, Clone)]
struct DrawnInputs {
    /// Up to two assumptions, on different nodes.
    assumptions: Vec<(Index, Index, bool)>,
    /// The warm start among the finite assignments that satisfy the
    /// assumptions, if there is one.
    warm: Option<Index>,
}

fn drawn_inputs() -> impl Strategy<Value = DrawnInputs> {
    (
        proptest::collection::vec(any::<(Index, Index, bool)>(), 0..=2),
        any::<Option<Index>>(),
    )
        .prop_map(|(assumptions, warm)| DrawnInputs { assumptions, warm })
}

impl DrawnInputs {
    fn on(&self, instance: &Instance<i64>) -> Inputs {
        let mut assumptions: Vec<Decision> = Vec::new();
        for &drawn in &self.assumptions {
            let drawn = assumption(instance, drawn);
            if assumptions.iter().all(|earlier| earlier.node() != drawn.node()) {
                assumptions.push(drawn);
            }
        }
        let finite = allowed_assignments(instance, &assumptions);
        let warm_start = self
            .warm
            .filter(|_| !finite.is_empty())
            .map(|warm| finite[warm.index(finite.len())].assignment.clone());
        Inputs {
            assumptions,
            warm_start,
            ..Inputs::default()
        }
    }
}

/// Register allocations whose registers are interchangeable but for one
/// drawn perturbation: a connected interference graph, so each register is
/// one fragment over all nodes, with affinities between nodes that do not
/// interfere. A swap of two registers moves options at every node, so a
/// removal that forgets the path's assignments loses an optimum here.
fn interchangeable_registers() -> impl Strategy<Value = Instance<i64>> {
    (3..=5_usize, 2..=3_usize, any::<bool>())
        .prop_flat_map(|(nodes, registers, spills)| {
            (
                Just((registers, spills)),
                proptest::collection::vec((0..=5_i64, 0..=2_i64), nodes),
                // Per node pair: whether the pair interferes, its affinity's
                // cost of two different registers, and of the same one.
                proptest::collection::vec((0..100_u32, 0..=3_i64, 0..=1_i64), nodes * nodes),
                proptest::collection::vec(any::<Index>(), nodes),
                proptest::option::of((0..nodes, 0..registers)),
            )
        })
        .prop_map(|((registers, spills), costs, pairs, parents, perturbed)| {
            let first_register = usize::from(spills);
            let options = first_register + registers;
            let mut builder = Instance::builder();
            let nodes: Vec<NodeId> = costs
                .iter()
                .enumerate()
                .map(|(node, &(spill, register))| {
                    let mut unary = vec![register; options];
                    if spills {
                        unary[0] = spill;
                    }
                    if let Some((perturbed, register)) = perturbed
                        && perturbed == node
                    {
                        unary[first_register + register] += 1;
                    }
                    builder.add_node(unary).unwrap()
                })
                .collect();
            for (second, parent) in parents.iter().enumerate().skip(1) {
                let parent = parent.index(second);
                for first in 0..second {
                    let (interferes, differ, same) = pairs[first * nodes.len() + second];
                    let (differ, same) = if first == parent || interferes < 40 {
                        (0, INF)
                    } else {
                        (differ, same)
                    };
                    let matrix: Vec<i64> = (0..options * options)
                        .map(|entry| {
                            let (row, col) = (entry / options, entry % options);
                            if row.min(col) < first_register {
                                0
                            } else if row == col {
                                same
                            } else {
                                differ
                            }
                        })
                        .collect();
                    let matrix = builder.add_matrix(options, options, matrix).unwrap();
                    builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
                }
            }
            builder.build().unwrap()
        })
}

/// How a `Remove` branch of a recorded search went: its option, whether the
/// region of its `Assign` sibling holds a cut or a propagation that its step
/// budget stopped, and how many options the search removed beside the
/// branch's own.
#[derive(Debug, Clone, Copy)]
struct AfterClosure {
    option: usize,
    has_cut: bool,
    has_stop: bool,
    removed: usize,
}

impl AfterClosure {
    fn is_clean(&self) -> bool {
        !self.has_cut && !self.has_stop
    }
}

/// Returns the path of the search node that the branch at `branch` of
/// `events` reaches: of its `Open`, `Fail` or `Leaf`, after any solution and
/// bound events. `None` if the branch's propagation stopped.
fn reached_path(events: &[RecordedSearch<i64>], branch: usize) -> Option<&[Decision]> {
    let next = events[branch + 1..].iter().find(|event| {
        !matches!(
            event,
            RecordedSearch::Solution { .. } | RecordedSearch::LowerBound { .. }
        )
    })?;
    match next {
        RecordedSearch::Open { path, .. } | RecordedSearch::Fail { path, .. } | RecordedSearch::Leaf { path, .. } => {
            Some(path)
        }
        _ => None,
    }
}

/// Returns how each `Remove` branch of `events` whose propagation finished
/// went. A branch whose propagation stopped is followed by no `Open`, `Fail`
/// or `Leaf`.
fn removals_after_closures(events: &[RecordedSearch<i64>]) -> Vec<AfterClosure> {
    let mut found = Vec::new();
    for (index, event) in events.iter().enumerate() {
        let RecordedSearch::Branch {
            path,
            decision: decision @ Decision::Remove { node, option },
            ..
        } = event
        else {
            continue;
        };
        let Some(reached) = reached_path(events, index) else {
            continue;
        };
        let sibling = Decision::Assign {
            node: *node,
            option: *option,
        };
        // The sibling's region runs from its branch, or the prune or cut
        // that settled it, to this branch.
        let start = events[..index]
            .iter()
            .rposition(|earlier| match earlier {
                RecordedSearch::Branch {
                    path: earlier_path,
                    decision,
                    ..
                }
                | RecordedSearch::Prune {
                    path: earlier_path,
                    decision,
                    ..
                }
                | RecordedSearch::Cut {
                    path: earlier_path,
                    decision,
                    ..
                } => earlier_path == path && *decision == sibling,
                _ => false,
            })
            .expect("an `Assign` sibling leaves before its `Remove`");
        let region = start..index;
        let has_cut = events[region.clone()]
            .iter()
            .any(|event| matches!(event, RecordedSearch::Cut { .. }));
        let has_stop = region
            .into_iter()
            .any(|at| matches!(events[at], RecordedSearch::Branch { .. }) && reached_path(events, at).is_none());
        assert_eq!(reached.get(path.len()), Some(decision));
        found.push(AfterClosure {
            option: *option,
            has_cut,
            has_stop,
            removed: reached.len() - path.len() - 1,
        });
    }
    found
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn symmetry_keeps_the_optimum_on_every_generator(
        instance in instances(|cost| cost),
        inputs in drawn_inputs(),
        limits in drawn_limits(),
    ) {
        check(&instance, &inputs.on(&instance), limits)?;
    }

    #[test]
    fn symmetry_keeps_the_optimum_on_flat_instances(
        instance in flat_sized(2..=7, 1..=4, 50),
        inputs in drawn_inputs(),
        limits in drawn_limits(),
    ) {
        check(&instance, &inputs.on(&instance), limits)?;
    }

    #[test]
    fn symmetry_keeps_the_optimum_on_interchangeable_registers(
        instance in interchangeable_registers(),
        inputs in drawn_inputs(),
        limits in drawn_limits(),
    ) {
        check(&instance, &inputs.on(&instance), limits)?;
    }
}

proptest! {
    // Search on these takes long in debug builds.
    #![proptest_config(ProptestConfig { cases: 16, ..property_config() })]

    #[test]
    fn symmetry_keeps_the_default_optimum_on_larger_flat_instances(instance in flat_sized(8..=12, 3..=5, 85)) {
        let expected = proven_optimum(&instance, &solve_default(&instance, Config::DFS_BAB_WDEG_EDAC).report.outcome);
        for config in SYMMETRIC {
            let solved = solve_default(&instance, config);
            prop_assert_eq!(proven_optimum(&instance, &solved.report.outcome), expected, "{:?}", config);
        }
    }
}

#[test]
fn symmetry_removes_interchangeable_registers_on_a_pigeonhole_clique() {
    let instance = pigeonhole(5);
    let plain = solve_default(&instance, Config::DFS_BAB_WDEG_EDAC);
    let symmetric = solve_default(&instance, SYM);
    assert_eq!(proven_optimum(&instance, &symmetric.report.outcome), Some(3));
    let counts = symmetric.symmetry.expect("a symmetric solve reports its counts");
    assert!(counts.removals > 0, "{counts:?}");
    let classes = counts.classes.expect("the rule applied");
    assert_eq!((classes.classes, classes.fragments, classes.largest), (1, 5, 5));
    assert!(
        symmetric.report.statistics.nodes < plain.report.statistics.nodes,
        "{} >= {}",
        symmetric.report.statistics.nodes,
        plain.report.statistics.nodes
    );
    assert_eq!(plain.symmetry, None);
}

/// Two copies of K_{n+1} with n registers, without an edge between them,
/// whose nodes spill at the costs 1, 2 and up.
fn two_cliques(registers: usize) -> Instance<i64> {
    let size = registers + 1;
    let clique = |offset: usize| {
        (offset..offset + size).flat_map(move |first| (first + 1..offset + size).map(move |second| (first, second)))
    };
    let unary: Vec<Vec<i64>> = (1..=2 * size as i64)
        .map(|spill| {
            let mut costs = vec![0; size];
            costs[0] = spill;
            costs
        })
        .collect();
    interference(
        &unary,
        &vec![(0..registers).collect(); 2 * size],
        clique(0).chain(clique(size)),
    )
}

#[test]
fn symmetry_removes_only_after_clean_closures() {
    let instance = two_cliques(3);
    let limited = Inputs {
        discrepancy_limit: Some(1),
        ..Inputs::default()
    };
    let (_, events) = solve_recorded(&instance, UNSEEDED_SYM, Stop::AtFixpoint, &limited);
    let mut found = removals_after_closures(&events);
    for steps in 1..=40 {
        let (_, events) = solve_recorded(&instance, UNSEEDED_SYM, Stop::AfterSteps(steps), &Inputs::default());
        found.extend(removals_after_closures(&events));
    }
    // Option 0 spills, and the registers from 1 are interchangeable.
    assert!(
        found.iter().any(|after| after.option > 0 && after.has_cut),
        "the limit cuts inside the region of a register: {found:?}"
    );
    assert!(
        found.iter().any(|after| after.option > 0 && after.has_stop),
        "the budget stops inside the region of a register: {found:?}"
    );
    assert!(
        found.iter().any(|after| after.removed > 0),
        "a clean closure removes: {found:?}"
    );
    for after in found {
        assert!(
            after.is_clean() || after.removed == 0,
            "an unclean closure removed: {after:?}"
        );
    }
}

#[test]
fn symmetry_keeps_the_registers_that_the_path_or_an_assumption_assigns() {
    // K4 without the edge between nodes 1 and 2, which can share a
    // register: each register's fragment covers all four nodes, so a swap
    // of two registers moves the options that the path assigns elsewhere.
    let unary = vec![vec![3, 1, 1, 1], vec![2, 1, 1, 1], vec![2, 1, 1, 1], vec![2, 1, 1, 1]];
    let instance = interference(
        &unary,
        &vec![vec![0, 1, 2]; 4],
        [(0, 1), (0, 2), (0, 3), (1, 3), (2, 3)],
    );
    let spilled = Inputs {
        warm_start: Some(vec![0; 4]),
        ..Inputs::default()
    };
    let assumed = |node: usize, option: usize| Inputs {
        assumptions: vec![Decision::Assign {
            node: NodeId::new(node),
            option,
        }],
        ..Inputs::default()
    };
    for inputs in [Inputs::default(), spilled, assumed(1, 1), assumed(2, 3)] {
        for config in SYMMETRIC {
            let solved = solve(&instance, config, &inputs).unwrap();
            assert_eq!(proven_optimum(&instance, &solved.report.outcome), Some(4), "{config:?}");
        }
    }
}

#[test]
fn a_solve_that_its_root_decides_finds_no_classes() {
    let instance = interference(&[vec![2, 0, 0], vec![2, 0, 0]], &vec![vec![0, 1]; 2], [(0, 1)]);
    let solved = solve_default(&instance, SYM);
    assert_eq!(solved.report.statistics.nodes, 1);
    assert_eq!(
        solved.symmetry,
        Some(SymmetryCounts {
            removals: 0,
            classes: None
        })
    );
}

#[test]
fn symmetry_leaves_the_root_unsplit() {
    let instance = two_cliques(2);
    for config in [Config::DFS_BAB_WDEG_EDAC, Config::DFS_BAB_WDEG_EDAC_LAP] {
        let split = solve_default(&instance, Config { seed: None, ..config });
        assert!(split.components.is_some_and(|counts| counts.count == 2), "{config:?}");
        let symmetric = solve_default(
            &instance,
            Config {
                seed: None,
                symmetry: true,
                ..config
            },
        );
        assert_eq!(symmetric.components, None, "{config:?}");
        assert_eq!(
            proven_optimum(&instance, &symmetric.report.outcome),
            proven_optimum(&instance, &split.report.outcome)
        );
    }
}

#[test]
fn symmetry_is_refused_outside_binary_dfs_and_beside_removals_it_cannot_keep() {
    let instance = pigeonhole(2);
    let refused = |config: Config| solve(&instance, config, &Inputs::default()).map(|_| ());
    for strategy in [
        Search::LubyDfs { unit: NonZeroU64::MIN },
        Search::Hbfs,
        Search::ParallelHbfs,
        Search::DeterministicHbfs {
            tasks: NonZeroUsize::MIN,
        },
    ] {
        assert_eq!(
            refused(Config { strategy, ..SYM }),
            Err(SolveError::UnsupportedSymmetry(strategy))
        );
    }
    assert_eq!(
        refused(Config {
            branching: Branching::DWay,
            ..SYM
        }),
        Err(SolveError::SymmetryNeedsBinaryBranching)
    );
    for dee in [Dee::Restricted, Dee::RootSubstitutability] {
        assert_eq!(refused(Config { dee, ..SYM }), Err(SolveError::SymmetryNeedsDeeOff));
    }
    assert_eq!(
        refused(Config { subst: true, ..SYM }),
        Err(SolveError::SymmetryNeedsSubstitutionOff)
    );
    assert_eq!(
        refused(Config { dds: true, ..SYM }),
        Err(SolveError::SymmetryNeedsDdsOff)
    );

    let mut opb = Vec::new();
    let mut proof = Vec::new();
    let proved = crate::proof::solve_exact(&instance, SYM, &Inputs::default(), &mut opb, &mut proof);
    assert!(matches!(proved, Err(crate::proof::ProofError::Symmetry)), "{proved:?}");
    assert!(opb.is_empty() && proof.is_empty());
}
