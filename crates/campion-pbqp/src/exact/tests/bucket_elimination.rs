//! Tests of bucket elimination at the root ([`Config::bucket_elimination`]):
//! the optimum, the recovered solution and the root certificate on every
//! generator, with ∞ entries and negative costs, on i64 and dyadic f64; a
//! narrow instance that the default searches; an instance above the
//! threshold and a stopped elimination, where it searches as the default
//! does; and the refusals.

use std::num::{NonZeroU32, NonZeroU64};

use super::*;
use crate::exact::Strategy as Search;

const BE: Config = Config::DFS_BAB_WDEG_EDAC_BE;
const UNSEEDED_BE: Config = Config { seed: None, ..BE };

/// Bucket elimination seeded and unseeded, in both branching modes, with
/// dead-end elimination, under Luby restarts of unit 1, with RII, which can
/// leave no certificate, with the LAP clique bound, with improving
/// substitutions and with root VAC on costs scaled by 1000. VAC runs on
/// integer costs only.
const BES: [Config; 10] = [
    BE,
    UNSEEDED_BE,
    Config {
        branching: Branching::DWay,
        ..UNSEEDED_BE
    },
    with_dee(UNSEEDED_BE),
    Config {
        strategy: Search::LubyDfs { unit: NonZeroU64::MIN },
        ..UNSEEDED_BE
    },
    Config { rii: Rii::Search, ..BE },
    Config { lap: true, ..BE },
    Config {
        subst: true,
        ..UNSEEDED_BE
    },
    Config {
        rii: Rii::Search,
        branching: Branching::DWay,
        ..UNSEEDED_BE
    },
    Config {
        vac: Some(Vac {
            scale: NonZeroU32::new(1000).expect("the scale is not zero"),
            depth: 0,
        }),
        ..UNSEEDED_BE
    },
];

/// Checks that each configuration in `configs` proves the brute-force
/// optimum, or infeasibility, at the root alone, with a solution that the
/// checker accepts within the domains, and repeats its result.
fn check_optimum<C: ExactCost + Copy>(
    instance: &Instance<C>,
    configs: &[Config],
) -> Result<Vec<Solved<C>>, TestCaseError> {
    let expected = optimum(instance);
    let mut solves = Vec::new();
    for &config in configs {
        let solved = solve_default(instance, config);
        prop_assert_eq!(
            proven_optimum(instance, &solved.report.outcome),
            expected,
            "{:?}",
            config
        );
        prop_assert_eq!(solved.report.statistics.nodes, 1, "{:?}", config);
        let again = solve_default(instance, config);
        prop_assert_eq!(&again.report.outcome, &solved.report.outcome);
        prop_assert_eq!(again.report.statistics.nodes, 1);
        solves.push(solved);
    }
    Ok(solves)
}

/// Checks [`check_optimum`] on i64 for every configuration of [`BES`], and
/// that each root certificate, where there is one, checks and bounds every
/// finite assignment that stays live.
fn check(instance: &Instance<i64>) -> Result<(), TestCaseError> {
    let finite = finite_assignments(instance);
    for (config, solved) in BES.iter().zip(check_optimum(instance, &BES)?) {
        let Some(certificate) = root_certificate(instance, &solved, *config)? else {
            continue;
        };
        prop_assert_eq!(certificate.check(instance), Ok(()));
        // A seeded root prunes options under the seed's bound, and
        // improving substitutions remove options while keeping an optimum,
        // so the certificate covers only the options that stay live.
        let is_live = |assignment: &Assignment| {
            let mut options = assignment.iter().enumerate();
            options.all(|(node, &option)| certificate.domains[node].contains(option))
        };
        for priced in finite.iter().filter(|priced| is_live(&priced.assignment)) {
            prop_assert!(certificate.bound() + instance.offset() <= priced.cost, "{:?}", config);
        }
    }
    Ok(())
}

/// The root-only inputs: a node limit of one, which the root reaches.
fn root_only() -> Inputs {
    Inputs {
        limits: Limits {
            nodes: Some(1),
            ..Limits::default()
        },
        ..Inputs::default()
    }
}

/// A 4×4 grid with four labels and random pairwise costs: width 4, so its
/// messages hold at most 4⁴ = 2⁸ costs, but the default searches it.
fn narrow_grid() -> Instance<i64> {
    let parameters = Grid {
        width: 4,
        height: 4,
        labels: 4,
        max_cost: 9,
        pairwise: Pairwise::Random,
    };
    grid(&parameters, 7, |draw| draw).unwrap()
}

/// The complete graph on ten nodes with eight options and costs from a fixed
/// sequence: a separator of nine nodes holds far more than 2²⁰ costs even
/// after the root removes options.
fn wide_clique() -> Instance<i64> {
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut draw = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        i64::try_from(state >> 58).unwrap()
    };
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = (0..10)
        .map(|_| builder.add_node((0..8).map(|_| draw()).collect()).unwrap())
        .collect();
    for first in 0..nodes.len() {
        for second in first + 1..nodes.len() {
            let matrix = builder.add_matrix(8, 8, (0..64).map(|_| draw()).collect()).unwrap();
            builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
        }
    }
    builder.build().unwrap()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_root_solves_brute_force_instances_with_infinite_and_negative_costs(instance in instances(|draw| draw)) {
        check(&instance)?;
    }

    #[test]
    fn the_root_solves_brute_force_instances_with_dyadic_f64_costs(instance in instances(|draw| draw as f64 / 8.0)) {
        // Eighths of small integers add exactly; VAC runs on integer costs only.
        check_optimum(&instance, &BES[..BES.len() - 1])?;
    }
}

#[test]
fn a_narrow_instance_that_the_default_searches_is_solved_at_the_root() {
    let instance = narrow_grid();
    let searched = solve_default(&instance, Config::DFS_BAB_WDEG_EDAC);
    assert!(searched.report.statistics.nodes > 1);

    let (solved, events) = solve_recorded(&instance, BE, Stop::AtFixpoint, &Inputs::default());

    assert_eq!(solved.report.statistics.nodes, 1);
    assert_eq!(
        solved.report.outcome.solution().map(|solution| solution.cost()),
        searched.report.outcome.solution().map(|solution| solution.cost())
    );
    assert!(matches!(solved.report.outcome, Outcome::Optimal { .. }));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, RecordedSearch::Leaf { path, .. } if path.is_empty()))
    );
    assert_eq!(solved.root_bound(), searched.root_bound());
}

#[test]
fn above_the_threshold_the_search_is_the_default() {
    let instance = wide_clique();
    let (default, default_events) = solve_recorded(
        &instance,
        Config::DFS_BAB_WDEG_EDAC,
        Stop::AtFixpoint,
        &Inputs::default(),
    );
    let (solved, events) = solve_recorded(&instance, BE, Stop::AtFixpoint, &Inputs::default());

    assert!(default.report.statistics.nodes > 1);
    assert_eq!(solved.report.statistics.nodes, default.report.statistics.nodes);
    assert_eq!(solved.report.outcome, default.report.outcome);
    assert_eq!(events, default_events);
}

#[test]
fn a_stopped_elimination_leaves_the_search_to_the_default() {
    let instance = narrow_grid();
    let (default, default_events) =
        solve_recorded(&instance, Config::DFS_BAB_WDEG_EDAC, Stop::AtFixpoint, &root_only());
    let (stopped, events) = solve_recorded(&instance, BE, Stop::AtFixpoint, &root_only());

    assert_eq!(stopped.report.statistics.nodes, default.report.statistics.nodes);
    assert_eq!(stopped.report.outcome, default.report.outcome);
    assert_eq!(events, default_events);
    assert!(!matches!(stopped.report.outcome, Outcome::Optimal { .. }));

    // A node limit that the root does not reach leaves the elimination to
    // finish, so it proves what the default cannot within the limit.
    let two = Inputs {
        limits: Limits {
            nodes: Some(2),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    assert!(!matches!(
        solve(&instance, Config::DFS_BAB_WDEG_EDAC, &two)
            .unwrap()
            .report
            .outcome,
        Outcome::Optimal { .. }
    ));
    assert!(matches!(
        solve(&instance, BE, &two).unwrap().report.outcome,
        Outcome::Optimal { .. }
    ));
}

#[test]
fn frontier_strategies_and_proofs_refuse_bucket_elimination() {
    let instance = narrow_grid();
    for strategy in [
        Search::Hbfs,
        Search::ParallelHbfs,
        Search::DeterministicHbfs {
            tasks: NonZeroUsize::MIN,
        },
    ] {
        let config = Config { strategy, ..BE };
        assert_eq!(
            solve(&instance, config, &Inputs::default()).map(|_| ()),
            Err(SolveError::UnsupportedBucketElimination(strategy))
        );
    }
    let mut opb = Vec::new();
    let mut proof = Vec::new();
    let proved = crate::proof::solve_exact(&instance, BE, &Inputs::default(), &mut opb, &mut proof);
    assert!(
        matches!(proved, Err(crate::proof::ProofError::BucketElimination)),
        "{proved:?}"
    );
    assert!(opb.is_empty() && proof.is_empty());
}
