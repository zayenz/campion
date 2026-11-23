//! Tests of portfolios: their results against brute force at several thread
//! counts, one thread against the default solver, shared limits, observer
//! merging and the text form.

use std::num::{NonZeroU32, NonZeroUsize};
use std::time::Duration;

use super::*;
use crate::generators::{Uniform, uniform};

/// A list that mixes strategies and orderings: DFS, restarts after every
/// failure and HBFS.
const MIXED: &str = "pbqp.dfs_bab(seed=none,order=ratio), \
    pbqp.dfs_bab_wdeg(seed=none,strategy=luby:1,branching=dway), \
    pbqp.hbfs_wdeg_edac(seed=none,order=max_degree), \
    pbqp.dfs_bab_fdac(strategy=hbfs)";

pub(super) fn threads(count: usize) -> NonZeroUsize {
    NonZeroUsize::new(count).unwrap()
}

fn portfolios() -> [Portfolio; 2] {
    [Portfolio::default(), MIXED.parse().unwrap()]
}

/// Runs the workers that `inputs.threads` selects from `portfolio`, under
/// `stop` below the root.
fn run_portfolio<C: ExactCost>(
    instance: &Instance<C>,
    portfolio: &Portfolio,
    stop: Stop,
    inputs: &Inputs,
) -> Solved<C> {
    let workers = portfolio.select(inputs.threads);
    portfolio::run(instance, &workers, stop, inputs, &mut Unobserved).unwrap()
}

/// What a public observer received, in order.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Seen<C> {
    Solution(C, Assignment),
    Bound(C),
}

/// Keeps what a public observer receives, and stops at the first solution if
/// asked to.
#[derive(Default)]
pub(super) struct Watcher<C> {
    pub(super) seen: Vec<Seen<C>>,
    pub(super) stops_at_solution: bool,
}

impl<C> Watcher<C> {
    pub(super) fn costs(&self) -> Vec<&C> {
        self.seen
            .iter()
            .filter_map(|seen| match seen {
                Seen::Solution(cost, _) => Some(cost),
                Seen::Bound(_) => None,
            })
            .collect()
    }

    pub(super) fn bounds(&self) -> Vec<&C> {
        self.seen
            .iter()
            .filter_map(|seen| match seen {
                Seen::Bound(bound) => Some(bound),
                Seen::Solution(..) => None,
            })
            .collect()
    }
}

impl<C> Observer<C> for Watcher<C> {
    fn on_solution(&mut self, cost: C, assignment: &[usize]) -> ControlFlow<()> {
        self.seen.push(Seen::Solution(cost, assignment.to_vec()));
        if self.stops_at_solution {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn on_bound(&mut self, bound: C) -> ControlFlow<()> {
        self.seen.push(Seen::Bound(bound));
        ControlFlow::Continue(())
    }
}

/// Checks that each portfolio proves the brute-force optimum at 1, 2 and 4
/// threads.
fn check_portfolio_optimum<C: ExactCost>(instance: &Instance<C>) -> Result<(), TestCaseError> {
    let expected = optimum(instance);
    for portfolio in portfolios() {
        for count in [1, 2, 4] {
            let inputs = Inputs {
                threads: threads(count),
                ..Inputs::default()
            };
            let solved = solve_portfolio(instance, &portfolio, &inputs).unwrap();
            prop_assert_eq!(proven_optimum(instance, &solved.report.outcome), expected);
        }
    }
    Ok(())
}

/// Checks a solve that may have stopped against brute force, as
/// [`check_partial_claims`] does, and that its lower bound is at most its
/// solution's cost.
pub(super) fn check_portfolio_claims(
    instance: &Instance<i64>,
    outcome: &Outcome<i64, Assignment>,
    optimum: Option<i64>,
) -> Result<(), TestCaseError> {
    check_partial_claims(instance, outcome, optimum)?;
    if let (Some(bound), Some(solution)) = (outcome.bound(), outcome.solution()) {
        prop_assert!(
            bound <= solution.cost(),
            "lower bound {bound} above the solution's cost"
        );
    }
    Ok(())
}

/// A uniform instance of 40 nodes, too large for any worker to finish in a
/// few nodes.
pub(super) fn large_instance() -> Instance<i64> {
    let parameters = Uniform {
        nodes: 40,
        max_options: 4,
        edge_percent: 30,
        forbidden_percent: 2,
        max_magnitude: 100,
    };
    uniform(&parameters, 1, |draw| draw).unwrap()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn portfolio_optimum_matches_brute_force_i64(instance in instances(|draw| draw)) {
        check_portfolio_optimum(&instance)?;
    }

    #[test]
    fn portfolio_optimum_matches_brute_force_dyadic_f64(instance in instances(|draw| draw as f64 / 8.0)) {
        check_portfolio_optimum(&instance)?;
    }

    #[test]
    fn portfolio_limits_and_step_budgets_keep_claims_sound(
        instance in instances(|draw| draw),
        limit in 1..=16_u64,
        steps in 1..=4_u64,
    ) {
        let optimum = optimum(&instance);
        for portfolio in portfolios() {
            for count in [1, 2, 4] {
                let limited = Inputs {
                    limits: Limits { nodes: Some(limit), ..Limits::default() },
                    threads: threads(count),
                    ..Inputs::default()
                };
                let outcome = run_portfolio(&instance, &portfolio, Stop::AtFixpoint, &limited).report.outcome;
                check_portfolio_claims(&instance, &outcome, optimum)?;
                let unlimited = Inputs { threads: threads(count), ..Inputs::default() };
                let outcome = run_portfolio(&instance, &portfolio, Stop::AfterSteps(steps), &unlimited).report.outcome;
                check_portfolio_claims(&instance, &outcome, optimum)?;
            }
        }
    }

    #[test]
    fn one_thread_repeats_the_default_solver(instance in instances(|draw| draw)) {
        let full = solve_default(&instance, Config::DFS_BAB_WDEG_EDAC).report.statistics.nodes;
        for limit in [None, Some(1), Some((full / 2).max(1))] {
            let inputs = Inputs {
                limits: Limits { nodes: limit, ..Limits::default() },
                ..Inputs::default()
            };
            let mut alone = Watcher::default();
            let expected = solve_observed(&instance, Config::DFS_BAB_WDEG_EDAC, &inputs, &mut alone).unwrap();
            let mut first = Watcher::default();
            let solved = solve_portfolio_observed(&instance, &Portfolio::default(), &inputs, &mut first).unwrap();
            prop_assert_eq!(&solved.report.outcome, &expected.report.outcome);
            prop_assert_eq!(solved.report.statistics.nodes, expected.report.statistics.nodes);
            prop_assert_eq!(&solved.certificate, &expected.certificate);
            prop_assert_eq!(first.seen, alone.seen);
        }
    }

    #[test]
    fn workers_report_falling_costs_and_rising_bounds(instance in instances(|draw| draw)) {
        let optimum = optimum(&instance);
        let inputs = Inputs { threads: threads(4), ..Inputs::default() };
        let mut watcher = Watcher::default();
        let solved = solve_portfolio_observed(&instance, &Portfolio::default(), &inputs, &mut watcher).unwrap();
        prop_assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum);
        let costs = watcher.costs();
        prop_assert!(costs.windows(2).all(|pair| pair[1] < pair[0]), "{costs:?}");
        let final_cost = solved.report.outcome.solution().map(|solution| solution.cost());
        prop_assert_eq!(costs.last().copied().copied(), final_cost);
        let bounds = watcher.bounds();
        prop_assert!(bounds.windows(2).all(|pair| pair[0] < pair[1]), "{bounds:?}");
        if let Some(optimum) = optimum {
            prop_assert!(bounds.iter().all(|&&bound| bound <= optimum), "{bounds:?} above {optimum}");
        }
        for seen in &watcher.seen {
            if let Seen::Solution(cost, assignment) = seen {
                prop_assert_eq!(instance.recompute_cost(assignment), Ok(*cost));
            }
        }
    }
}

/// Many short runs of eight workers, under node limits and step budgets,
/// none of which may claim a wrong optimum, infeasibility or bound.
#[test]
fn many_short_runs_claim_nothing_false() {
    let shapes = [
        Uniform {
            nodes: 6,
            max_options: 3,
            edge_percent: 60,
            forbidden_percent: 20,
            max_magnitude: 9,
        },
        Uniform {
            nodes: 7,
            max_options: 3,
            edge_percent: 40,
            forbidden_percent: 40,
            max_magnitude: 5,
        },
    ];
    let mixed: Portfolio = MIXED.parse().unwrap();
    let mut runs = 0;
    for seed in 0..8 {
        for shape in &shapes {
            let instance = uniform(shape, seed, |draw| draw).unwrap();
            let optimum = optimum(&instance);
            let portfolio = if seed % 2 == 0 {
                Portfolio::default()
            } else {
                mixed.clone()
            };
            for count in [2, 4, 8] {
                for limit in [None, Some(1), Some(4), Some(16), Some(64)] {
                    for stop in [Stop::AtFixpoint, Stop::AfterSteps(2)] {
                        let inputs = Inputs {
                            limits: Limits {
                                nodes: limit,
                                ..Limits::default()
                            },
                            threads: threads(count),
                            ..Inputs::default()
                        };
                        let outcome = run_portfolio(&instance, &portfolio, stop, &inputs).report.outcome;
                        check_portfolio_claims(&instance, &outcome, optimum).unwrap();
                        runs += 1;
                    }
                }
            }
        }
    }
    assert_eq!(runs, 480);
}

#[test]
fn the_node_limit_holds_for_all_workers_together() {
    let instance = large_instance();
    let limit = 8;
    let alone = solve(
        &instance,
        Config::DFS_BAB_WDEG_EDAC,
        &Inputs {
            limits: Limits {
                nodes: Some(4 * limit),
                ..Limits::default()
            },
            ..Inputs::default()
        },
    )
    .unwrap();
    assert_eq!(alone.report.statistics.nodes, 4 * limit, "the instance is too easy");
    let inputs = Inputs {
        limits: Limits {
            nodes: Some(limit),
            ..Limits::default()
        },
        threads: threads(4),
        ..Inputs::default()
    };
    let report = solve_portfolio(&instance, &Portfolio::default(), &inputs)
        .unwrap()
        .report;
    assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
    let nodes = report.statistics.nodes;
    assert!((limit..=limit + 3).contains(&nodes), "{nodes} nodes");
}

#[test]
fn a_zero_time_limit_stops_every_worker_before_its_root() {
    let instance = large_instance();
    for count in [1, 2, 4, 8] {
        let inputs = Inputs {
            limits: Limits {
                time: Some(Duration::ZERO),
                ..Limits::default()
            },
            threads: threads(count),
            ..Inputs::default()
        };
        let report = solve_portfolio(&instance, &Portfolio::default(), &inputs)
            .unwrap()
            .report;
        // The RN seeds run before the first search node, so a solution may
        // come with no bound.
        assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
        assert_eq!(report.outcome.bound(), None);
        assert_eq!(report.statistics.nodes, 0);
    }
}

#[test]
fn an_observer_that_breaks_stops_every_worker() {
    let instance = large_instance();
    let inputs = Inputs {
        threads: threads(4),
        ..Inputs::default()
    };
    let mut watcher = Watcher {
        seen: Vec::new(),
        stops_at_solution: true,
    };
    let solved = solve_portfolio_observed(&instance, &Portfolio::default(), &inputs, &mut watcher).unwrap();
    let costs = watcher.costs();
    assert_eq!(costs.len(), 1);
    let solution = solved.report.outcome.solution().unwrap();
    assert!(solution.cost() <= *costs[0]);
    assert!(matches!(
        solved.report.outcome.status(),
        Status::Feasible | Status::Optimal
    ));
}

#[test]
fn the_default_portfolio_prints_its_workers() {
    let printed = Portfolio::default().to_string();
    assert_eq!(
        printed,
        "pbqp.dfs_bab_wdeg_edac, \
         pbqp.hbfs_wdeg_edac(seed=pbqp.rn_early_llvm), \
         pbqp.dfs_bab_wdeg_edac_luby(seed=pbqp.rn_early_ratio), \
         pbqp.dfs_bab_wdeg_fdac(seed=none), \
         pbqp.dfs_bab_wdeg_edac_rii(seed=none), \
         pbqp.dfs_bab_edac(seed=none), \
         pbqp.dfs_bab_wdeg_edac(seed=none,strategy=luby:1000), \
         pbqp.hbfs_wdeg_edac(seed=none,branching=dway)"
    );
    assert_eq!(printed.parse::<Portfolio>(), Ok(Portfolio::default()));
    assert_eq!(
        Portfolio::new(Portfolio::default().workers().to_vec()),
        Ok(Portfolio::default())
    );
}

#[test]
fn the_dee_setting_reaches_dead_end_elimination_on_any_configuration() {
    let text = "pbqp.dfs_bab_wdeg_edac_alt(dee=restricted), pbqp.dfs_bab_wdeg_edac(dee=sns)";
    let portfolio: Portfolio = text.parse().unwrap();

    let configs: Vec<Config> = portfolio.workers().iter().map(|worker| worker.config).collect();
    assert_eq!(
        configs,
        [
            Config {
                dee: Dee::Restricted,
                ..Config::DFS_BAB_WDEG_EDAC_ALT
            },
            Config::DFS_BAB_WDEG_EDAC_DEE_SNS
        ]
    );
    assert_eq!(
        portfolio.to_string(),
        "pbqp.dfs_bab_wdeg_edac_alt(dee=restricted), pbqp.dfs_bab_wdeg_edac_dee_sns"
    );
}

#[test]
fn the_vac_setting_reaches_vac_at_any_scale_and_depth() {
    let text = "pbqp.dfs_bab_wdeg_edac(vac=root:1000), pbqp.dfs_bab_wdeg_vac_root(vac=root:16), \
                pbqp.dfs_bab_wdeg_vac_root(vac=off), pbqp.dfs_bab_wdeg_vac_root(vac=depth:4:16), \
                pbqp.dfs_bab_wdeg_edac(vac=depth:2:1000), pbqp.dfs_bab_wdeg_vac(vac=root:1000)";
    let portfolio: Portfolio = text.parse().unwrap();

    let configs: Vec<Config> = portfolio.workers().iter().map(|worker| worker.config).collect();
    let scale_16 = |depth| Config {
        vac: Some(Vac {
            scale: NonZeroU32::new(16).unwrap(),
            depth,
        }),
        ..Config::DFS_BAB_WDEG_EDAC
    };
    assert_eq!(
        configs,
        [
            Config::DFS_BAB_WDEG_VAC_ROOT,
            scale_16(0),
            Config::DFS_BAB_WDEG_EDAC,
            scale_16(4),
            Config::DFS_BAB_WDEG_VAC,
            Config::DFS_BAB_WDEG_VAC_ROOT
        ]
    );
    assert_eq!(
        portfolio.to_string(),
        "pbqp.dfs_bab_wdeg_vac_root, pbqp.dfs_bab_wdeg_edac(vac=root:16), pbqp.dfs_bab_wdeg_edac, \
         pbqp.dfs_bab_wdeg_edac(vac=depth:4:16), pbqp.dfs_bab_wdeg_vac, pbqp.dfs_bab_wdeg_vac_root"
    );
}

#[test]
fn a_thread_count_selects_workers_in_order() {
    let portfolio: Portfolio = "pbqp.dfs_bab(threads=3), pbqp.dfs_bab_rii, pbqp.dfs_bab_wdeg(threads=2), \
                                pbqp.dfs_bab_fdac, pbqp.dfs_bab_edac"
        .parse()
        .unwrap();
    let ids = |count| {
        let workers = portfolio.select(threads(count));
        workers
            .iter()
            .map(|worker| worker.config.id().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(1), ["pbqp.dfs_bab_rii"]);
    assert_eq!(ids(2), ["pbqp.dfs_bab_rii", "pbqp.dfs_bab_wdeg"]);
    assert_eq!(ids(3), ["pbqp.dfs_bab", "pbqp.dfs_bab_rii", "pbqp.dfs_bab_wdeg"]);
    assert_eq!(ids(8).len(), 5);
}

#[test]
fn invalid_portfolios_are_refused() {
    let worker = |index| ParsePortfolioError::UnknownKey {
        index,
        key: "speed".to_owned(),
    };
    let cases = [
        (
            "pbqp.dfs_bab, pbqp.nothing",
            ParsePortfolioError::UnknownId {
                index: 1,
                id: "pbqp.nothing".to_owned(),
            },
        ),
        ("pbqp.dfs_bab(speed=2)", worker(0)),
        (
            "pbqp.dfs_bab(order=random)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "order",
                value: "random".to_owned(),
            },
        ),
        (
            "pbqp.dfs_bab(strategy=luby:0)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "strategy",
                value: "luby:0".to_owned(),
            },
        ),
        (
            "pbqp.dfs_bab(dee=on)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "dee",
                value: "on".to_owned(),
            },
        ),
        (
            "pbqp.dfs_bab(vac=root:0)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "vac",
                value: "root:0".to_owned(),
            },
        ),
        (
            "pbqp.dfs_bab(vac=depth:0:1000)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "vac",
                value: "depth:0:1000".to_owned(),
            },
        ),
        (
            "pbqp.dfs_bab(vac=depth:4:0)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "vac",
                value: "depth:4:0".to_owned(),
            },
        ),
        (
            "pbqp.dfs_bab(vac=depth:4)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "vac",
                value: "depth:4".to_owned(),
            },
        ),
        (
            "pbqp.dfs_bab(threads=0)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "threads",
                value: "0".to_owned(),
            },
        ),
        (
            "pbqp.dfs_bab(rii=on, rii=off)",
            ParsePortfolioError::RepeatedKey { index: 0, key: "rii" },
        ),
        (
            "",
            ParsePortfolioError::Syntax {
                offset: 0,
                expected: "a configuration id",
            },
        ),
        (
            "pbqp.dfs_bab(rii=on",
            ParsePortfolioError::Syntax {
                offset: 19,
                expected: "',' or ')'",
            },
        ),
        (
            "pbqp.dfs_bab(threads=2)",
            ParsePortfolioError::Portfolio(PortfolioError::NoSingleThreadWorker),
        ),
        (
            "pbqp.dfs_bab, pbqp.phbfs_wdeg_edac",
            ParsePortfolioError::Portfolio(PortfolioError::ParallelWorker { index: 1 }),
        ),
        (
            "pbqp.hbfs_wdeg_edac(strategy=phbfs)",
            ParsePortfolioError::Portfolio(PortfolioError::ParallelWorker { index: 0 }),
        ),
        (
            "pbqp.dfs_bab, pbqp.hbfs_wdeg_edac(strategy=dhbfs:3)",
            ParsePortfolioError::Portfolio(PortfolioError::ParallelWorker { index: 1 }),
        ),
        (
            "pbqp.dfs_bab(strategy=dhbfs:0)",
            ParsePortfolioError::InvalidValue {
                index: 0,
                key: "strategy",
                value: "dhbfs:0".to_owned(),
            },
        ),
    ];
    for (text, error) in cases {
        assert_eq!(text.parse::<Portfolio>(), Err(error), "{text}");
    }
    assert_eq!(Portfolio::new(Vec::new()), Err(PortfolioError::Empty));
    let unnamed = Config {
        seed: Some(heuristic::Config {
            timing: heuristic::Timing::Late,
            selection: Selection::Ratio,
        }),
        ..Config::DFS_BAB
    };
    assert_eq!(
        Portfolio::new(vec![Worker::new(Config::DFS_BAB), Worker::new(unnamed)]),
        Err(PortfolioError::UnnamedSeed { index: 1 })
    );
}

/// Workers drawn from every setting's values.
fn workers() -> impl Strategy<Value = Worker> {
    let seeds = prop_oneof![
        Just(None),
        Just(Some(heuristic::Config::RN_LLVM)),
        Just(Some(heuristic::Config::RN_EARLY_LLVM)),
        Just(Some(heuristic::Config::RN_EARLY_RATIO)),
    ];
    let strategies = prop_oneof![
        Just(super::super::Strategy::Dfs),
        Just(super::super::Strategy::Hbfs),
        any::<NonZeroU64>().prop_map(|unit| super::super::Strategy::LubyDfs { unit }),
    ];
    let orders = prop_oneof![
        Just(Order::Rule(Selection::Llvm)),
        Just(Order::Rule(Selection::Ratio)),
        Just(Order::Rule(Selection::MaxDegree)),
        Just(Order::WeightedDegree),
    ];
    let roots = || prop_oneof![Just(RootDac::Once), Just(RootDac::Alternating)];
    let consistencies = prop_oneof![
        Just(Consistency::AcStar),
        roots().prop_map(|root| Consistency::Fdac { root }),
        (any::<u64>(), roots()).prop_map(|(budget, root)| Consistency::Edac { budget, root }),
    ];
    let branchings = prop_oneof![Just(Branching::Binary), Just(Branching::DWay)];
    let dees = prop_oneof![Just(Dee::Off), Just(Dee::Restricted), Just(Dee::RootSubstitutability)];
    let vacs = prop_oneof![
        Just(None),
        (any::<NonZeroU32>(), any::<u32>()).prop_map(|(scale, depth)| Some(Vac { scale, depth })),
    ];
    (
        (seeds, strategies, orders, consistencies),
        (branchings, any::<bool>(), any::<bool>(), dees, vacs, 1..=8_usize),
    )
        .prop_map(
            |((seed, strategy, order, consistency), (branching, rii, rm, dee, vac, count))| Worker {
                config: Config {
                    branching,
                    order,
                    seed,
                    rii,
                    rm,
                    consistency,
                    dee,
                    vac,
                    strategy,
                },
                threads: threads(count),
            },
        )
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_printed_portfolio_parses_back(
        mut list in proptest::collection::vec(workers(), 1..=5),
        single in any::<Index>(),
    ) {
        let index = single.index(list.len());
        list[index].threads = NonZeroUsize::MIN;
        let portfolio = Portfolio::new(list).unwrap();
        prop_assert_eq!(portfolio.to_string().parse::<Portfolio>(), Ok(portfolio));
    }
}
