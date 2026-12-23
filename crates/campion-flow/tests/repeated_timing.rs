//! Times a repeated sequence of small changes in the style of a cost-GCC propagator: a
//! semi-assignment network of variables, values and costs, in which links close, their
//! capacity set to zero, and later reopen. Five solvers follow the same sequence:
//!
//! - `reoptimise`: [`SspWorkspace::reoptimise`] from the held flow and potentials, over
//!   columns that the caller changes in place;
//! - `warm`: [`SspWorkspace::solve_warm`] from the held potentials;
//! - `cold reused`: [`SspWorkspace::solve`], cold but in a workspace that keeps its buffers;
//! - `cold fresh`: [`ssp::solve`], which allocates its buffers on every call;
//! - `simplex`: [`network_simplex::solve`], which does too.
//!
//! It is ignored by default, because it only prints figures. Run it in release mode:
//!
//! ```sh
//! cargo test --release -p campion-flow --test repeated_timing -- --ignored --nocapture --test-threads=1
//! ```
//!
//! An untimed pass fixes the sequence with cold solves: [`DIVES`] dives, each closing up
//! to [`CLOSURES`] links that carry flow in the current optimum, one at a time, and then
//! reopening them in the opposite order. A closure that leaves no feasible assignment is
//! skipped. An untimed replay by each solver then checks every optimum from its
//! potentials against the pass's cost. Then [`ROUNDS`] timed replays each run the solvers
//! in an order that rotates between rounds, and time only the solve calls; building the
//! network of a step is outside the timer. SSP's augmentation totals must be the same in
//! every round.
//!
//! Each line gives the steps, the augmentation totals of `reoptimise`, `warm` and `cold
//! reused`, and for each solver the median time of the whole sequence in microseconds,
//! with the fastest and slowest in brackets, and the median of the rounds' ratios of its
//! time to `reoptimise`'s, with the least and greatest. `cold fresh` against `cold reused`
//! is the saving of the allocations; `cold reused` against `reoptimise` and `warm` is the
//! saving of the algorithm, which the augmentations confirm.

use std::time::{Duration, Instant};

use campion_flow::bipartite::{Link, Quota, SemiAssignment};
use campion_flow::ssp::{self, SspWorkspace};
use campion_flow::{Arc, FlowOutcome, Network, NetworkView, network_simplex};
use campion_graph::Digraph;
use campion_random::SplitMix64;

const ROUNDS: usize = 11;
const DIVES: usize = 10;
const CLOSURES: usize = 10;
const MAX_COST: u64 = 1000;

/// A cost-GCC: each variable takes one of `domain` random values at a random cost, and
/// each value is taken by between `quota.lower` and `quota.upper` variables.
struct CostGcc {
    name: &'static str,
    variables: u32,
    values: u32,
    domain: u32,
    quota: Quota,
}

const PROBLEMS: [CostGcc; 2] = [
    CostGcc {
        name: "cost-gcc-100-30-8",
        variables: 100,
        values: 30,
        domain: 8,
        quota: Quota { lower: 2, upper: 5 },
    },
    CostGcc {
        name: "cost-gcc-200-50-10",
        variables: 200,
        values: 50,
        domain: 10,
        quota: Quota { lower: 2, upper: 6 },
    },
];

#[test]
#[ignore = "prints timings; run in release mode with --ignored --nocapture"]
fn closures_and_restorations_of_a_cost_gcc() {
    println!(
        "instance: steps; augmentations reoptimise, warm, cold reused; \
         per solver: median [min, max] us, ratio to reoptimise [min, max]"
    );
    for problem in &PROBLEMS {
        report(problem);
    }
}

/// Prints the counts and timings of one problem's sequence.
fn report(problem: &CostGcc) {
    let start = problem.columns(1);
    let steps = sequence(&start, 2);
    let mut solvers = Solver::ALL.map(Contender::new);
    let augmentations = solvers
        .each_mut()
        .map(|contender| contender.replay(&start, &steps, Check::Costs).augmentations);

    let mut times: [Vec<Duration>; 5] = Default::default();
    for round in 0..ROUNDS {
        for offset in 0..solvers.len() {
            let index = (round + offset) % solvers.len();
            let replay = solvers[index].replay(&start, &steps, Check::Skip);
            assert_eq!(replay.augmentations, augmentations[index], "{}", problem.name);
            times[index].push(replay.time);
        }
    }
    let reoptimise = Solver::ALL
        .iter()
        .position(|&solver| solver == Solver::Reoptimise)
        .unwrap();
    let summaries: Vec<String> = Solver::ALL
        .iter()
        .zip(&times)
        .map(|(solver, solver_times)| {
            let ratios = solver_times
                .iter()
                .zip(&times[reoptimise])
                .map(|(time, base)| time.as_secs_f64() / base.as_secs_f64());
            format!(
                "{} {}, {}",
                solver.name(),
                micros(solver_times.clone()),
                ratio(ratios.collect())
            )
        })
        .collect();
    let counted: Vec<String> = augmentations.iter().flatten().map(u64::to_string).collect();
    println!(
        "{}: {}; {}; {}",
        problem.name,
        steps.len(),
        counted.join(", "),
        summaries.join(" | ")
    );
}

impl CostGcc {
    /// Returns the columns of the problem's network, drawn from `seed`, whose first edges
    /// are the links in order.
    fn columns(&self, seed: u64) -> Columns {
        let mut random = SplitMix64::new(seed);
        let mut links = Vec::new();
        let mut values: Vec<u32> = (0..self.values).collect();
        for variable in 0..self.variables {
            // The first `domain` values of a partial shuffle are a random domain.
            for chosen in 0..self.domain as usize {
                let swapped = chosen + random.below((values.len() - chosen) as u64) as usize;
                values.swap(chosen, swapped);
                let cost = random.below(MAX_COST + 1) as i64;
                links.push(Link {
                    row: variable,
                    column: values[chosen],
                    cost,
                });
            }
        }
        let quotas = vec![self.quota; self.values as usize];
        let problem = SemiAssignment::new(self.variables, &quotas, &links).unwrap();
        Columns::of(problem.network(), links.len())
    }
}

/// The columns of a network that a sequence changes in place, as a caller of
/// [`SspWorkspace::reoptimise`] owns them.
#[derive(Clone)]
struct Columns {
    graph: Digraph,
    supplies: Vec<i64>,
    lower_bounds: Vec<i64>,
    capacities: Vec<i64>,
    costs: Vec<i64>,
    /// The number of links, which are the first edges.
    links: usize,
}

impl Columns {
    fn of(network: &Network<i64>, links: usize) -> Self {
        let arcs = network.arcs();
        Self {
            graph: network.graph().clone(),
            supplies: network.supplies().to_vec(),
            lower_bounds: arcs.iter().map(|arc| arc.lower).collect(),
            capacities: arcs.iter().map(|arc| arc.capacity).collect(),
            costs: arcs.iter().map(|arc| arc.cost).collect(),
            links,
        }
    }

    fn view(&self) -> NetworkView<'_, i64> {
        NetworkView::new(
            &self.graph,
            &self.supplies,
            &self.lower_bounds,
            &self.capacities,
            &self.costs,
        )
        .unwrap()
    }

    fn network(&self) -> Network<i64> {
        let arcs = (0..self.costs.len())
            .map(|edge| Arc {
                lower: self.lower_bounds[edge],
                capacity: self.capacities[edge],
                cost: self.costs[edge],
            })
            .collect();
        Network::new(self.graph.clone(), self.supplies.clone(), arcs).unwrap()
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Close(link) => self.capacities[link] = 0,
            Change::Reopen(link) => self.capacities[link] = 1,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Change {
    Close(usize),
    Reopen(usize),
}

/// A change and the optimal cost after it.
struct Step {
    change: Change,
    cost: i64,
}

/// Returns the steps of the sequence from `start`, as [the module](self) describes, with
/// the links to close drawn from `seed`.
fn sequence(start: &Columns, seed: u64) -> Vec<Step> {
    let mut random = SplitMix64::new(seed);
    let mut columns = start.clone();
    let (mut flows, _) = cold_optimum(&columns).expect("the problem has an assignment");
    let mut steps = Vec::new();
    for _ in 0..DIVES {
        let mut closed = Vec::new();
        while closed.len() < CLOSURES {
            let mut used: Vec<usize> = (0..columns.links).filter(|&link| flows[link] > 0).collect();
            let closure = loop {
                if used.is_empty() {
                    break None;
                }
                let link = used.swap_remove(random.below(used.len() as u64) as usize);
                columns.apply(Change::Close(link));
                match cold_optimum(&columns) {
                    Some(optimum) => break Some((link, optimum)),
                    None => columns.apply(Change::Reopen(link)),
                }
            };
            let Some((link, (next_flows, cost))) = closure else {
                break;
            };
            flows = next_flows;
            closed.push(link);
            steps.push(Step {
                change: Change::Close(link),
                cost,
            });
        }
        for &link in closed.iter().rev() {
            columns.apply(Change::Reopen(link));
            let (next_flows, cost) = cold_optimum(&columns).expect("reopening a link keeps an assignment");
            flows = next_flows;
            steps.push(Step {
                change: Change::Reopen(link),
                cost,
            });
        }
    }
    steps
}

/// Returns an optimal flow of `columns` by a cold solve, and its checked cost, or `None`
/// if there is none.
fn cold_optimum(columns: &Columns) -> Option<(Vec<i64>, i64)> {
    let network = columns.network();
    match ssp::solve(&network).unwrap() {
        FlowOutcome::Optimal(optimal) => {
            let cost = network.check_optimal(&optimal).unwrap();
            Some((optimal.flows, cost))
        }
        FlowOutcome::Infeasible(_) => None,
        FlowOutcome::Unbounded(_) => panic!("no cycle of a semi-assignment is infinite"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Solver {
    Reoptimise,
    Warm,
    ColdReused,
    ColdFresh,
    Simplex,
}

impl Solver {
    const ALL: [Self; 5] = [
        Self::Reoptimise,
        Self::Warm,
        Self::ColdReused,
        Self::ColdFresh,
        Self::Simplex,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Reoptimise => "reoptimise",
            Self::Warm => "warm",
            Self::ColdReused => "cold reused",
            Self::ColdFresh => "cold fresh",
            Self::Simplex => "simplex",
        }
    }
}

/// A solver and the workspace that it keeps between the steps and the replays.
struct Contender {
    solver: Solver,
    workspace: SspWorkspace<i64>,
}

/// Whether a replay checks each optimum against the sequence's cost.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Costs,
    Skip,
}

/// The time that a replay spent in its solve calls, and the augmentations they made if the
/// solver counts them.
struct Replay {
    time: Duration,
    augmentations: Option<u64>,
}

impl Contender {
    fn new(solver: Solver) -> Self {
        Self {
            solver,
            workspace: SspWorkspace::new(),
        }
    }

    /// Follows `steps` from `start`, after an untimed cold solve of `start` that sets the
    /// workspace's flow and potentials.
    fn replay(&mut self, start: &Columns, steps: &[Step], check: Check) -> Replay {
        let mut columns = start.clone();
        self.workspace.solve_view(&columns.view()).unwrap();
        let mut time = Duration::ZERO;
        let mut augmentations = 0;
        for step in steps {
            columns.apply(step.change);
            let (elapsed, outcome) = self.solve(&columns);
            time += elapsed;
            augmentations += self.workspace.augmentations();
            if check == Check::Costs {
                let FlowOutcome::Optimal(optimal) = outcome else {
                    panic!("{}: every step has an optimum", self.solver.name());
                };
                assert_eq!(
                    columns.network().check_optimal(&optimal),
                    Ok(step.cost),
                    "{}",
                    self.solver.name()
                );
            }
        }
        let counts = matches!(self.solver, Solver::Reoptimise | Solver::Warm | Solver::ColdReused);
        Replay {
            time,
            augmentations: counts.then_some(augmentations),
        }
    }

    /// Solves `columns` in this contender's way, and returns the time of the solve call
    /// alone and the outcome. Building the view or network comes before the timer, and
    /// copying a workspace's outcome after it.
    fn solve(&mut self, columns: &Columns) -> (Duration, FlowOutcome<i64>) {
        let workspace = &mut self.workspace;
        match self.solver {
            Solver::Reoptimise => {
                let view = columns.view();
                let started = Instant::now();
                let outcome = workspace.reoptimise(&view).unwrap();
                (started.elapsed(), outcome.to_outcome())
            }
            Solver::Warm => {
                let network = columns.network();
                let started = Instant::now();
                let outcome = workspace.solve_warm(&network).unwrap();
                (started.elapsed(), outcome.to_outcome())
            }
            Solver::ColdReused => {
                let network = columns.network();
                let started = Instant::now();
                let outcome = workspace.solve(&network).unwrap();
                (started.elapsed(), outcome.to_outcome())
            }
            Solver::ColdFresh => {
                let network = columns.network();
                let started = Instant::now();
                let outcome = ssp::solve(&network).unwrap();
                (started.elapsed(), outcome)
            }
            Solver::Simplex => {
                let network = columns.network();
                let started = Instant::now();
                let outcome = network_simplex::solve(&network);
                (started.elapsed(), outcome)
            }
        }
    }
}

/// Returns the median of `durations` in microseconds, with the fastest and slowest.
fn micros(mut durations: Vec<Duration>) -> String {
    durations.sort();
    let micros = |index: usize| durations[index].as_micros();
    format!("{} [{}, {}]", micros(ROUNDS / 2), micros(0), micros(ROUNDS - 1))
}

/// Returns the median of `ratios`, with the least and greatest.
fn ratio(mut ratios: Vec<f64>) -> String {
    ratios.sort_by(f64::total_cmp);
    format!(
        "{:.2} [{:.2}, {:.2}]",
        ratios[ROUNDS / 2],
        ratios[0],
        ratios[ROUNDS - 1]
    )
}
