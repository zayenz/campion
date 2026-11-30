//! Tests of VACε at the root and down to a depth: the oracle, repeatable
//! node counts and the caller's scale on every generator, the root bound
//! and its certificate against the root without VAC, warm starts at and
//! above the optimum, a frustrated cycle that VAC closes, and the refusals.

use std::num::NonZeroU32;

use super::*;

const fn with_vac(config: Config, scale: u32, depth: u32) -> Config {
    Config {
        vac: Some(Vac {
            scale: NonZeroU32::new(scale).expect("a test scale is not zero"),
            depth,
        }),
        ..config
    }
}

/// VAC at the root only, to depth 3 and at every search node, under DFS and
/// Luby restarts, in both branching modes, over AC*, FDAC and EDAC, seeded
/// and unseeded, and at K = 1, where ε is a whole cost unit.
const VAC: [Config; 10] = [
    Config::DFS_BAB_WDEG_VAC_ROOT,
    Config::DFS_BAB_WDEG_VAC,
    with_vac(UNSEEDED[0], 1000, 0),
    with_vac(UNSEEDED[1], 1000, 0),
    with_vac(with_fdac(unseeded(Branching::DWay, Order::WeightedDegree)), 1000, 0),
    with_vac(
        with_edac(unseeded(Branching::DWay, Order::WeightedDegree), 10_000),
        1000,
        u32::MAX,
    ),
    with_vac(
        with_luby(with_edac(unseeded(Branching::Binary, Order::WeightedDegree), 10_000)),
        1000,
        0,
    ),
    with_vac(
        with_luby(with_edac(unseeded(Branching::Binary, Order::WeightedDegree), 10_000)),
        1000,
        3,
    ),
    with_vac(
        with_edac(unseeded(Branching::Binary, Order::WeightedDegree), 10_000),
        1,
        0,
    ),
    with_vac(
        with_edac(unseeded(Branching::Binary, Order::WeightedDegree), 10_000),
        1,
        u32::MAX,
    ),
];

/// The lower bound that an unseeded solve stopped after the root reports,
/// in the caller's scale.
fn root_bound(instance: &Instance<i64>, config: Config) -> Option<i64> {
    let inputs = Inputs {
        limits: Limits {
            nodes: Some(1),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    let config = Config { seed: None, ..config };
    solve(instance, config, &inputs).unwrap().report.outcome.bound()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn vac_finds_the_optimum_repeatably_and_reports_in_the_callers_scale(instance in instances(|draw| draw)) {
        let optimum = optimum(&instance);
        for config in VAC {
            let solved = solve_default(&instance, config);
            prop_assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum);
            let again = solve_default(&instance, config);
            prop_assert_eq!(again.report.statistics.nodes, solved.report.statistics.nodes);
            check_events(&instance, config)?;
        }
    }

    #[test]
    fn vac_never_lowers_the_root_and_its_certificate_checks(instance in instances(|draw| draw)) {
        let optimum = optimum(&instance);
        for config in VAC {
            let without = Config { vac: None, ..config };
            if let (Some(with), Some(without)) = (root_bound(&instance, config), root_bound(&instance, without)) {
                prop_assert!(with >= without, "{with} < {without}");
            }
            let unseeded = Config { seed: None, ..config };
            let solved = solve_default(&instance, unseeded);
            let Some(certificate) = root_certificate(&instance, &solved, unseeded)? else {
                continue;
            };
            prop_assert_eq!(Some(certificate.scale()), config.vac.map(|vac| vac.scale));
            prop_assert_eq!(certificate.check(&instance), Ok(()));
            if let Some(optimum) = optimum {
                prop_assert!(certificate.bound() + instance.offset() <= optimum);
            }
        }
    }

    #[test]
    fn a_warm_start_at_or_above_the_optimum_leads_to_the_optimum(instance in instances(|draw| draw)) {
        let Some(optimal) = least_optimal(&instance) else {
            return Ok(());
        };
        let optimum = instance.recompute_cost(&optimal).unwrap();
        // The cheapest assignment that is not optimal, often at the optimum
        // plus one, which puts the cutoff just above the scaled optimum.
        let next = finite_assignments(&instance)
            .into_iter()
            .map(|priced| priced.assignment)
            .filter(|assignment| instance.recompute_cost(assignment).unwrap() > optimum)
            .min_by_key(|assignment| instance.recompute_cost(assignment).unwrap());
        for config in VAC {
            let inputs = Inputs { warm_start: Some(optimal.clone()), ..Inputs::default() };
            let (solved, events) = solve_recorded(&instance, config, Stop::AtFixpoint, &inputs);
            prop_assert_eq!(solved.report.outcome.status(), Status::Optimal);
            prop_assert_eq!(solved.report.outcome.solution().map(|solution| solution.cost()), Some(optimum));
            prop_assert!(solutions(&events).is_empty());
            if let Some(next) = &next {
                let inputs = Inputs { warm_start: Some(next.clone()), ..Inputs::default() };
                let solved = solve(&instance, config, &inputs).unwrap();
                prop_assert_eq!(proven_optimum(&instance, &solved.report.outcome), Some(optimum));
            }
        }
    }
}

/// Three Boolean nodes on a cycle that two edges want equal and one
/// different, with a bias on the first node. Every assignment breaks one
/// edge. The costs are shifted below zero, so the offset is −3.
fn frustrated_cycle() -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes = [
        builder.add_node(vec![0, 1]).unwrap(),
        builder.add_node(vec![0, 0]).unwrap(),
        builder.add_node(vec![0, 0]).unwrap(),
    ];
    let equal = builder.add_matrix(2, 2, vec![-1, 0, 0, -1]).unwrap();
    let different = builder.add_matrix(2, 2, vec![0, -1, -1, 0]).unwrap();
    builder.add_edge(nodes[0], nodes[1], equal).unwrap();
    builder.add_edge(nodes[1], nodes[2], equal).unwrap();
    builder.add_edge(nodes[2], nodes[0], different).unwrap();
    builder.build().unwrap()
}

#[test]
fn root_vac_closes_the_gap_on_a_frustrated_cycle() {
    let instance = frustrated_cycle();
    assert_eq!(instance.offset(), -3);
    assert_eq!(optimum(&instance), Some(-2));
    assert_eq!(root_bound(&instance, Config::DFS_BAB_WDEG_EDAC), Some(-3));
    assert_eq!(root_bound(&instance, Config::DFS_BAB_WDEG_VAC_ROOT), Some(-2));
    let solved = solve_default(
        &instance,
        Config {
            seed: None,
            ..Config::DFS_BAB_WDEG_VAC_ROOT
        },
    );
    let root = solved.root_bound().unwrap();
    assert_eq!(root.witness.check(&instance), Ok(()));
    assert_eq!(root.value, -2);
    assert_eq!(proven_optimum(&instance, &solved.report.outcome), Some(-2));
}

#[test]
fn vac_refuses_overflow_f64_and_frontier_strategies() {
    for config in [Config::DFS_BAB_WDEG_VAC_ROOT, Config::DFS_BAB_WDEG_VAC] {
        refuses_overflow_f64_and_frontier_strategies(config);
    }
}

fn refuses_overflow_f64_and_frontier_strategies(config: Config) {
    let scaled_range = Some(SolveError::ScaledCostRange {
        scale: NonZeroU32::new(1000).unwrap(),
    });
    // One cost whose product overflows, and two whose products fit but
    // whose sum leaves the range.
    for costs in [
        vec![vec![0, 10_000_000_000_000_000]],
        vec![vec![0, 5_000_000_000_000_000]; 2],
    ] {
        let mut builder = Instance::<i64>::builder();
        for costs in costs {
            builder.add_node(costs).unwrap();
        }
        let instance = builder.build().unwrap();
        assert_eq!(solve(&instance, config, &Inputs::default()).err(), scaled_range);
        let portfolio = Portfolio::new(vec![Worker::new(config), Worker::new(Config::DFS_BAB_WDEG_EDAC)]).unwrap();
        assert_eq!(
            solve_portfolio(&instance, &portfolio, &Inputs::default()).err(),
            scaled_range
        );
        assert!(solve(&instance, Config::DFS_BAB_WDEG_EDAC, &Inputs::default()).is_ok());
    }

    let mut builder = Instance::<f64>::builder();
    builder.add_node(vec![0.0, 1.5]).unwrap();
    let instance = builder.build().unwrap();
    assert_eq!(
        solve(&instance, config, &Inputs::default()).err(),
        Some(SolveError::VacNeedsIntegerCosts)
    );

    let instance = soft_k4();
    for strategy in [
        super::super::Strategy::Hbfs,
        super::super::Strategy::ParallelHbfs,
        Config::DHBFS_WDEG_EDAC.strategy,
    ] {
        let config = Config { strategy, ..config };
        assert_eq!(
            solve(&instance, config, &Inputs::default()).err(),
            Some(SolveError::UnsupportedVac(strategy))
        );
    }
}
