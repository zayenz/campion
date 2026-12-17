//! Carlier's branch and bound for 1|rj,qj|Cmax over plain slices of heads,
//! processing times and tails.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::mem;
use std::time::Instant;

use campion_core::{Limits, Statistics};

use super::JpsWorkspace;
use crate::model::JobId;

/// The buffers, the search state and the result of Carlier's branch and
/// bound on one machine.
///
/// [`solve`](Self::solve) replaces the result, and the read methods return
/// the last solve's result. After a refused solve the workspace holds the
/// result of no jobs.
#[derive(Debug, Clone, Default)]
pub struct CarlierWorkspace {
    node: NodeData,
    /// The nodes still to evaluate, the next one on top.
    pending: Vec<PendingNode>,
    preemptive: JpsWorkspace,
    schrage: SchrageSchedule,
    best: Incumbent,
    statistics: Statistics,
}

impl CarlierWorkspace {
    /// Creates an empty workspace, which holds the result of no jobs.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds a schedule of least makespan max (S_j + p_j + q_j) for the jobs
    /// whose heads r_j, processing times p_j and tails q_j the slices give, one
    /// entry per job, in job order. Each job starts at its head or later, and
    /// the machine runs one job at a time without preemption. A zero-duration
    /// job starts at its head, even during another job.
    ///
    /// This is 1|rj,qj|Cmax. A tail is the time a job needs after it
    /// completes, so the tails q_j = −d_j turn the makespan into the maximum
    /// lateness max (C_j − d_j) of 1|rj|Lmax. Times may be negative.
    ///
    /// The search follows Carlier (1982). At each node, Jackson's preemptive
    /// schedule of the node's jobs, computed by [`JpsWorkspace`], bounds the
    /// makespan from below, and Schrage's schedule gives a schedule: whenever
    /// the machine is free, it starts the released job of largest tail, the
    /// lowest id among equal tails, and if no job is released it waits for the
    /// next one. If Schrage's schedule is not optimal for the node, its
    /// critical block holds a job c whose tail is below that of the job p
    /// that attains the makespan, and the set J of the jobs after c up to p.
    /// Every better schedule runs c before all of J or after all of J, so the
    /// node has two children: one raises the head of c to
    /// min r(J) + p(J), the other the tail of c to p(J) + min q(J). The search
    /// goes depth first, into the child of lower bound first, and the child
    /// that puts c after J among equal bounds. Results depend on the slices
    /// and the limits alone, apart from where a time limit stops.
    ///
    /// Each evaluated node counts as one node in the statistics, and the root,
    /// with Schrage's schedule of the slices, is always evaluated. When
    /// `limits` stop the search before every node is closed, the result keeps
    /// the best schedule found and a lower bound below its makespan, and
    /// [`is_optimal`](Self::is_optimal) is false.
    ///
    /// Returns a [`CarlierError`] if the slices differ in length, a processing
    /// time is negative, or 4·(max |r_j| + max |q_j| + Σ p_j) is above
    /// `i64::MAX`, which keeps every head, tail and makespan of the search in
    /// range.
    pub fn solve(
        &mut self,
        heads: &[i64],
        processing_times: &[i64],
        tails: &[i64],
        limits: Limits,
    ) -> Result<(), CarlierError> {
        let start = Instant::now();
        self.clear();
        let jobs = Jobs::checked(heads, processing_times, tails)?;
        if heads.is_empty() {
            return Ok(());
        }
        self.node.reset(heads, tails);
        // The root inherits no bound.
        self.evaluate(&jobs, i64::MIN);
        self.search(&jobs, limits, start);
        self.statistics.elapsed = start.elapsed();
        Ok(())
    }

    /// Returns the jobs of the best schedule found, in the order the machine
    /// runs them. It is empty without jobs.
    pub fn sequence(&self) -> &[JobId] {
        &self.best.sequence
    }

    /// Returns the start S_j of each job in the best schedule found, in job
    /// order. Each start is at the job's head or later.
    pub fn starts(&self) -> &[i64] {
        &self.best.starts
    }

    /// Returns the makespan max (S_j + p_j + q_j) of the best schedule found,
    /// with the slices' heads and tails, or `None` without jobs.
    pub fn makespan(&self) -> Option<i64> {
        self.best.makespan
    }

    /// Returns a lower bound on the least makespan of any schedule, or `None`
    /// without jobs. It equals the [`makespan`](Self::makespan) when the
    /// schedule is optimal and is below it otherwise.
    pub fn lower_bound(&self) -> Option<i64> {
        // Every better schedule lies below a pending node, and no schedule
        // there beats the node's bound.
        let pending_bound = self.pending.iter().map(|node| node.bound).min();
        match (self.best.makespan, pending_bound) {
            (Some(makespan), Some(bound)) => Some(makespan.min(bound)),
            (makespan, _) => makespan,
        }
    }

    /// Returns whether the search closed every node, which proves the best
    /// schedule optimal.
    pub fn is_optimal(&self) -> bool {
        self.pending.is_empty()
    }

    /// Returns the nodes the last solve evaluated and the time it took.
    pub fn statistics(&self) -> Statistics {
        self.statistics.clone()
    }

    fn clear(&mut self) {
        self.pending.clear();
        self.best.clear();
        self.statistics = Statistics::default();
    }

    /// Evaluates pending nodes depth first until none is left or `limits`
    /// are reached, when the node that would be next stays pending. A node
    /// whose bound reaches the best makespan is dropped without counting as a
    /// node, so a stop leaves a pending bound below the best makespan.
    fn search(&mut self, jobs: &Jobs<'_>, limits: Limits, start: Instant) {
        while let Some(node) = self.pending.pop() {
            if self.is_pruned(node.bound) {
                continue;
            }
            self.statistics.elapsed = start.elapsed();
            if limits.is_reached_by(&self.statistics) {
                self.pending.push(node);
                return;
            }
            self.node.undo_to(node.depth);
            self.node.apply(node.change);
            self.evaluate(jobs, node.bound);
        }
    }

    /// Bounds the current node, offers its Schrage schedule as the best one
    /// and, unless that closes the node, pushes its two children.
    /// `inherited_bound` is a lower bound on every schedule below the node.
    fn evaluate(&mut self, jobs: &Jobs<'_>, inherited_bound: i64) {
        self.statistics.nodes += 1;
        let bound = inherited_bound.max(self.preemptive_bound(jobs.processing_times));
        if self.is_pruned(bound) {
            return;
        }
        self.schrage.schedule(&self.node, jobs.processing_times);
        self.best.offer(&self.schrage, jobs);
        if self.is_pruned(bound) {
            return;
        }
        if let Some(branching) = self.schrage.critical_branching(&self.node, jobs.processing_times) {
            self.branch(branching, bound, jobs.processing_times);
        }
    }

    /// Returns the makespan of Jackson's preemptive schedule of the current
    /// node, a lower bound on every schedule below it.
    fn preemptive_bound(&mut self, processing_times: &[i64]) -> i64 {
        self.preemptive
            .solve(&self.node.heads, processing_times, &self.node.due_dates)
            .expect("the range check keeps every head, tail and lateness of a node within i64");
        self.preemptive.max_lateness().expect("the node has jobs")
    }

    /// Pushes the two children of the current node, which put the critical
    /// job after and before the critical set, so that the one of lower bound
    /// is evaluated first. A child whose bound reaches the best makespan is
    /// not pushed.
    fn branch(&mut self, branching: Branching, bound: i64, processing_times: &[i64]) {
        let Branching { job, set } = branching;
        let (head, processing_time, tail) = (self.node.heads[job], processing_times[job], self.node.tails[job]);
        let depth = self.node.depth();
        let bound = bound.max(set.bound());

        // The single job's bound keeps every head and tail of a pushed node
        // below the root's makespan, which the range check relies on.
        let later_head = head.max(set.min_head + set.work);
        let after = PendingNode {
            depth,
            change: Change::Head { job, value: later_head },
            bound: bound
                .max(set.including(later_head, processing_time, tail).bound())
                .max(later_head + processing_time + tail),
        };
        let later_tail = tail.max(set.work + set.min_tail);
        let before = PendingNode {
            depth,
            change: Change::Tail { job, value: later_tail },
            bound: bound
                .max(set.including(head, processing_time, later_tail).bound())
                .max(head + processing_time + later_tail),
        };

        let (deferred, next) = if after.bound <= before.bound {
            (before, after)
        } else {
            (after, before)
        };
        for child in [deferred, next] {
            if !self.is_pruned(child.bound) {
                self.pending.push(child);
            }
        }
    }

    /// Returns whether no schedule below a node of this bound beats the best
    /// one.
    fn is_pruned(&self, bound: i64) -> bool {
        self.best.makespan.is_some_and(|makespan| bound >= makespan)
    }
}

/// The caller's slices, checked as [`CarlierWorkspace::solve`] describes.
struct Jobs<'a> {
    processing_times: &'a [i64],
    /// The caller's tails, which score a schedule, unlike the node's.
    tails: &'a [i64],
}

impl<'a> Jobs<'a> {
    fn checked(heads: &[i64], processing_times: &'a [i64], tails: &'a [i64]) -> Result<Self, CarlierError> {
        let job_count = heads.len();
        if processing_times.len() != job_count || tails.len() != job_count {
            return Err(CarlierError::LengthMismatch {
                heads: job_count,
                processing_times: processing_times.len(),
                tails: tails.len(),
            });
        }
        if let Some(job) = processing_times.iter().position(|&time| time < 0) {
            return Err(CarlierError::NegativeProcessingTime {
                job: JobId::new(job),
                processing_time: processing_times[job],
            });
        }
        // A pushed node keeps r'_j + p_j + q'_j below the root's makespan, at
        // most max r + Σp + max q, so with M = max |r| + max |q| and P = Σp its
        // heads and tails lie within [−M, 2M + P]. Raised heads and tails, the
        // times of Schrage's and Jackson's schedules, the latenesses of the
        // latter and every bound then stay within 4M + 4P.
        let largest = |values: &[i64]| values.iter().map(|value| value.unsigned_abs()).max().unwrap_or(0);
        let work: i128 = processing_times.iter().map(|&time| i128::from(time)).sum();
        let extent = i128::from(largest(heads)) + i128::from(largest(tails)) + work;
        if 4 * extent > i128::from(i64::MAX) {
            return Err(CarlierError::TimeRange);
        }
        Ok(Self {
            processing_times,
            tails,
        })
    }
}

/// The heads and tails of the current node: the caller's, raised by the
/// changes on the path from the root, which the trail records.
#[derive(Debug, Clone, Default)]
struct NodeData {
    heads: Vec<i64>,
    tails: Vec<i64>,
    /// The negated tails, which Jackson's preemptive schedule takes as due
    /// dates. They always match `tails`.
    due_dates: Vec<i64>,
    /// The value each change on the path replaced, the latest last.
    trail: Vec<Change>,
}

impl NodeData {
    /// Makes the caller's heads and tails the root's.
    fn reset(&mut self, heads: &[i64], tails: &[i64]) {
        self.heads.clear();
        self.heads.extend_from_slice(heads);
        self.tails.clear();
        self.tails.extend_from_slice(tails);
        self.due_dates.clear();
        self.due_dates.extend(tails.iter().map(|&tail| -tail));
        self.trail.clear();
    }

    /// Returns the number of changes on the path from the root.
    fn depth(&self) -> usize {
        self.trail.len()
    }

    /// Makes `change` and records the value it replaces.
    fn apply(&mut self, change: Change) {
        let previous = self.set(change);
        self.trail.push(previous);
    }

    /// Undoes the latest changes until `depth` are left.
    fn undo_to(&mut self, depth: usize) {
        while self.trail.len() > depth {
            let previous = self.trail.pop().expect("the trail is longer than depth");
            self.set(previous);
        }
    }

    /// Makes `change` and returns the change that restores the value it
    /// replaced.
    fn set(&mut self, change: Change) -> Change {
        match change {
            Change::Head { job, value } => {
                let previous = mem::replace(&mut self.heads[job], value);
                Change::Head { job, value: previous }
            }
            Change::Tail { job, value } => {
                let previous = mem::replace(&mut self.tails[job], value);
                self.due_dates[job] = -value;
                Change::Tail { job, value: previous }
            }
        }
    }
}

/// A new head or tail for one job.
#[derive(Debug, Clone, Copy)]
enum Change {
    Head { job: usize, value: i64 },
    Tail { job: usize, value: i64 },
}

/// A node waiting for evaluation: the child that makes `change` to the node
/// whose path from the root holds `depth` changes.
#[derive(Debug, Clone, Copy)]
struct PendingNode {
    depth: usize,
    change: Change,
    /// A lower bound on every schedule below the node.
    bound: i64,
}

/// The critical job c and set J of a node, on which it branches.
#[derive(Debug, Clone, Copy)]
struct Branching {
    job: usize,
    set: JobSet,
}

/// What the bound of a set of jobs needs from it.
#[derive(Debug, Clone, Copy)]
struct JobSet {
    min_head: i64,
    work: i64,
    min_tail: i64,
}

impl JobSet {
    /// Returns min r + Σp + min q, which no schedule of the set beats.
    fn bound(self) -> i64 {
        self.min_head + self.work + self.min_tail
    }

    /// Returns the set with one more job.
    fn including(self, head: i64, processing_time: i64, tail: i64) -> Self {
        Self {
            min_head: self.min_head.min(head),
            work: self.work + processing_time,
            min_tail: self.min_tail.min(tail),
        }
    }
}

/// Schrage's schedule of the current node and its buffers.
#[derive(Debug, Clone, Default)]
struct SchrageSchedule {
    /// Every job, by head, ties broken by job id.
    release_order: Vec<usize>,
    /// The released jobs not yet started, the largest tail on top, ties
    /// broken by job id.
    ready: BinaryHeap<(i64, Reverse<usize>)>,
    /// The jobs in the order the machine runs them.
    sequence: Vec<usize>,
    /// The start of each job, in job order.
    starts: Vec<i64>,
}

impl SchrageSchedule {
    /// Schedules the node's jobs as [`CarlierWorkspace::solve`] describes.
    fn schedule(&mut self, node: &NodeData, processing_times: &[i64]) {
        let job_count = node.heads.len();
        self.release_order.clear();
        // Empty intervals contribute to the objective but cannot block a job
        // or belong to a critical block.
        self.release_order
            .extend((0..job_count).filter(|&job| processing_times[job] > 0));
        self.release_order.sort_unstable_by_key(|&job| (node.heads[job], job));
        self.ready.clear();
        self.ready.reserve(job_count);
        self.sequence.clear();
        self.starts.clear();
        self.starts.extend_from_slice(&node.heads);

        let mut released = 0;
        let mut time = i64::MIN;
        loop {
            while let Some(&job) = self.release_order.get(released)
                && node.heads[job] <= time
            {
                self.ready.push((node.tails[job], Reverse(job)));
                released += 1;
            }
            let Some((_, Reverse(job))) = self.ready.pop() else {
                match self.release_order.get(released) {
                    Some(&job) => {
                        time = node.heads[job];
                        continue;
                    }
                    None => break,
                }
            };
            self.starts[job] = time;
            self.sequence.push(job);
            time += processing_times[job];
        }
    }

    /// Returns the critical job and set of the schedule under the node's
    /// tails, or `None` if the schedule is optimal for the node.
    ///
    /// The job p is the last in the sequence whose S_p + p_p + q'_p is the
    /// makespan, and its block the jobs that run without idle time up to it.
    /// The critical job c is the last job of the block before p whose tail is
    /// below that of p, and the critical set J the jobs after c up to p.
    /// Without such a job, the block's bound min r + Σp + min q is the
    /// makespan, so no schedule of the node does better.
    fn critical_branching(&self, node: &NodeData, processing_times: &[i64]) -> Option<Branching> {
        let completion = |job: usize| self.starts[job] + processing_times[job];
        let critical_end = |job: usize| completion(job) + node.tails[job];
        let makespan = self.sequence.iter().map(|&job| critical_end(job)).max()?;
        let last = self
            .sequence
            .iter()
            .rposition(|&job| critical_end(job) == makespan)
            .expect("some job attains the makespan");
        let mut first = last;
        while first > 0 && completion(self.sequence[first - 1]) == self.starts[self.sequence[first]] {
            first -= 1;
        }
        let last_tail = node.tails[self.sequence[last]];
        let critical = (first..last)
            .rev()
            .find(|&position| node.tails[self.sequence[position]] < last_tail)?;
        let set = &self.sequence[critical + 1..=last];
        Some(Branching {
            job: self.sequence[critical],
            set: JobSet {
                min_head: set.iter().map(|&job| node.heads[job]).min().expect("the set holds p"),
                work: set.iter().map(|&job| processing_times[job]).sum(),
                min_tail: set.iter().map(|&job| node.tails[job]).min().expect("the set holds p"),
            },
        })
    }
}

/// The best schedule found so far, with the caller's tails.
#[derive(Debug, Clone, Default)]
struct Incumbent {
    sequence: Vec<JobId>,
    starts: Vec<i64>,
    makespan: Option<i64>,
}

impl Incumbent {
    fn clear(&mut self) {
        self.sequence.clear();
        self.starts.clear();
        self.makespan = None;
    }

    /// Keeps `schedule` if its makespan with the caller's tails is below the
    /// best one. Its starts respect the caller's heads, since a node's heads
    /// are never lower.
    fn offer(&mut self, schedule: &SchrageSchedule, jobs: &Jobs<'_>) {
        let makespan = (0..schedule.starts.len())
            .map(|job| schedule.starts[job] + jobs.processing_times[job] + jobs.tails[job])
            .max()
            .expect("the node has jobs");
        if self.makespan.is_some_and(|best| best <= makespan) {
            return;
        }
        self.makespan = Some(makespan);
        self.sequence.clear();
        self.sequence
            .extend(schedule.sequence.iter().map(|&job| JobId::new(job)));
        if self.sequence.len() != schedule.starts.len() {
            self.sequence.extend(
                (0..schedule.starts.len())
                    .filter(|&job| jobs.processing_times[job] == 0)
                    .map(JobId::new),
            );
            self.sequence
                .sort_unstable_by_key(|job| (schedule.starts[job.index()], job.index()));
        }
        self.starts.clear();
        self.starts.extend_from_slice(&schedule.starts);
    }
}

/// The reason [`CarlierWorkspace::solve`] refused its jobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarlierError {
    /// The slices do not have one entry per job each.
    LengthMismatch {
        heads: usize,
        processing_times: usize,
        tails: usize,
    },
    /// A job has a negative processing time.
    NegativeProcessingTime { job: JobId, processing_time: i64 },
    /// 4·(max |r_j| + max |q_j| + Σ p_j) is above `i64::MAX`, so the search's
    /// heads, tails or makespans could leave the `i64` range.
    TimeRange,
}

impl Display for CarlierError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LengthMismatch {
                heads,
                processing_times,
                tails,
            } => write!(
                formatter,
                "the jobs have {heads} heads, {processing_times} processing times and {tails} tails"
            ),
            Self::NegativeProcessingTime { job, processing_time } => write!(
                formatter,
                "job {} has the negative processing time {processing_time}",
                job.index()
            ),
            Self::TimeRange => write!(
                formatter,
                "the heads, tails and total processing time are too large for the search to stay in range"
            ),
        }
    }
}

impl Error for CarlierError {}
