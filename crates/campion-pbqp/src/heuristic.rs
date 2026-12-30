//! The RN heuristic: LLVM's PBQP solver and its early-decision variants.
//!
//! [`solve`] applies the reductions R0, RE, RI, RII and RM until none applies.
//! While nodes remain, it then takes an RN step, a heuristic decision at the
//! node that a selection rule picks, and reduces again. Backpropagation
//! finally chooses an option for every node, latest elimination first.
//!
//! An RN step is either a late or an early decision ([`Timing`]):
//!
//! - Late decision, as in LLVM, disconnects the node from its neighbours and
//!   chooses its option during backpropagation, once the neighbours have
//!   theirs.
//! - Early decision chooses the option a that minimises
//!   c(a) + Σⱼ min_b (C(a, b) + cⱼ(b)) over the node's live edges, removes the
//!   node's other options, and folds its edges into the neighbours.
//!
//! A result after an RN step carries the root bound: c₀, the cost that every
//! assignment pays, as the reductions leave it before the first RN step, in
//! the caller's scale. The reductions preserve the optimum and leave every
//! remaining cost non-negative, so c₀ bounds the optimum from below. An f64
//! bound holds under floating-point arithmetic, as exact search's do.
//!
//! The [`Selection`] rules pick the node: LLVM's rule, the ratio of spill cost
//! to degree, or the largest degree. [`beam`] runs a beam of early-decision
//! runs. [`Config`] names the configurations that the solver registry will
//! offer:
//!
//! ```
//! use campion_core::Status;
//! use campion_pbqp::Instance;
//! use campion_pbqp::heuristic::{self, Config};
//!
//! let mut builder = Instance::<i64>::builder();
//! let first = builder.add_node(vec![0, 3])?;
//! let second = builder.add_node(vec![2, 0])?;
//! let matrix = builder.add_matrix(2, 2, vec![0, 5, 5, 0])?;
//! builder.add_edge(first, second, matrix)?;
//! let instance = builder.build()?;
//!
//! // The reductions alone solve a tree, so the result is optimal.
//! let report = heuristic::solve(&instance, Config::RN_LLVM);
//! assert_eq!(report.outcome.status(), Status::Optimal);
//! assert_eq!(report.outcome.solution().unwrap().assignment(), &[0, 0]);
//! assert_eq!(Config::RN_LLVM.id(), Some("pbqp.rn_llvm"));
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use std::time::Instant;

use campion_core::{Bound, Cost, Outcome, Report, Solution, Statistics};

use crate::model::{Assignment, Instance, NodeId};
use crate::propagation::{Classes, Engine, Stop, Wipeout};
use crate::reduction::{fold_into_neighbour, lowest, remove_infinite_unary};
use crate::search::{Control, Decision, restricted_graph};
use crate::working::{Adjacent, DecisionId, Elimination, EliminationRule, Reason, WorkingGraph};

pub mod beam;
pub(crate) mod selection;

use selection::{LlvmRule, MaxDegreeRule, NodeSelection, RatioRule};

/// When an RN step chooses its node's option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    /// When the node is reduced, from the costs to its neighbours' live
    /// options.
    Early,
    /// During backpropagation, once the neighbours have their options, as
    /// LLVM does.
    Late,
}

/// The rule that picks the node of an RN step. Option 0 of a node is its
/// spill option, as in register allocation, and the spill cost is its unary
/// cost, after the reductions' cost moves.
///
/// The same rules order the variables of exact search, where they pick the
/// node to branch on ([`exact::Order::Rule`](crate::exact::Order::Rule)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// LLVM's rule: a conservatively allocatable node if there is one, one
    /// that some option other than 0 is sure to suit whatever its neighbours
    /// choose. Otherwise the lowest spill cost, then the lowest degree.
    Llvm,
    /// The lowest spill cost per live edge.
    Ratio,
    /// The most live edges.
    MaxDegree,
}

/// A configuration of [`solve`]. Ties in the selection rules go to the lowest
/// node id, so a configuration gives the same result on every run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// When each RN step chooses its node's option.
    pub timing: Timing,
    /// Which node each RN step decides.
    pub selection: Selection,
}

impl Config {
    /// Late decision with LLVM's rule, the baseline: `pbqp.rn_llvm`.
    pub const RN_LLVM: Self = Self {
        timing: Timing::Late,
        selection: Selection::Llvm,
    };

    /// Early decision with LLVM's rule: `pbqp.rn_early_llvm`.
    pub const RN_EARLY_LLVM: Self = Self {
        timing: Timing::Early,
        selection: Selection::Llvm,
    };

    /// Early decision with the ratio rule: `pbqp.rn_early_ratio`.
    pub const RN_EARLY_RATIO: Self = Self {
        timing: Timing::Early,
        selection: Selection::Ratio,
    };

    /// Returns the registry id of a named configuration, or `None` for any
    /// other combination.
    pub fn id(self) -> Option<&'static str> {
        Self::NAMED
            .iter()
            .find(|(config, _)| *config == self)
            .map(|&(_, id)| id)
    }

    /// Returns the named configuration whose id is `id`, the inverse of
    /// [`id`](Self::id).
    pub fn from_id(id: &str) -> Option<Self> {
        Self::NAMED
            .iter()
            .find(|&&(_, named)| named == id)
            .map(|&(config, _)| config)
    }

    /// The registry of named configurations and their ids.
    const NAMED: [(Self, &'static str); 3] = [
        (Self::RN_LLVM, "pbqp.rn_llvm"),
        (Self::RN_EARLY_LLVM, "pbqp.rn_early_llvm"),
        (Self::RN_EARLY_RATIO, "pbqp.rn_early_ratio"),
    ];
}

/// Finds a solution of `instance` with the RN heuristic under `config`.
///
/// The solution's cost is the sum over the original tables, nodes first and
/// then edges, each in id order, so the checker accepts it at that cost.
///
/// - If the reductions alone eliminate every node, the outcome is
///   [`Outcome::Optimal`], or [`Outcome::Infeasible`] if they empty a domain.
/// - After an RN step, a solution of finite cost is [`Outcome::Feasible`]
///   with the root bound of the [module documentation](self). A heuristic
///   that reaches an infinite cost or empties a domain after an RN step
///   reports [`Outcome::Unknown`] with the same bound.
///
/// The statistics count each RN step as one search node.
pub fn solve<C: Cost>(instance: &Instance<C>, config: Config) -> Report<C, Assignment> {
    let start = Instant::now();
    let run = run(instance, &[], config);
    let outcome = run.outcome(instance);
    let statistics = Statistics {
        nodes: run.rn_steps,
        elapsed: start.elapsed(),
    };
    Report { outcome, statistics }
}

/// What the RN heuristic reached: the backpropagated assignment, whatever
/// its cost, or the wipeout that ended it, the root bound and the RN steps it
/// took. For beam RN, the assignment is the cheapest one that an entry
/// reached.
///
/// After a run under assumptions, the assignment satisfies them, and the
/// bound, a wipeout and the [outcome](Self::outcome) hold only for the
/// assignments that do: `Optimal` and `Infeasible` say nothing about the
/// whole instance.
pub(crate) struct Run<C> {
    pub(crate) assignment: Result<Assignment, Wipeout>,
    /// c₀ when the first RN step began, in the instance's normalised scale,
    /// or `None` if the run took no RN step.
    pub(crate) root_bound: Option<C>,
    pub(crate) rn_steps: u64,
}

impl<C: Cost> Run<C> {
    /// Returns the outcome that [`solve`] reports for this run.
    pub(crate) fn outcome(&self, instance: &Instance<C>) -> Outcome<C, Assignment> {
        let bound = self
            .root_bound
            .clone()
            .map(|constant| Bound::from(constant.plus(instance.offset())));
        match &self.assignment {
            Ok(assignment) => {
                let cost = instance.total_cost(assignment);
                match Solution::new(assignment.clone(), cost) {
                    Some(solution) if self.rn_steps == 0 => Outcome::Optimal { solution, witness: () },
                    Some(solution) => Outcome::Feasible { solution, bound },
                    None => Outcome::Unknown { bound },
                }
            }
            Err(_) if self.rn_steps == 0 => Outcome::Infeasible,
            Err(_) => Outcome::Unknown { bound },
        }
    }
}

/// Runs the RN heuristic under `config`, as [`solve`] does, on the options of
/// `instance` that `assumptions` leave. Assumptions that leave a node without
/// options end it in a wipeout before any step.
pub(crate) fn run<C: Cost>(instance: &Instance<C>, assumptions: &[Decision], config: Config) -> Run<C> {
    run_restricted(instance, assumptions, config, None).expect("RN without a stop runs to its end")
}

/// [`run`] without assumptions that asks `stop`, if any, before each
/// reduction to a fixpoint, and so before each RN step, whether to go on, and
/// returns `None` once it must stop. Between two looks the run does one
/// fixpoint and one RN step.
pub(crate) fn run_until<C: Cost>(instance: &Instance<C>, config: Config, stop: Option<&Control>) -> Option<Run<C>> {
    run_restricted(instance, &[], config, stop)
}

/// [`run`] that `stop`, if any, can end, as [`run_until`] describes.
fn run_restricted<C: Cost>(
    instance: &Instance<C>,
    assumptions: &[Decision],
    config: Config,
    stop: Option<&Control>,
) -> Option<Run<C>> {
    let graph = match restricted_graph(instance, assumptions) {
        Ok(graph) => graph,
        Err(wipeout) => {
            return Some(Run {
                assignment: Err(wipeout),
                root_bound: None,
                rn_steps: 0,
            });
        }
    };
    match config.selection {
        Selection::Llvm => run_with(graph, config.timing, &LlvmRule, stop),
        Selection::Ratio => run_with(graph, config.timing, &RatioRule, stop),
        Selection::MaxDegree => run_with(graph, config.timing, &MaxDegreeRule, stop),
    }
}

/// [`run_restricted`] on `graph`, which holds what the assumptions leave, with
/// the selection rule `rule`.
fn run_with<C: Cost>(
    mut graph: WorkingGraph<'_, C>,
    timing: Timing,
    rule: &impl NodeSelection,
    stop: Option<&Control>,
) -> Option<Run<C>> {
    let mut steps = RnSteps {
        count: 0,
        root_bound: None,
    };
    let eliminated = eliminate_every_node(&mut graph, timing, rule, stop, &mut steps)?;
    Some(Run {
        assignment: eliminated.map(|()| backpropagated(&graph)),
        root_bound: steps.root_bound,
        rn_steps: steps.count,
    })
}

/// The RN steps that a run has taken so far.
struct RnSteps<C> {
    count: u64,
    /// c₀ when the first step began, once it has.
    root_bound: Option<C>,
}

/// Reduces `graph`, and takes an RN step at the node that `rule` picks among
/// the remaining nodes whenever no reduction applies, until every node is
/// eliminated. Each run of the engine starts from the changes of the RN step
/// before it, which the graph's change feed holds. Records the RN steps in
/// `steps`. Asks `stop`, if any, before each run of the engine whether to go
/// on.
///
/// Returns a [`Wipeout`] if a reduction or an RN step empties a domain, and
/// `None` if `stop` ends the run first.
fn eliminate_every_node<C: Cost>(
    graph: &mut WorkingGraph<'_, C>,
    timing: Timing,
    rule: &impl NodeSelection,
    stop: Option<&Control>,
    steps: &mut RnSteps<C>,
) -> Option<Result<(), Wipeout>> {
    let mut engine = Engine::new(graph, Classes::HEURISTIC);
    while !stop.is_some_and(Control::must_stop) {
        let node = match reduce_and_select(graph, &mut engine, rule) {
            Ok(Some(node)) => node,
            Ok(None) => return Some(Ok(())),
            Err(wipeout) => return Some(Err(wipeout)),
        };
        steps.root_bound.get_or_insert(graph.constant());
        steps.count += 1;
        match timing {
            Timing::Late => decide_late(graph, node),
            Timing::Early => {
                if let Err(wipeout) = decide_early(graph, node, DecisionId::new(steps.count)) {
                    return Some(Err(wipeout));
                }
            }
        }
    }
    None
}

/// Runs `engine` on `graph` to its fixpoint and returns the node that `rule`
/// picks among the remaining nodes, or `None` once every node is eliminated.
///
/// Returns a [`Wipeout`] if a reduction empties a domain.
fn reduce_and_select<C: Cost>(
    graph: &mut WorkingGraph<'_, C>,
    engine: &mut Engine<C>,
    rule: &impl NodeSelection,
) -> Result<Option<NodeId>, Wipeout> {
    engine.run(graph, Stop::AtFixpoint, C::INFINITY)?;
    let remaining = (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| !graph.is_eliminated(node));
    Ok(rule.select(graph, remaining))
}

/// Returns the assignment that backpropagation gives once every node of
/// `graph` is eliminated.
fn backpropagated<C: Cost>(graph: &WorkingGraph<'_, C>) -> Assignment {
    let mut assignment = vec![0; graph.node_count()];
    graph.backpropagate(&mut assignment);
    assignment
}

/// Late-decision RN: disconnects the live edges of `node` without moving
/// their costs and eliminates it.
fn decide_late<C: Cost>(graph: &mut WorkingGraph<'_, C>, node: NodeId) {
    let used = adjacent_by_neighbour(graph, node);
    for entry in &used {
        graph.disconnect(entry.edge);
    }
    let rule = EliminationRule::LateDecision { used };
    graph.eliminate(Elimination { node, rule });
}

/// Early-decision RN: removes the options of `node` with an infinite unary
/// cost and then decides the option that [`early_choice`] gives, as
/// [`decide_early_as`] does.
///
/// Returns a [`Wipeout`] if `node` or a neighbour has no live option left.
fn decide_early<C: Cost>(graph: &mut WorkingGraph<'_, C>, node: NodeId, id: DecisionId) -> Result<(), Wipeout> {
    remove_infinite_unary(graph, node)?;
    let chosen = early_choice(graph, node);
    decide_early_as(graph, node, chosen, id)
}

/// Decides `chosen` at `node` early: removes the node's options of infinite
/// unary cost and then every other live option, as the decision `id`, folds
/// each live edge into its neighbour as RI does and eliminates the node.
///
/// Returns a [`Wipeout`] if `node` or a neighbour has no live option left.
fn decide_early_as<C: Cost>(
    graph: &mut WorkingGraph<'_, C>,
    node: NodeId,
    chosen: usize,
    id: DecisionId,
) -> Result<(), Wipeout> {
    remove_infinite_unary(graph, node)?;
    let used = adjacent_by_neighbour(graph, node);
    for option in 0..graph.domain(node).len() {
        if option != chosen {
            graph.remove_option(node, option, Reason::Decision { id });
        }
    }
    for &entry in &used {
        fold_into_neighbour(graph, node, entry);
        graph.disconnect(entry.edge);
        if graph.domain(entry.neighbour).count() == 0 {
            return Err(Wipeout { node: entry.neighbour });
        }
    }
    let rule = EliminationRule::EarlyDecision { used };
    graph.eliminate(Elimination { node, rule });
    Ok(())
}

/// Returns the live option a of `node` of least [`early_scores`], the lowest
/// option on a tie.
///
/// # Panics
///
/// Panics if `node` has no live option of finite unary cost.
fn early_choice<C: Cost>(graph: &WorkingGraph<'_, C>, node: NodeId) -> usize {
    let mut scores = early_scores(graph, node);
    let first = scores
        .next()
        .expect("an RN node has a live option of finite unary cost");
    let (chosen, _) = scores.fold(
        first,
        |(best, least), (option, score)| {
            if score < least { (option, score) } else { (best, least) }
        },
    );
    chosen
}

/// Returns each live option a of `node` with a finite unary cost, in
/// increasing order, with its score s(a) = c̃(a) + Σ min_b (C̃(a, b) + c̃(b)),
/// summed over the node's live edges in neighbour order, with b ranging over
/// the neighbour's live options. Costs are the reparametrised ones.
///
/// Removing options of `node` moves no cost, so the scores are the same
/// before and after [`remove_infinite_unary`].
fn early_scores<'g, C: Cost>(graph: &'g WorkingGraph<'_, C>, node: NodeId) -> impl Iterator<Item = (usize, C)> + 'g {
    let used: Box<[_]> = adjacent_by_neighbour(graph, node)
        .iter()
        .map(|&entry| (entry.neighbour, graph.entry_matrix(entry)))
        .collect();
    let score = move |own| {
        used.iter()
            .fold(graph.unary_cost(node, own), |sum, (neighbour, matrix)| {
                let through = graph
                    .domain(*neighbour)
                    .iter()
                    .map(|other| matrix.cost(own, other).plus(graph.unary_cost(*neighbour, other)));
                sum.plus(lowest(through))
            })
    };
    graph
        .domain(node)
        .iter()
        .filter(move |&option| !graph.unary_cost(node, option).is_infinite())
        .map(move |option| (option, score(option)))
}

/// Returns the live edges of `node`, ordered by neighbour.
fn adjacent_by_neighbour<C: Cost>(graph: &WorkingGraph<'_, C>, node: NodeId) -> Box<[Adjacent]> {
    let mut entries: Box<[Adjacent]> = graph.adjacent(node).into();
    entries.sort_by_key(|entry| entry.neighbour);
    entries
}

#[cfg(test)]
mod tests {
    use campion_core::{Limits, SolutionChecker};
    use campion_testkit::{property_config, proven_optimum};
    use proptest::prelude::*;
    use proptest::test_runner::TestCaseError;

    use super::*;
    use crate::brute_force;
    use crate::generators::{Uniform, uniform};

    const INF: i64 = i64::MAX;

    /// The named configurations and the max-degree rule under both timings.
    const CONFIGS: [Config; 5] = [
        Config::RN_LLVM,
        Config::RN_EARLY_LLVM,
        Config::RN_EARLY_RATIO,
        Config {
            timing: Timing::Late,
            selection: Selection::MaxDegree,
        },
        Config {
            timing: Timing::Early,
            selection: Selection::MaxDegree,
        },
    ];

    /// An edge to add: the two node indices and the matrix's costs, row by row.
    type EdgeSpec = (usize, usize, Vec<i64>);

    fn build(unary: &[Vec<i64>], edges: &[EdgeSpec]) -> Instance<i64> {
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = unary
            .iter()
            .map(|costs| builder.add_node(costs.clone()).unwrap())
            .collect();
        for (from, to, costs) in edges {
            let (rows, cols) = (unary[*from].len(), unary[*to].len());
            let matrix = builder.add_matrix(rows, cols, costs.clone()).unwrap();
            builder.add_edge(nodes[*from], nodes[*to], matrix).unwrap();
        }
        builder.build().unwrap()
    }

    /// Instances from [`uniform`], small enough for brute force and dense
    /// enough that the reductions often leave nodes for RN.
    fn generated<C: Cost>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
        (4..=8_usize, 2..=3_usize, 50..=100_u32, 0..=10_u32, any::<u64>()).prop_map(
            move |(nodes, max_options, edge_percent, forbidden_percent, seed)| {
                let parameters = Uniform {
                    nodes,
                    max_options,
                    edge_percent,
                    forbidden_percent,
                    max_magnitude: 5,
                };
                uniform(&parameters, seed, to_cost).unwrap()
            },
        )
    }

    fn optimum<C: Cost>(instance: &Instance<C>) -> Option<C> {
        let report = brute_force::solve(instance, Limits::default()).unwrap();
        proven_optimum(instance, &report.outcome)
    }

    /// Checks every claim of a heuristic solve against brute force and the
    /// checker, its root bound included, and that a second run repeats it.
    fn check_solve<C: Cost>(instance: &Instance<C>, config: Config) -> Result<(), TestCaseError> {
        check_claims(instance, |instance| solve(instance, config))
    }

    /// [`check_solve`] for any solve of the heuristic's statuses.
    fn check_claims<C: Cost>(
        instance: &Instance<C>,
        solve: impl Fn(&Instance<C>) -> Report<C, Assignment>,
    ) -> Result<(), TestCaseError> {
        let optimum = optimum(instance);
        let report = solve(instance);
        let rn_steps = report.statistics.nodes;

        if let Some(solution) = report.outcome.solution() {
            prop_assert!(instance.check(solution).is_ok());
            prop_assert!(optimum.clone().is_some_and(|optimum| optimum <= solution.cost()));
        }
        match &report.outcome {
            Outcome::Optimal { solution, .. } => {
                prop_assert_eq!(rn_steps, 0);
                prop_assert_eq!(Some(solution.cost()), optimum);
            }
            Outcome::Infeasible => {
                prop_assert_eq!(rn_steps, 0);
                prop_assert_eq!(optimum, None);
            }
            Outcome::Feasible { .. } | Outcome::Unknown { .. } => {
                prop_assert!(rn_steps > 0);
                let bound = report.outcome.bound();
                prop_assert!(bound.is_some(), "an RN step left no root bound");
                if let Some(optimum) = optimum {
                    prop_assert!(
                        bound <= Some(optimum.clone()),
                        "bound {bound:?} above the optimum {optimum:?}"
                    );
                }
                if let Some(solution) = report.outcome.solution() {
                    prop_assert!(bound <= Some(solution.cost()), "bound {bound:?} above the cost");
                }
            }
        }
        let again = solve(instance);
        prop_assert_eq!(again.outcome, report.outcome);
        prop_assert_eq!(again.statistics.nodes, rn_steps);
        Ok(())
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn solutions_check_and_claims_hold_on_i64(instance in generated(|draw| draw)) {
            for config in CONFIGS {
                check_solve(&instance, config)?;
            }
        }

        #[test]
        fn solutions_check_and_claims_hold_on_dyadic_f64(instance in generated(|draw| draw as f64 / 8.0)) {
            for config in CONFIGS {
                check_solve(&instance, config)?;
            }
        }

        #[test]
        fn beam_of_width_one_is_early_rn_on_i64(instance in generated(|draw| draw)) {
            check_width_one(&instance)?;
        }

        #[test]
        fn beam_of_width_one_is_early_rn_on_dyadic_f64(instance in generated(|draw| draw as f64 / 8.0)) {
            check_width_one(&instance)?;
        }

        #[test]
        fn beam_solutions_check_and_claims_hold_on_i64(instance in generated(|draw| draw)) {
            for width in BEAM_WIDTHS {
                check_claims(&instance, |instance| beam::solve(instance, beam_config(width)))?;
            }
        }

        #[test]
        fn beam_solutions_check_and_claims_hold_on_dyadic_f64(instance in generated(|draw| draw as f64 / 8.0)) {
            for width in BEAM_WIDTHS {
                check_claims(&instance, |instance| beam::solve(instance, beam_config(width)))?;
            }
        }
    }

    /// Beam widths that keep children of several entries on the generated
    /// instances.
    const BEAM_WIDTHS: [usize; 2] = [2, 5];

    fn beam_config(width: usize) -> beam::Config {
        beam::Config {
            width: width.try_into().unwrap(),
        }
    }

    /// Checks that a beam of width 1 reports what `pbqp.rn_early_llvm`
    /// reports, RN steps included.
    fn check_width_one<C: Cost>(instance: &Instance<C>) -> Result<(), TestCaseError> {
        let early = solve(instance, Config::RN_EARLY_LLVM);
        let beam = beam::solve(instance, beam_config(1));
        prop_assert_eq!(beam.outcome, early.outcome);
        prop_assert_eq!(beam.statistics.nodes, early.statistics.nodes);
        Ok(())
    }

    #[test]
    fn beam_of_width_one_keeps_early_rns_option_when_keys_round_together() {
        // Two disconnected K4s whose nodes pay h for option 1 and h on each
        // edge where both ends take option 0, with h = 2^55 and then h = 1.
        // After the first component, g is so large that g + 1 and g + 3 round
        // to one f64 key, but early RN still picks the option of score 1.
        let mut builder = Instance::<f64>::builder();
        for scale in [2f64.powi(55), 1.0] {
            let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![0.0, scale]).unwrap()).collect();
            let both_zero = builder.add_matrix(2, 2, vec![scale, 0.0, 0.0, 0.0]).unwrap();
            for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
                builder.add_edge(nodes[first], nodes[second], both_zero).unwrap();
            }
        }
        let instance = builder.build().unwrap();
        check_width_one(&instance).unwrap();
    }

    #[test]
    fn a_cycle_with_a_pendant_is_solved_optimally_by_reductions() {
        // RI removes the pendant 4, then RII reduces the cycle 0–1–2–3–0.
        let instance = build(
            &[vec![0, 1], vec![1, 0], vec![0, 2], vec![1, 0], vec![3, 0]],
            &[
                (0, 1, vec![0, 2, 1, 0]),
                (1, 2, vec![1, 0, 0, 3]),
                (2, 3, vec![0, 1, 2, 0]),
                (0, 3, vec![2, 0, 0, 1]),
                (0, 4, vec![0, 4, 2, 0]),
            ],
        );
        for config in CONFIGS {
            let report = solve(&instance, config);
            assert_eq!(report.statistics.nodes, 0);
            assert_eq!(proven_optimum(&instance, &report.outcome), optimum(&instance));
        }
    }

    #[test]
    fn a_path_whose_reductions_empty_a_domain_is_infeasible() {
        // Edge 0–1 forces node 1 to option 0, which edge 1–2 forbids.
        let instance = build(
            &[vec![0, 0], vec![0, 0], vec![0, 0]],
            &[(0, 1, vec![0, INF, 0, INF]), (1, 2, vec![INF, INF, 0, 0])],
        );
        for config in CONFIGS {
            assert_eq!(solve(&instance, config).outcome, Outcome::Infeasible);
        }
    }

    #[test]
    fn three_colouring_k4_after_an_rn_step_is_unknown() {
        // No reduction applies to the complete graph on four nodes, and it has
        // no proper three-colouring.
        let differ = vec![INF, 0, 0, 0, INF, 0, 0, 0, INF];
        let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
        let edges: Vec<EdgeSpec> = pairs.iter().map(|&(a, b)| (a, b, differ.clone())).collect();
        let instance = build(&vec![vec![0, 0, 0]; 4], &edges);
        for config in CONFIGS {
            let report = solve(&instance, config);
            assert_eq!(report.outcome, Outcome::Unknown { bound: Some(0.into()) });
            assert!(report.statistics.nodes > 0);
        }
    }

    #[test]
    fn the_named_configurations_have_registry_ids() {
        assert_eq!(Config::RN_LLVM.id(), Some("pbqp.rn_llvm"));
        assert_eq!(Config::RN_EARLY_LLVM.id(), Some("pbqp.rn_early_llvm"));
        assert_eq!(Config::RN_EARLY_RATIO.id(), Some("pbqp.rn_early_ratio"));
        assert_eq!(CONFIGS[3].id(), None);
        assert_eq!(CONFIGS[4].id(), None);
    }
}
