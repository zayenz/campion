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

/// A list with primal workers after an exact one, which seed their own
/// generators.
const PRIMAL_MIXED: &str = "pbqp.dfs_bab_wdeg_edac(ls=tabu:100), pbqp.ls_tabu(seed=3), pbqp.lns(seed=1)";

fn portfolios() -> [Portfolio; 6] {
    [
        Portfolio::default(),
        MIXED.parse().unwrap(),
        Portfolio::primal(),
        PRIMAL_MIXED.parse().unwrap(),
        Portfolio::default().with_shared_regions(false),
        format!("share=on; {MIXED}").parse().unwrap(),
    ]
}

/// Returns the exact configuration of each of `workers`.
fn exact_configs(workers: &[Worker]) -> Vec<Config> {
    workers
        .iter()
        .map(|worker| *worker.kind.exact().expect("an exact worker"))
        .collect()
}

/// Runs the workers that `inputs.threads` selects from `portfolio`, under
/// `stop` below the root.
fn run_portfolio<C: ExactCost + Copy>(
    instance: &Instance<C>,
    portfolio: &Portfolio,
    stop: Stop,
    inputs: &Inputs,
) -> Solved<C> {
    let workers = portfolio.select(inputs.threads);
    portfolio::run(
        instance,
        &workers,
        portfolio.shares_regions(),
        stop,
        inputs,
        &mut Unobserved,
    )
    .unwrap()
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
fn check_portfolio_optimum<C: ExactCost + Copy>(instance: &Instance<C>) -> Result<(), TestCaseError> {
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
pub(super) fn check_portfolio_claims<W>(
    instance: &Instance<i64>,
    outcome: &Outcome<i64, Assignment, W>,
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
            for shares_regions in [false, true] {
                let portfolio = Portfolio::default().with_shared_regions(shares_regions);
                let mut first = Watcher::default();
                let solved = solve_portfolio_observed(&instance, &portfolio, &inputs, &mut first).unwrap();
                prop_assert_eq!(&solved.report.outcome, &expected.report.outcome);
                prop_assert_eq!(solved.report.statistics.nodes, expected.report.statistics.nodes);
                prop_assert_eq!(&first.seen, &alone.seen);
            }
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
    let portfolios = portfolios();
    let mut runs = 0;
    for seed in 0..8 {
        for shape in &shapes {
            let instance = uniform(shape, seed, |draw| draw).unwrap();
            let optimum = optimum(&instance);
            let portfolio = &portfolios[seed as usize % portfolios.len()];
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
                        let outcome = run_portfolio(&instance, portfolio, stop, &inputs).report.outcome;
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
    for portfolio in [Portfolio::default(), Portfolio::primal()] {
        for count in [1, 2, 4, 8] {
            let inputs = Inputs {
                limits: Limits {
                    time: Some(Duration::ZERO),
                    ..Limits::default()
                },
                threads: threads(count),
                ..Inputs::default()
            };
            let report = solve_portfolio(&instance, &portfolio, &inputs).unwrap().report;
            // The RN seeds run before the first search node, so a solution
            // may come with no bound.
            assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
            assert_eq!(report.outcome.bound(), None);
            assert_eq!(report.statistics.nodes, 0);
        }
    }
}

#[test]
fn an_observer_that_breaks_stops_every_worker() {
    let instance = large_instance();
    let inputs = Inputs {
        threads: threads(4),
        ..Inputs::default()
    };
    for portfolio in [Portfolio::default(), Portfolio::primal()] {
        let mut watcher = Watcher {
            seen: Vec::new(),
            stops_at_solution: true,
        };
        let solved = solve_portfolio_observed(&instance, &portfolio, &inputs, &mut watcher).unwrap();
        let costs = watcher.costs();
        assert_eq!(costs.len(), 1);
        let solution = solved.report.outcome.solution().unwrap();
        assert!(solution.cost() <= *costs[0]);
        assert!(matches!(
            solved.report.outcome.status(),
            Status::Feasible | Status::Optimal
        ));
    }
}

#[test]
fn primal_workers_print_by_their_ids_and_parse_back() {
    let primal = Portfolio::primal();
    assert_eq!(
        primal.to_string(),
        "pbqp.dfs_bab_wdeg_edac, pbqp.lns, pbqp.ls_descent, pbqp.fusion"
    );
    assert_eq!(primal.to_string().parse::<Portfolio>(), Ok(primal));
    let mixed: Portfolio = PRIMAL_MIXED.parse().unwrap();
    assert_eq!(
        mixed.workers()[1].kind,
        WorkerKind::LocalSearch(crate::local_search::Config {
            method: crate::local_search::Method::Tabu,
            seed: 3,
        })
    );
    assert_eq!(mixed.to_string(), PRIMAL_MIXED);
    assert_eq!(mixed.to_string().parse::<Portfolio>(), Ok(mixed));
}

#[test]
fn a_primal_worker_cannot_come_first() {
    let cases = [
        ("pbqp.lns, pbqp.dfs_bab", 1),
        ("pbqp.dfs_bab(threads=2), pbqp.fusion", 1),
        (
            "pbqp.dfs_bab(threads=3), pbqp.ls_descent(threads=2), pbqp.dfs_bab_rii",
            2,
        ),
    ];
    for (text, threads_first) in cases {
        assert_eq!(
            text.parse::<Portfolio>(),
            Err(ParsePortfolioError::Portfolio(PortfolioError::FirstWorkerNotComplete {
                threads: threads(threads_first),
            })),
            "{text}"
        );
    }
    let accepted = "pbqp.dfs_bab_rii, pbqp.dfs_bab(threads=3), pbqp.ls_descent(threads=2)";
    assert!(accepted.parse::<Portfolio>().is_ok());
}

#[test]
fn primal_workers_take_only_a_seed_and_threads() {
    assert_eq!(
        "pbqp.dfs_bab, pbqp.lns(dee=restricted)".parse::<Portfolio>(),
        Err(ParsePortfolioError::UnknownKey {
            index: 1,
            key: "dee".to_owned(),
        })
    );
    assert_eq!(
        "pbqp.dfs_bab, pbqp.fusion(seed=pbqp.rn_llvm)".parse::<Portfolio>(),
        Err(ParsePortfolioError::InvalidValue {
            index: 1,
            key: "seed",
            value: "pbqp.rn_llvm".to_owned(),
        })
    );
    assert_eq!(
        "pbqp.dfs_bab(ls=descent:0)".parse::<Portfolio>(),
        Err(ParsePortfolioError::InvalidValue {
            index: 0,
            key: "ls",
            value: "descent:0".to_owned(),
        })
    );
}

/// A primal worker's solution reaches the shared incumbent through the
/// portfolio's offer path, and an exact search on that incumbent starts
/// with its cost as the cutoff.
#[test]
fn a_primal_solution_tightens_the_exact_cutoff() {
    let instance = large_instance();
    let incumbent = Incumbent::new();
    let control = Control::new(Limits::default(), CancelSignal::default());
    let inputs = Inputs::default();
    let config = crate::local_search::Config::default();
    let moves = Limits {
        nodes: Some(1_000),
        ..Limits::default()
    };
    let primal = portfolio::primal::run(
        &instance,
        WorkerId(1),
        &inputs,
        &incumbent,
        &control,
        &mut NoObserver,
        |_, offer| crate::local_search::solve_observed(&instance, config, moves, offer),
    );
    let Outcome::Feasible { solution, bound: None } = &primal.report.outcome else {
        panic!("{:?}", primal.report.outcome);
    };
    assert_eq!(incumbent.cost(), solution.cost());

    let mut recorder = SearchRecorder::default();
    let limited = Inputs {
        limits: Limits {
            nodes: Some(1),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    let unseeded = Config {
        seed: None,
        ..Config::DFS_BAB_WDEG_EDAC
    };
    solve_shared(
        &instance,
        unseeded,
        Stop::AtFixpoint,
        &limited,
        &incumbent,
        &mut recorder,
        &mut Unobserved,
        NoObserver,
    )
    .unwrap();
    let first_cutoff = recorder.0.iter().find_map(cutoff);
    assert_eq!(first_cutoff, Some(solution.cost() - instance.offset()));
}

#[test]
fn the_default_portfolio_prints_its_workers() {
    let printed = Portfolio::default().to_string();
    assert_eq!(
        printed,
        "share=on; pbqp.dfs_bab_wdeg_edac, \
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
        Portfolio::new(Portfolio::default().workers().to_vec()).map(|portfolio| portfolio.with_shared_regions(true)),
        Ok(Portfolio::default())
    );
}

#[test]
fn the_dee_setting_reaches_dead_end_elimination_on_any_configuration() {
    let text = "pbqp.dfs_bab_wdeg_edac_alt(dee=restricted), pbqp.dfs_bab_wdeg_edac(dee=sns)";
    let portfolio: Portfolio = text.parse().unwrap();

    let configs = exact_configs(portfolio.workers());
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

    let configs = exact_configs(portfolio.workers());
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
fn the_lap_setting_reaches_the_clique_slot() {
    let text = "pbqp.dfs_bab_wdeg_edac(lap=on), pbqp.dfs_bab_wdeg_edac_lap(lap=off), \
                pbqp.dfs_bab_wdeg_edac_luby(lap=on)";
    let portfolio: Portfolio = text.parse().unwrap();

    let configs = exact_configs(portfolio.workers());
    let luby = Config {
        lap: true,
        ..Config::DFS_BAB_WDEG_EDAC_LUBY
    };
    assert_eq!(
        configs,
        [Config::DFS_BAB_WDEG_EDAC_LAP, Config::DFS_BAB_WDEG_EDAC, luby]
    );
    assert_eq!(
        portfolio.to_string(),
        "pbqp.dfs_bab_wdeg_edac_lap, pbqp.dfs_bab_wdeg_edac, pbqp.dfs_bab_wdeg_edac_luby(lap=on)"
    );
}

#[test]
fn the_subst_setting_reaches_improving_substitutions() {
    let text = "pbqp.dfs_bab_wdeg_edac(subst=on), pbqp.dfs_bab_wdeg_edac_subst(subst=off), \
                pbqp.dfs_bab_wdeg_edac_lap(subst=on)";
    let portfolio: Portfolio = text.parse().unwrap();

    let configs = exact_configs(portfolio.workers());
    let lap = Config {
        subst: true,
        ..Config::DFS_BAB_WDEG_EDAC_LAP
    };
    assert_eq!(
        configs,
        [Config::DFS_BAB_WDEG_EDAC_SUBST, Config::DFS_BAB_WDEG_EDAC, lap]
    );
    assert_eq!(
        portfolio.to_string(),
        "pbqp.dfs_bab_wdeg_edac_subst, pbqp.dfs_bab_wdeg_edac, pbqp.dfs_bab_wdeg_edac_lap(subst=on)"
    );
}

#[test]
fn the_be_setting_reaches_bucket_elimination() {
    let text = "pbqp.dfs_bab_wdeg_edac(be=on), pbqp.dfs_bab_wdeg_edac_be(be=off), \
                pbqp.dfs_bab_wdeg_edac_lap(be=on)";
    let portfolio: Portfolio = text.parse().unwrap();

    let configs = exact_configs(portfolio.workers());
    let lap = Config {
        bucket_elimination: true,
        ..Config::DFS_BAB_WDEG_EDAC_LAP
    };
    assert_eq!(configs, [Config::DFS_BAB_WDEG_EDAC_BE, Config::DFS_BAB_WDEG_EDAC, lap]);
    assert_eq!(
        portfolio.to_string(),
        "pbqp.dfs_bab_wdeg_edac_be, pbqp.dfs_bab_wdeg_edac, pbqp.dfs_bab_wdeg_edac_lap(be=on)"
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
            .map(|worker| worker.kind.exact().unwrap().id().unwrap())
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
            ParsePortfolioError::RepeatedKey {
                index: 0,
                key: "rii".to_owned(),
            },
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
            "share=yes; pbqp.dfs_bab",
            ParsePortfolioError::InvalidShare {
                value: "yes".to_owned(),
            },
        ),
        (
            "share=on pbqp.dfs_bab",
            ParsePortfolioError::Syntax {
                offset: 9,
                expected: "';'",
            },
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
}

/// Workers drawn from every setting's values, and primal workers.
fn workers() -> impl Strategy<Value = Worker> {
    let primal = (0..4_usize, any::<u64>()).prop_map(|(kind, seed)| match kind {
        0 => WorkerKind::LocalSearch(crate::local_search::Config {
            method: crate::local_search::Method::Descent,
            seed,
        }),
        1 => WorkerKind::LocalSearch(crate::local_search::Config {
            method: crate::local_search::Method::Tabu,
            seed,
        }),
        2 => WorkerKind::Lns(crate::lns::Config { seed }),
        _ => WorkerKind::Fusion(crate::fusion::Config { seed }),
    });
    let local_searches = prop_oneof![
        Just(None),
        (any::<bool>(), any::<NonZeroU64>()).prop_map(|(is_tabu, moves)| Some(LocalSearchSeed {
            method: if is_tabu {
                crate::local_search::Method::Tabu
            } else {
                crate::local_search::Method::Descent
            },
            moves,
        })),
    ];
    let seeds = prop_oneof![
        Just(None),
        Just(Some(heuristic::Config::RN_LLVM)),
        Just(Some(heuristic::Config::RN_EARLY_LLVM)),
        Just(Some(heuristic::Config::RN_EARLY_RATIO)),
        Just(Some(heuristic::Config {
            timing: heuristic::Timing::Late,
            selection: Selection::Ratio,
        })),
        Just(Some(heuristic::Config {
            timing: heuristic::Timing::Early,
            selection: Selection::MaxDegree,
        })),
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
    let exact = (
        (
            seeds,
            strategies,
            orders,
            consistencies,
            local_searches,
            any::<bool>(),
            any::<bool>(),
        ),
        (
            branchings,
            prop_oneof![Just(Rii::Off), Just(Rii::Root), Just(Rii::Search)],
            any::<bool>(),
            dees,
            vacs,
            any::<bool>(),
            any::<bool>(),
            any::<bool>(),
        ),
    )
        .prop_map(
            |(
                (seed, strategy, order, consistency, local_search, dds, symmetry),
                (branching, rii, rm, dee, vac, lap, subst, bucket_elimination),
            )| {
                WorkerKind::Exact(Config {
                    branching,
                    order,
                    seed,
                    local_search,
                    rii,
                    rm,
                    consistency,
                    dee,
                    vac,
                    lap,
                    subst,
                    bucket_elimination,
                    dds,
                    symmetry,
                    strategy,
                })
            },
        );
    (prop_oneof![4 => exact, 1 => primal], 1..=8_usize).prop_map(|(kind, count)| Worker {
        kind,
        threads: threads(count),
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_printed_portfolio_parses_back(
        mut list in proptest::collection::vec(workers(), 1..=5),
        single in any::<Index>(),
        shares_regions in any::<bool>(),
    ) {
        let index = single.index(list.len());
        list[index].threads = NonZeroUsize::MIN;
        let portfolio = Portfolio::new(list);
        prop_assume!(!matches!(portfolio, Err(PortfolioError::FirstWorkerNotComplete { .. })));
        let portfolio = portfolio.unwrap().with_shared_regions(shares_regions);
        prop_assert_eq!(portfolio.to_string().parse::<Portfolio>(), Ok(portfolio));
    }
}

/// Keeps the options that a worker removed by restrictions from the board.
struct SharedRemovals<'r>(&'r mut Vec<(NodeId, usize)>);

impl<C> working::Observer<C> for SharedRemovals<'_> {
    fn observe(&mut self, event: working::Event<'_, C>) {
        if let working::EventKind::OptionRemoved {
            node,
            option,
            explanation: working::Explanation::Shared { .. },
            ..
        } = event.kind
        {
            self.0.push((node, option));
        }
    }
}

/// Returns what the workers published on `board`.
fn published<C: Copy>(board: &Board<SharedRemoval<C>>) -> Vec<SharedRemoval<C>> {
    let mut items = Vec::new();
    board.read_news(&mut 0, usize::MAX, &mut items);
    items
}

/// Runs exact worker `worker` of `config` to its end or `limits`, on
/// `incumbent` and `board`.
fn run_sharing_worker<C: ExactCost + Copy, K: working::Observer<C>>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
    incumbent: &Incumbent<C, usize>,
    board: &Board<SharedRemoval<C>>,
    worker: WorkerId,
    kernel: K,
) -> Searched<C> {
    let scaled = scaled_instance(instance, config).unwrap();
    run_worker(
        instance,
        scaled.as_ref(),
        config,
        Stop::AtFixpoint,
        &Inputs::default(),
        incumbent,
        &Control::new(limits, CancelSignal::default()),
        worker,
        &mut NoObserver,
        kernel,
        Some(board),
        Composition::Unsplit,
    )
}

/// A worker that starts after a peer published closed regions removes their
/// options below its root and still proves the optimum.
#[test]
fn a_worker_adopts_a_peers_closed_region() {
    // Large enough that the second worker must branch, since it reads the
    // board only below its root.
    let shape = Uniform {
        nodes: 9,
        max_options: 4,
        edge_percent: 50,
        forbidden_percent: 5,
        max_magnitude: 20,
    };
    let unseeded = |config| Config { seed: None, ..config };
    let mut adoptions = 0;
    for seed in 0..8 {
        let instance = uniform(&shape, seed, |draw| draw).unwrap();
        let incumbent = Incumbent::new();
        let board = Board::new();
        let config = unseeded(Config::DFS_BAB);
        run_sharing_worker(
            &instance,
            config,
            Limits::default(),
            &incumbent,
            &board,
            WorkerId(1),
            NoObserver,
        );
        let items = published(&board);

        let mut removals = Vec::new();
        let solved = run_sharing_worker(
            &instance,
            config,
            Limits::default(),
            &incumbent,
            &board,
            WorkerId(0),
            SharedRemovals(&mut removals),
        );
        assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum(&instance));
        for removal in &removals {
            assert!(items.iter().any(|item| (item.node, item.option) == *removal));
        }
        adoptions += removals.len();
    }
    assert!(adoptions > 0, "no worker adopted a published region");
}

/// Returns the least cost of an assignment of `instance` that gives `node`
/// option `option`, if one is finite.
fn least_cost_with(instance: &Instance<i64>, node: NodeId, option: usize) -> Option<i64> {
    finite_assignments(instance)
        .into_iter()
        .filter(|priced| priced.assignment[node.index()] == option)
        .map(|priced| priced.cost)
        .min()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn published_guards_never_exceed_the_optimum_with_that_option(
        instance in instances(|draw| draw),
        kind in 0..3_usize,
        limit in 1..=16_u64,
    ) {
        let unseeded = |config| Config { seed: None, ..config };
        let (config, limits) = match kind {
            0 => (unseeded(Config::DFS_BAB), Limits::default()),
            1 => (unseeded(Config::DFS_BAB_WDEG_VAC_ROOT), Limits::default()),
            _ => (
                unseeded(with_luby(Config::DFS_BAB_WDEG_EDAC)),
                Limits { nodes: Some(limit), ..Limits::default() },
            ),
        };
        let incumbent = Incumbent::new();
        let board = Board::new();
        run_sharing_worker(&instance, config, limits, &incumbent, &board, WorkerId(1), NoObserver);
        for SharedRemoval { node, option, guard } in published(&board) {
            if let Some(least) = least_cost_with(&instance, node, option) {
                prop_assert!(guard <= least, "{node:?}/{option} guarded by {guard} above {least}");
            }
        }
    }
}
