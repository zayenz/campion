//! Scripted rounds of the master, without threads: each feeds it synthetic
//! task reports and checks what it leases, how it splits a node limit, what
//! it reports and what it claims. Decisions are synthetic, since neither
//! the master nor its pool reads them, but every probe's bounds fit the
//! solutions found.

use campion_core::{Bound, Outcome, Status};

use super::*;
use crate::exact::{Branching, RootDac};
use crate::model::NodeId;
use crate::propagation::{Classes, Stop};
use crate::search::Settings;
use crate::search::events::{SearchEvent, SearchEventKind};
use crate::search::frontier::Opened;
use crate::search::ordering::WeightedDegree;

const INF: i64 = i64::MAX;

type TestRounds<'m, 'a> = Rounds<'m, 'a, i64, WeightedDegree, Recorder>;

/// One node whose option k costs k, so that the assignment `[k]` is a
/// solution of cost k and the offset is 0.
fn instance() -> Instance<i64> {
    let mut builder = Instance::builder();
    builder.add_node((0..10).collect()).unwrap();
    builder.build().unwrap()
}

fn setup() -> Setup {
    Setup {
        branching: Branching::Binary,
        settings: Settings::new(Classes::SEARCH),
        root_dac: RootDac::Once,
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
    }
}

/// A branch left open at `depth` with `bound`, its decision distinct for
/// each `option`.
fn opened(depth: usize, option: usize, bound: i64) -> Opened<Decision, i64> {
    Opened {
        depth,
        decision: Decision::Assign {
            node: NodeId::new(0),
            option,
        },
        bound,
    }
}

/// The report of the task at `index` that explored `lease` with `lane`,
/// leaving the branches `open` directly below its node, under `cutoff`,
/// after `nodes` nodes, with the solution `[cost]` if it found one.
fn report(
    index: usize,
    lease: &Lease<Decision, i64>,
    lane: Lane<WeightedDegree>,
    open: Vec<Opened<Decision, i64>>,
    cutoff: i64,
    nodes: u64,
    solution: Option<i64>,
) -> TaskReport<i64, WeightedDegree> {
    TaskReport {
        index,
        lane,
        probe: Probe {
            lease: lease.id,
            below: Vec::new(),
            open,
            abandoned: INF,
            cutoff,
        },
        solution: solution.map(|cost| {
            Arc::new(Solution {
                cost,
                assignment: vec![usize::try_from(cost).unwrap()],
                epoch: 1,
            })
        }),
        nodes,
        range_fault: None,
    }
}

/// The report of `task` that closed its region in `nodes` nodes under
/// `cutoff`, with the solution `[cost]` if it found one.
fn closed(
    task: Task<i64, WeightedDegree>,
    cutoff: i64,
    nodes: u64,
    solution: Option<i64>,
) -> TaskReport<i64, WeightedDegree> {
    report(task.index, &task.lease, task.lane, Vec::new(), cutoff, nodes, solution)
}

/// A lane as a new search starts it.
fn new_lane() -> Lane<WeightedDegree> {
    Lane {
        order: WeightedDegree::default(),
        backtrack_limit: BacktrackLimit::new(),
        nodes: 0,
    }
}

/// What the master's observer saw.
#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Solution(i64),
    Bound(i64),
}

#[derive(Default)]
struct Recorder {
    seen: Vec<Seen>,
}

impl SearchObserver<i64> for Recorder {
    fn observe(&mut self, event: SearchEvent<'_, i64>) {
        match event.kind {
            SearchEventKind::Solution { cost, .. } => self.seen.push(Seen::Solution(cost)),
            SearchEventKind::LowerBound { bound } => self.seen.push(Seen::Bound(bound)),
            _ => {}
        }
    }
}

/// Runs `script` on a master of rounds of at most `k` tasks under `limits`,
/// and returns the result of the search it finishes and what the observer
/// saw.
fn script_rounds(k: usize, limits: Limits, script: impl FnOnce(&mut TestRounds<'_, '_>)) -> (Searched<i64>, Vec<Seen>) {
    let instance = instance();
    let incumbent = Incumbent::new();
    let mut view = IncumbentView::new(&instance, &incumbent);
    let mut recorder = Recorder::default();
    let control = Control::new(limits, CancelSignal::default());
    let tasks = NonZeroUsize::new(k).unwrap();
    let mut rounds = Rounds::new(
        &mut view,
        &mut recorder,
        &control,
        setup(),
        &WeightedDegree::default(),
        tasks,
    );
    script(&mut rounds);
    let solved = rounds.finish(None);
    (solved, recorder.seen)
}

/// Runs round 0, whose root task opens a branch of bound b for each b in
/// `bounds`, in one node.
fn explore_root(rounds: &mut TestRounds<'_, '_>, bounds: &[i64]) {
    let mut round = rounds.next_round().unwrap();
    assert_eq!(round.len(), 1, "the root is leased alone");
    let root = round.pop().unwrap();
    assert!(root.lease.path.is_empty());
    assert_eq!(root.lease.bound, 0);
    let open = (0..)
        .zip(bounds)
        .map(|(option, &bound)| opened(0, option, bound))
        .collect();
    rounds.merge(vec![report(root.index, &root.lease, root.lane, open, INF, 1, None)]);
}

#[test]
fn node_budgets_split_the_nodes_left_exactly() {
    assert_eq!(node_budgets(3, Some(10)).collect::<Vec<_>>(), [4, 3, 3]);
    assert_eq!(node_budgets(2, Some(2)).collect::<Vec<_>>(), [1, 1]);
    assert_eq!(
        node_budgets(2, Some(3 * PROBE_NODES)).collect::<Vec<_>>(),
        [PROBE_NODES, PROBE_NODES]
    );
    assert_eq!(node_budgets(2, None).collect::<Vec<_>>(), [PROBE_NODES, PROBE_NODES]);
}

#[test]
fn a_round_leases_at_most_one_region_per_lane_and_per_node_left() {
    let limits = Limits {
        nodes: Some(4),
        ..Limits::default()
    };
    let (solved, seen) = script_rounds(5, limits, |rounds| {
        explore_root(rounds, &[1, 2, 3, 4, 5]);
        let round = rounds.next_round().unwrap();
        // Three nodes are left for five lanes.
        let bounds: Vec<i64> = round.iter().map(|task| task.lease.bound).collect();
        assert_eq!(bounds, [1, 2, 3], "the least bounds go first");
        assert!(round.iter().all(|task| task.node_budget == 1));
        let reports = round.into_iter().map(|task| closed(task, INF, 1, None)).collect();
        rounds.merge(reports);
        assert!(rounds.next_round().is_none(), "the node limit is reached");
    });
    assert_eq!(solved.report.statistics.nodes, 4);
    assert_eq!(
        solved.report.outcome,
        Outcome::Unknown {
            bound: Some(Bound::from(4))
        }
    );
    assert_eq!(seen, [Seen::Bound(1), Seen::Bound(4)]);
}

#[test]
fn a_range_fault_in_a_task_ends_the_search_after_its_round() {
    let fault = RangeFault { component: 1 };
    let (solved, _) = script_rounds(2, Limits::default(), |rounds| {
        explore_root(rounds, &[1, 2, 3]);
        let mut round = rounds.next_round().unwrap();
        let faulted = round.pop().unwrap();
        let mut reports = vec![closed(round.pop().unwrap(), INF, 1, None)];
        reports.push(TaskReport {
            range_fault: Some(fault),
            ..abandon(faulted)
        });

        rounds.merge(reports);

        assert_eq!(rounds.control.range_fault(), Some(fault));
        assert!(rounds.next_round().is_none());
    });
    assert_eq!(solved.report.outcome.status(), Status::Unknown);
}

#[test]
fn a_round_merges_in_task_order_whatever_order_tasks_finish_in() {
    let (senders, receivers): (Vec<_>, Vec<_>) = (0..2).map(|_| mpsc::channel()).unzip();
    let (report_sender, reports) = mpsc::channel();
    script_rounds(3, Limits::default(), |rounds| {
        explore_root(rounds, &[1, 2, 3]);
        let round = rounds.next_round().unwrap();
        assert_eq!(round.len(), 3);
        // Scripted workers: task 2 finishes first, on worker 0, then task 1
        // on worker 1, and task 0 last, on worker 0.
        for (worker, task) in [0, 1, 0].into_iter().zip(round.iter().rev()) {
            let report = report(task.index, &task.lease, new_lane(), Vec::new(), INF, 1, None);
            report_sender.send(Message::Done { worker, report }).unwrap();
        }

        let reports = execute(round, &senders, &reports).unwrap();

        let indices: Vec<usize> = reports.iter().map(|report| report.index).collect();
        assert_eq!(indices, [0, 1, 2]);
        rounds.merge(reports);
    });
    let handed: Vec<usize> = receivers.iter().map(|receiver| receiver.try_iter().count()).collect();
    assert_eq!(handed, [2, 1], "worker 0 takes the third task once it is idle");
}

#[test]
fn a_solution_offered_at_the_barrier_closes_the_queue_it_prunes() {
    let (solved, seen) = script_rounds(2, Limits::default(), |rounds| {
        explore_root(rounds, &[3, 4, 5]);
        let mut round = rounds.next_round().unwrap();
        let second = round.pop().unwrap();
        let first = round.pop().unwrap();
        assert_eq!((first.lease.bound, second.lease.bound), (3, 4));
        // Each solution is offered before its probe merges, so each cutoff
        // is the cost of an incumbent.
        rounds.merge(vec![closed(first, 3, 2, Some(3)), closed(second, 3, 2, None)]);

        assert!(
            rounds.next_round().is_none(),
            "the incumbent prunes the region of bound 5"
        );
    });
    assert_eq!(solved.report.outcome.status(), Status::Optimal);
    assert_eq!(solved.report.outcome.solution().unwrap().cost(), 3);
    assert_eq!(solved.report.statistics.nodes, 5);
    assert_eq!(seen, [Seen::Bound(3), Seen::Solution(3)]);
}
