//! Solves the pricing rounds of one shared instance with one Campion solver, for the
//! ESPPRC comparison that `benchmarks/espprc_reference.py` runs.
//!
//! Usage: `espprc_reference SOLVER INSTANCE`, where SOLVER is `labelling`,
//! `bidirectional`, `bucket-screened` or `enumeration`. The instance file holds
//! whitespace-separated numbers:
//!
//! ```text
//! nodes edges resources source sink
//! budget per resource
//! per edge: tail head, then its consumption of each resource
//! rounds
//! per round: one cost per edge, in edge order
//! ```
//!
//! The driver builds the instance once, then for each round replaces the costs with
//! [`Instance::set_costs`] and solves with one workspace, as a pricing loop would. It
//! times the solve alone, without reading the file or repricing. It prints one JSON line
//! per round with the status, the cost, the path as node ids from the source, the
//! seconds, and the solver's [`LabelCounts`].
//!
//! `enumeration` lists every elementary path with
//! [`elementary_paths`](campion_resource_constrained_path::brute_force::elementary_paths)
//! and keeps the cheapest one that the checker accepts. It prints the status
//! `too-many-paths` for an instance with too many paths to list.

use std::error::Error;
use std::process::ExitCode;
use std::str::{FromStr, SplitWhitespace};
use std::time::{Duration, Instant};

use campion_core::{Limits, Outcome, SolutionChecker, Status};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_resource_constrained_path::bidirectional::BidirectionalWorkspace;
use campion_resource_constrained_path::brute_force::elementary_paths;
use campion_resource_constrained_path::labelling::LabellingWorkspace;
use campion_resource_constrained_path::{Instance, LabelCounts};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("espprc_reference: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().collect();
    let [_, solver, path] = arguments.as_slice() else {
        return Err("usage: espprc_reference SOLVER INSTANCE".into());
    };
    let mut solver = Solver::from_name(solver)?;
    let (mut instance, rounds) = read_instance(&std::fs::read_to_string(path)?)?;
    for (round, costs) in rounds.iter().enumerate() {
        instance.set_costs(costs)?;
        let result = solver.solve(&instance);
        println!("{}", result.to_json(round, &instance));
    }
    Ok(())
}

/// A Campion solver with the workspace it keeps between rounds, or the enumeration.
enum Solver {
    Labelling(Box<LabellingWorkspace>),
    Bidirectional(Box<BidirectionalWorkspace>),
    Enumeration,
}

impl Solver {
    fn from_name(name: &str) -> Result<Self, String> {
        match name {
            "labelling" => Ok(Self::Labelling(Box::default())),
            "bidirectional" => Ok(Self::Bidirectional(Box::default())),
            "bucket-screened" => Ok(Self::Bidirectional(Box::new(
                BidirectionalWorkspace::with_bucket_screening(),
            ))),
            "enumeration" => Ok(Self::Enumeration),
            _ => Err(format!("unknown solver {name}")),
        }
    }

    fn solve(&mut self, instance: &Instance) -> RoundResult {
        let start = Instant::now();
        let (outcome, counts) = match self {
            Self::Labelling(workspace) => (workspace.solve(instance, Limits::default()).outcome, workspace.counts()),
            Self::Bidirectional(workspace) => {
                (workspace.solve(instance, Limits::default()).outcome, workspace.counts())
            }
            Self::Enumeration => return enumerate(instance),
        };
        RoundResult {
            status: status_name(&outcome),
            solution: outcome
                .solution()
                .map(|solution| (solution.cost(), solution.assignment().clone())),
            counts: Some(counts),
            elapsed: start.elapsed(),
        }
    }
}

fn status_name(outcome: &Outcome<i64, Vec<EdgeId>>) -> &'static str {
    match outcome.status() {
        Status::Optimal => "optimal",
        Status::Feasible => "feasible",
        Status::Infeasible => "infeasible",
        Status::Unknown => "unknown",
    }
}

/// Lists every elementary path and returns the cheapest one that the checker accepts.
fn enumerate(instance: &Instance) -> RoundResult {
    let start = Instant::now();
    let (status, solution) = match elementary_paths(instance) {
        Err(_) => ("too-many-paths", None),
        Ok(paths) => {
            let cheapest = paths
                .into_iter()
                .filter_map(|path| instance.recompute_cost(&path).ok().map(|cost| (cost, path)))
                .min_by_key(|&(cost, _)| cost);
            (if cheapest.is_some() { "optimal" } else { "infeasible" }, cheapest)
        }
    };
    RoundResult {
        status,
        solution,
        counts: None,
        elapsed: start.elapsed(),
    }
}

/// What one solver returned for one round.
struct RoundResult {
    status: &'static str,
    /// The cost that the solver reported and the path.
    solution: Option<(i64, Vec<EdgeId>)>,
    /// The solver's counts, absent for the enumeration.
    counts: Option<LabelCounts>,
    elapsed: Duration,
}

impl RoundResult {
    fn to_json(&self, round: usize, instance: &Instance) -> String {
        let (cost, nodes) = match &self.solution {
            Some((cost, path)) => {
                let nodes: Vec<String> = path_nodes(instance, path)
                    .iter()
                    .map(|node| node.index().to_string())
                    .collect();
                (cost.to_string(), nodes.join(", "))
            }
            None => ("null".to_owned(), String::new()),
        };
        let counts = self.counts.map_or(String::new(), |counts| {
            format!(
                ", \"labels\": {}, \"dominance_checks\": {}, \"join_checks\": {}, \"bucket_checks\": {}",
                counts.labels, counts.dominance_checks, counts.join_checks, counts.bucket_checks
            )
        });
        format!(
            "{{\"round\": {round}, \"status\": \"{}\", \"cost\": {cost}, \"path\": [{nodes}], \"seconds\": {}{counts}}}",
            self.status,
            self.elapsed.as_secs_f64()
        )
    }
}

/// Returns the nodes that `path` visits, from the source.
fn path_nodes(instance: &Instance, path: &[EdgeId]) -> Vec<NodeId> {
    let graph = instance.graph();
    std::iter::once(instance.source())
        .chain(path.iter().map(|&edge| graph.ends(edge)[1]))
        .collect()
}

/// The edge costs of each pricing round, one cost per edge in edge order.
type RoundCosts = Vec<Vec<i64>>;

/// Reads an instance file of the format in the module documentation and returns the
/// instance, with the first round's costs, and every round's costs.
fn read_instance(text: &str) -> Result<(Instance, RoundCosts), Box<dyn Error>> {
    let mut tokens = text.split_whitespace();
    let nodes: u32 = next(&mut tokens)?;
    let edges: usize = next(&mut tokens)?;
    let resources: usize = next(&mut tokens)?;
    let source = NodeId::new(next(&mut tokens)?);
    let sink = NodeId::new(next(&mut tokens)?);
    let budgets = (0..resources)
        .map(|_| next(&mut tokens))
        .collect::<Result<Vec<u64>, _>>()?;
    let (mut tails, mut heads) = (Vec::with_capacity(edges), Vec::with_capacity(edges));
    let mut consumption = Vec::with_capacity(edges * resources);
    for _ in 0..edges {
        tails.push(next(&mut tokens)?);
        heads.push(next(&mut tokens)?);
        for _ in 0..resources {
            consumption.push(next(&mut tokens)?);
        }
    }
    let rounds: usize = next(&mut tokens)?;
    let round_costs = (0..rounds)
        .map(|_| (0..edges).map(|_| next(&mut tokens)).collect::<Result<Vec<i64>, _>>())
        .collect::<Result<Vec<_>, _>>()?;
    let first_costs = round_costs.first().ok_or("the instance has no rounds")?.clone();
    let graph = Digraph::from_edges(nodes, &tails, &heads)?;
    let instance = Instance::new(graph, source, sink, consumption, budgets, first_costs)?;
    Ok((instance, round_costs))
}

fn next<T: FromStr>(tokens: &mut SplitWhitespace) -> Result<T, Box<dyn Error>>
where
    T::Err: Error + 'static,
{
    Ok(tokens.next().ok_or("the instance file ends early")?.parse()?)
}
