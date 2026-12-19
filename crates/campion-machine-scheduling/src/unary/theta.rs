//! Vilím's Θ-tree and Θ-Λ tree over slices of earliest starts and processing
//! times, and the overload check that sweeps a Θ-tree.
//!
//! The trees follow Vilím (2004, 2008) and Gecode's task trees
//! (`int/task/tree.hpp`). Each is a complete binary tree stored in an array:
//! the root is node 1, node i has the children 2i and 2i + 1, and the leaves
//! hold the jobs by earliest start, ties broken by job id, followed by absent
//! padding up to a power of two.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::JobId;

/// The array index of the root of a tree.
const ROOT: usize = 1;

/// A tree over the jobs of one machine that maintains the envelope of a set Θ
/// of them.
///
/// The envelope ECT(Θ) is the largest est(Ω) + p(Ω) over the non-empty
/// subsets Ω of Θ, where est(Ω) is the earliest start of a job in Ω and p(Ω)
/// the sum of their processing times. No schedule of Θ on one machine
/// completes before it.
///
/// [`rebuild`](Self::rebuild) loads the jobs with Θ empty, and
/// [`insert`](Self::insert) and [`remove`](Self::remove) move one job in or
/// out of Θ in O(log n) time for n jobs. Once the buffers have grown to the
/// number of jobs, none of these calls allocates. After a refused rebuild the
/// tree holds no jobs.
#[derive(Debug, Clone, Default)]
pub struct ThetaTree {
    /// The jobs in leaf order: by earliest start, ties broken by job id.
    leaves: Vec<Leaf>,
    /// The leaf position of each job, in job order.
    leaf_of_job: Vec<usize>,
    /// The nodes from index 1 on, the leaves in the second half. It is empty
    /// without jobs.
    nodes: Vec<ThetaNode>,
}

impl ThetaTree {
    /// Creates an empty tree, which holds no jobs.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the jobs whose earliest starts and processing times the slices
    /// give, one entry per job, in job order, and empties Θ. It takes
    /// O(n log n) time for n jobs.
    ///
    /// Times may be negative, and a job of zero processing time is allowed.
    ///
    /// Returns a [`ThetaTreeError`] if the slices differ in length, a
    /// processing time is negative, or max(0, max est) + Σ p is not an `i64`.
    pub fn rebuild(&mut self, earliest_starts: &[i64], processing_times: &[i64]) -> Result<(), ThetaTreeError> {
        if let Err(error) = check_jobs(earliest_starts, processing_times) {
            self.load(&[], &[]);
            return Err(error);
        }
        self.load(earliest_starts, processing_times);
        Ok(())
    }

    /// Puts `job` in Θ, whether or not it was there.
    ///
    /// # Panics
    ///
    /// Panics if `job` is not one of the jobs of the last rebuild.
    pub fn insert(&mut self, job: JobId) {
        self.place(job, Membership::Theta);
    }

    /// Takes `job` out of Θ, whether or not it was there.
    ///
    /// # Panics
    ///
    /// Panics if `job` is not one of the jobs of the last rebuild.
    pub fn remove(&mut self, job: JobId) {
        self.place(job, Membership::Absent);
    }

    /// Returns the envelope ECT(Θ), or `None` when Θ is empty.
    pub fn envelope(&self) -> Option<i64> {
        self.nodes.get(ROOT).and_then(|node| node.envelope)
    }

    /// Replaces the contents of `jobs` with a set Ω ⊆ Θ whose
    /// est(Ω) + p(Ω) equals the [`envelope`](Self::envelope), in leaf order:
    /// by earliest start, ties broken by job id. The set is empty when Θ is.
    ///
    /// Where several sets attain the envelope, the tree prefers at each node
    /// the set that lies in its later half. Reading k jobs takes
    /// O(k log(n/k)) time and allocates only if `jobs` must grow.
    pub fn envelope_jobs(&self, jobs: &mut Vec<JobId>) {
        jobs.clear();
        self.push_envelope_jobs(ROOT, jobs);
    }

    /// Makes the tree hold the jobs of the slices, which must be checked, with
    /// every job absent.
    fn load(&mut self, earliest_starts: &[i64], processing_times: &[i64]) {
        self.leaves.clear();
        self.leaves
            .extend(earliest_starts.iter().zip(processing_times).enumerate().map(
                |(job, (&earliest_start, &processing_time))| Leaf {
                    job,
                    earliest_start,
                    processing_time,
                },
            ));
        self.leaves.sort_unstable_by_key(|leaf| (leaf.earliest_start, leaf.job));
        self.leaf_of_job.clear();
        self.leaf_of_job.resize(self.leaves.len(), 0);
        for (position, leaf) in self.leaves.iter().enumerate() {
            self.leaf_of_job[leaf.job] = position;
        }
        let node_count = match self.leaves.len() {
            0 => 0,
            job_count => 2 * job_count.next_power_of_two(),
        };
        self.nodes.clear();
        self.nodes.resize(node_count, ThetaNode::ABSENT);
    }

    /// Sets the leaf of `job` for `membership`, where Λ counts as absent, and
    /// updates its ancestors. Returns the leaf's node index.
    fn place(&mut self, job: JobId, membership: Membership) -> usize {
        let position = self.leaf_of_job[job.index()];
        let node = self.first_leaf() + position;
        self.nodes[node] = match membership {
            Membership::Theta => ThetaNode::leaf(&self.leaves[position]),
            Membership::Lambda | Membership::Absent => ThetaNode::ABSENT,
        };
        let mut parent = node / 2;
        while parent >= ROOT {
            self.nodes[parent] = ThetaNode::combine(self.nodes[2 * parent], self.nodes[2 * parent + 1]);
            parent /= 2;
        }
        node
    }

    /// Pushes, in leaf order, the jobs of a set below `node` that attains its
    /// envelope.
    fn push_envelope_jobs(&self, node: usize, jobs: &mut Vec<JobId>) {
        let Some(theta_node) = self.nodes.get(node) else {
            return;
        };
        // A leaf is its own set, and a node without a job of Θ has none.
        if theta_node.envelope.is_none() || self.is_leaf(node) {
            self.push_jobs(node, jobs);
            return;
        }
        match theta_node.envelope_case {
            EnvelopeCase::Right => self.push_envelope_jobs(2 * node + 1, jobs),
            EnvelopeCase::LeftThenRight => {
                self.push_envelope_jobs(2 * node, jobs);
                self.push_jobs(2 * node + 1, jobs);
            }
        }
    }

    /// Pushes, in leaf order, every job of Θ below `node`. It visits only
    /// subtrees that hold a job of Θ, which a node's envelope shows.
    fn push_jobs(&self, node: usize, jobs: &mut Vec<JobId>) {
        if self.nodes[node].envelope.is_none() {
            return;
        }
        if self.is_leaf(node) {
            jobs.push(self.job_at(node));
            return;
        }
        self.push_jobs(2 * node, jobs);
        self.push_jobs(2 * node + 1, jobs);
    }

    fn first_leaf(&self) -> usize {
        self.nodes.len() / 2
    }

    fn is_leaf(&self, node: usize) -> bool {
        node >= self.first_leaf()
    }

    /// Returns the job at the leaf `node`, which must not be padding.
    fn job_at(&self, node: usize) -> JobId {
        JobId::new(self.leaves[node - self.first_leaf()].job)
    }
}

/// A [`ThetaTree`] in which each job is in Θ, in a second set Λ, or absent,
/// that maintains the envelope of Θ and the largest envelope of Θ with one job
/// of Λ added.
///
/// The envelope ECT(Θ, Λ) is the largest ECT(Θ ∪ {λ}) over the jobs λ of Λ,
/// and ECT(Θ) when Λ is empty. A constraint solver uses it to find a job of Λ
/// that cannot run within the window of Θ.
///
/// [`rebuild`](Self::rebuild) loads the jobs with Θ and Λ empty, and
/// [`insert`](Self::insert), [`insert_lambda`](Self::insert_lambda) and
/// [`remove`](Self::remove) move one job in O(log n) time for n jobs. Once the
/// buffers have grown to the number of jobs, none of these calls allocates.
/// After a refused rebuild the tree holds no jobs.
#[derive(Debug, Clone, Default)]
pub struct ThetaLambdaTree {
    theta: ThetaTree,
    /// The values of each node with one job of Λ added, at the same indices
    /// as the nodes of `theta`.
    gray: Vec<GrayNode>,
}

impl ThetaLambdaTree {
    /// Creates an empty tree, which holds no jobs.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the jobs and empties Θ and Λ, as [`ThetaTree::rebuild`] does,
    /// with the same errors.
    pub fn rebuild(&mut self, earliest_starts: &[i64], processing_times: &[i64]) -> Result<(), ThetaTreeError> {
        let result = self.theta.rebuild(earliest_starts, processing_times);
        self.gray.clear();
        self.gray.resize(self.theta.nodes.len(), GrayNode::ABSENT);
        result
    }

    /// Puts `job` in Θ, from Λ or absent.
    ///
    /// # Panics
    ///
    /// Panics if `job` is not one of the jobs of the last rebuild.
    pub fn insert(&mut self, job: JobId) {
        self.place(job, Membership::Theta);
    }

    /// Puts `job` in Λ, from Θ or absent.
    ///
    /// # Panics
    ///
    /// Panics if `job` is not one of the jobs of the last rebuild.
    pub fn insert_lambda(&mut self, job: JobId) {
        self.place(job, Membership::Lambda);
    }

    /// Takes `job` out of Θ and Λ.
    ///
    /// # Panics
    ///
    /// Panics if `job` is not one of the jobs of the last rebuild.
    pub fn remove(&mut self, job: JobId) {
        self.place(job, Membership::Absent);
    }

    /// Returns the envelope ECT(Θ), or `None` when Θ is empty.
    pub fn envelope(&self) -> Option<i64> {
        self.theta.envelope()
    }

    /// Replaces the contents of `jobs` with a set Ω ⊆ Θ that attains
    /// ECT(Θ), as [`ThetaTree::envelope_jobs`] does.
    pub fn envelope_jobs(&self, jobs: &mut Vec<JobId>) {
        self.theta.envelope_jobs(jobs);
    }

    /// Returns the envelope ECT(Θ, Λ), or `None` when Θ and Λ are empty. It
    /// is at least [`envelope`](Self::envelope).
    pub fn envelope_with_lambda(&self) -> Option<i64> {
        self.gray.get(ROOT).and_then(|node| node.envelope)
    }

    /// Returns the job λ of Λ for which ECT(Θ ∪ {λ}) equals ECT(Θ, Λ), or
    /// `None` when no job of Λ raises the envelope above ECT(Θ). It takes
    /// O(log n) time.
    pub fn responsible_lambda(&self) -> Option<JobId> {
        if !self.lambda_raises_envelope() {
            return None;
        }
        let mut node = ROOT;
        while !self.theta.is_leaf(node) {
            node = match self.gray[node].envelope_case {
                GrayEnvelopeCase::Right => 2 * node + 1,
                GrayEnvelopeCase::LeftThenGrayRight => return Some(self.lambda_below(2 * node + 1)),
                GrayEnvelopeCase::GrayLeftThenRight => 2 * node,
            };
        }
        // A set that attains ECT(Θ, Λ) above ECT(Θ) holds a job of Λ, so this
        // leaf is that job.
        Some(self.theta.job_at(node))
    }

    /// Replaces the contents of `jobs` with a set Ω ⊆ Θ, in leaf order, such
    /// that Ω ∪ {λ} attains ECT(Θ, Λ), where λ is the
    /// [`responsible_lambda`](Self::responsible_lambda). Without a responsible
    /// job, Ω is the set that [`envelope_jobs`](Self::envelope_jobs) reports.
    /// Reading k jobs takes O(k log(n/k)) time and allocates only if `jobs`
    /// must grow.
    pub fn envelope_with_lambda_jobs(&self, jobs: &mut Vec<JobId>) {
        if !self.lambda_raises_envelope() {
            self.theta.envelope_jobs(jobs);
            return;
        }
        jobs.clear();
        self.push_gray_envelope_jobs(ROOT, jobs);
    }

    /// Moves `job` to `membership` and updates the values of its ancestors.
    fn place(&mut self, job: JobId, membership: Membership) {
        let node = self.theta.place(job, membership);
        let leaf = &self.theta.leaves[node - self.theta.first_leaf()];
        self.gray[node] = match membership {
            Membership::Theta | Membership::Lambda => GrayNode::leaf(leaf),
            Membership::Absent => GrayNode::ABSENT,
        };
        let mut parent = node / 2;
        while parent >= ROOT {
            let (left, right) = (2 * parent, 2 * parent + 1);
            self.gray[parent] = GrayNode::combine(
                [self.theta.nodes[left], self.theta.nodes[right]],
                [self.gray[left], self.gray[right]],
            );
            parent /= 2;
        }
    }

    fn lambda_raises_envelope(&self) -> bool {
        self.envelope_with_lambda() > self.envelope()
    }

    /// Returns the job of Λ that the gray duration below `node` adds, by
    /// following the side that holds it down to a leaf.
    fn lambda_below(&self, mut node: usize) -> JobId {
        while !self.theta.is_leaf(node) {
            node = match self.gray[node].lambda_side {
                Side::Left => 2 * node,
                Side::Right => 2 * node + 1,
            };
        }
        self.theta.job_at(node)
    }

    /// Pushes, in leaf order, the jobs of Θ in a set below `node` that, with
    /// at most one job of Λ, attains its gray envelope.
    fn push_gray_envelope_jobs(&self, node: usize, jobs: &mut Vec<JobId>) {
        if self.theta.is_leaf(node) {
            self.theta.push_jobs(node, jobs);
            return;
        }
        let (left, right) = (2 * node, 2 * node + 1);
        match self.gray[node].envelope_case {
            GrayEnvelopeCase::Right => self.push_gray_envelope_jobs(right, jobs),
            GrayEnvelopeCase::LeftThenGrayRight => {
                self.theta.push_envelope_jobs(left, jobs);
                self.theta.push_jobs(right, jobs);
            }
            GrayEnvelopeCase::GrayLeftThenRight => {
                self.push_gray_envelope_jobs(left, jobs);
                self.theta.push_jobs(right, jobs);
            }
        }
    }
}

/// The buffers and the result of the overload check of one machine.
///
/// [`check`](Self::check) replaces the result, and
/// [`witness`](Self::witness) returns the last check's result. Once the
/// buffers have grown to the number of jobs, another check of no more jobs
/// allocates nothing. After a refused check the witness is empty.
#[derive(Debug, Clone, Default)]
pub struct OverloadWorkspace {
    tree: ThetaTree,
    /// Every job, by latest completion, ties broken by job id.
    by_latest_completion: Vec<usize>,
    witness: Vec<JobId>,
}

impl OverloadWorkspace {
    /// Creates an empty workspace, whose witness is empty.
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks for a set Ω of the jobs that cannot run on one machine within
    /// their time windows because est(Ω) + p(Ω) > lct(Ω), where lct(Ω) is
    /// the latest completion of a job in Ω. The slices give the earliest
    /// starts, processing times and latest completions, one entry per job, in
    /// job order.
    ///
    /// The check inserts the jobs into a [`ThetaTree`] by latest completion,
    /// ties broken by job id, and stops at the first job j after which
    /// ECT(Θ) > lct_j. Every job of Θ completes by lct_j, so the set that
    /// attains ECT(Θ) is overloaded. If some set Ω is overloaded, so is the
    /// set of the jobs that come no later than the last job of Ω in that
    /// order, so the check finds an overload whenever one exists (Vilím
    /// 2004). It takes O(n log n) time for n jobs.
    ///
    /// Returns a [`ThetaTreeError`] if the slices differ in length, a
    /// processing time is negative, or max(0, max est) + Σ p is not an `i64`.
    pub fn check(
        &mut self,
        earliest_starts: &[i64],
        processing_times: &[i64],
        latest_completions: &[i64],
    ) -> Result<(), ThetaTreeError> {
        self.witness.clear();
        if latest_completions.len() != earliest_starts.len() {
            return Err(ThetaTreeError::LatestCompletionsLength {
                jobs: earliest_starts.len(),
                latest_completions: latest_completions.len(),
            });
        }
        self.tree.rebuild(earliest_starts, processing_times)?;
        self.by_latest_completion.clear();
        self.by_latest_completion.extend(0..latest_completions.len());
        self.by_latest_completion
            .sort_unstable_by_key(|&job| (latest_completions[job], job));
        for &job in &self.by_latest_completion {
            self.tree.insert(JobId::new(job));
            if self.tree.envelope() > Some(latest_completions[job]) {
                self.tree.envelope_jobs(&mut self.witness);
                break;
            }
        }
        Ok(())
    }

    /// Returns an overloaded set Ω, with est(Ω) + p(Ω) > lct(Ω), by earliest
    /// start, ties broken by job id. It is empty when no set is overloaded.
    pub fn witness(&self) -> &[JobId] {
        &self.witness
    }
}

/// Checks the slices as [`ThetaTree::rebuild`] describes.
///
/// Every duration in a tree is at most Σ p, and every envelope is
/// est(Ω) + p(Ω) for some set Ω, so it lies between min est and
/// max est + Σ p. The check keeps both ends in range, so the trees add
/// without overflow.
fn check_jobs(earliest_starts: &[i64], processing_times: &[i64]) -> Result<(), ThetaTreeError> {
    if processing_times.len() != earliest_starts.len() {
        return Err(ThetaTreeError::LengthMismatch {
            earliest_starts: earliest_starts.len(),
            processing_times: processing_times.len(),
        });
    }
    if let Some(job) = processing_times.iter().position(|&time| time < 0) {
        return Err(ThetaTreeError::NegativeProcessingTime {
            job: JobId::new(job),
            processing_time: processing_times[job],
        });
    }
    // Starting at 0 or above also bounds Σ p alone when every start is
    // negative.
    let latest_start = earliest_starts.iter().copied().max().unwrap_or(0).max(0);
    processing_times
        .iter()
        .try_fold(latest_start, |sum, &time| sum.checked_add(time))
        .ok_or(ThetaTreeError::TimeRange)?;
    Ok(())
}

/// The reason a tree or the overload check refused its jobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThetaTreeError {
    /// The earliest starts and processing times differ in length.
    LengthMismatch {
        earliest_starts: usize,
        processing_times: usize,
    },
    /// The overload check has a different number of latest completions than
    /// jobs.
    LatestCompletionsLength { jobs: usize, latest_completions: usize },
    /// A job has a negative processing time.
    NegativeProcessingTime { job: JobId, processing_time: i64 },
    /// max(0, max est) + Σ p is not an `i64`, so an envelope could leave the
    /// `i64` range.
    TimeRange,
}

impl Display for ThetaTreeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LengthMismatch {
                earliest_starts,
                processing_times,
            } => write!(
                formatter,
                "the jobs have {earliest_starts} earliest starts and {processing_times} processing times"
            ),
            Self::LatestCompletionsLength {
                jobs,
                latest_completions,
            } => write!(
                formatter,
                "the {jobs} jobs have {latest_completions} latest completions"
            ),
            Self::NegativeProcessingTime { job, processing_time } => write!(
                formatter,
                "job {} has the negative processing time {processing_time}",
                job.index()
            ),
            Self::TimeRange => write!(
                formatter,
                "the latest earliest start plus the total processing time is too large"
            ),
        }
    }
}

impl Error for ThetaTreeError {}

/// Where a job of a [`ThetaLambdaTree`] is. A [`ThetaTree`] treats Λ as
/// absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Membership {
    Theta,
    Lambda,
    Absent,
}

/// A job at a leaf.
#[derive(Debug, Clone, Copy)]
struct Leaf {
    job: usize,
    earliest_start: i64,
    processing_time: i64,
}

impl Leaf {
    /// est + p, which [`check_jobs`] keeps in range.
    fn completion(&self) -> i64 {
        self.earliest_start + self.processing_time
    }
}

/// The values of the jobs of Θ below a node.
#[derive(Debug, Clone, Copy)]
struct ThetaNode {
    /// P, the sum of their processing times.
    duration: i64,
    /// E, their envelope, or `None` without a job of Θ, which is below every
    /// envelope.
    envelope: Option<i64>,
    envelope_case: EnvelopeCase,
}

impl ThetaNode {
    const ABSENT: Self = Self {
        duration: 0,
        envelope: None,
        envelope_case: EnvelopeCase::Right,
    };

    fn leaf(leaf: &Leaf) -> Self {
        Self {
            duration: leaf.processing_time,
            envelope: Some(leaf.completion()),
            envelope_case: EnvelopeCase::Right,
        }
    }

    /// Combines the children as P = P_l + P_r and E = max(E_r, E_l + P_r).
    /// The left child's jobs start no later than the right child's, so a set
    /// that reaches into the left child also takes every job on the right.
    fn combine(left: Self, right: Self) -> Self {
        let through_left = left.envelope.map(|envelope| envelope + right.duration);
        let (envelope, envelope_case) = if right.envelope >= through_left {
            (right.envelope, EnvelopeCase::Right)
        } else {
            (through_left, EnvelopeCase::LeftThenRight)
        };
        Self {
            duration: left.duration + right.duration,
            envelope,
            envelope_case,
        }
    }
}

/// The term that attains a node's envelope E. Ties go to `Right`.
#[derive(Debug, Clone, Copy)]
enum EnvelopeCase {
    /// E_r: a set within the right child.
    Right,
    /// E_l + P_r: a set of the left child and every job of Θ on the right.
    LeftThenRight,
}

/// The values of the jobs of Θ below a node with at most one job of Λ below
/// it added.
#[derive(Debug, Clone, Copy)]
struct GrayNode {
    /// P̄, the largest sum of processing times.
    duration: i64,
    /// Ē, the largest envelope, or `None` without a job of Θ or Λ.
    envelope: Option<i64>,
    /// The child whose job of Λ P̄ adds.
    lambda_side: Side,
    envelope_case: GrayEnvelopeCase,
}

impl GrayNode {
    const ABSENT: Self = Self {
        duration: 0,
        envelope: None,
        lambda_side: Side::Left,
        envelope_case: GrayEnvelopeCase::Right,
    };

    /// The gray values of a leaf in Θ or Λ, which are those of the job alone.
    fn leaf(leaf: &Leaf) -> Self {
        Self {
            duration: leaf.processing_time,
            envelope: Some(leaf.completion()),
            ..Self::ABSENT
        }
    }

    /// Combines the children from their Θ values and gray values. The one
    /// job of Λ lies in either child, so P̄ = max(P̄_l + P_r, P_l + P̄_r) and
    /// Ē = max(Ē_r, E_l + P̄_r, Ē_l + P_r). Ties go to the left side for P̄
    /// and to the earlier term in this order for Ē.
    fn combine([left_theta, right_theta]: [ThetaNode; 2], [left, right]: [Self; 2]) -> Self {
        let lambda_left = left.duration + right_theta.duration;
        let lambda_right = left_theta.duration + right.duration;
        let (duration, lambda_side) = if lambda_left >= lambda_right {
            (lambda_left, Side::Left)
        } else {
            (lambda_right, Side::Right)
        };
        let terms = [
            (right.envelope, GrayEnvelopeCase::Right),
            (
                left_theta.envelope.map(|envelope| envelope + right.duration),
                GrayEnvelopeCase::LeftThenGrayRight,
            ),
            (
                left.envelope.map(|envelope| envelope + right_theta.duration),
                GrayEnvelopeCase::GrayLeftThenRight,
            ),
        ];
        let (envelope, envelope_case) = terms
            .into_iter()
            .reduce(|best, term| if term.0 > best.0 { term } else { best })
            .expect("there are three terms");
        Self {
            duration,
            envelope,
            lambda_side,
            envelope_case,
        }
    }
}

/// A child of a node.
#[derive(Debug, Clone, Copy)]
enum Side {
    Left,
    Right,
}

/// The term that attains a node's gray envelope Ē.
#[derive(Debug, Clone, Copy)]
enum GrayEnvelopeCase {
    /// Ē_r: a set within the right child.
    Right,
    /// E_l + P̄_r: a set of Θ in the left child, and every job of Θ on the
    /// right with at most one job of Λ there.
    LeftThenGrayRight,
    /// Ē_l + P_r: a set of the left child with at most one job of Λ there,
    /// and every job of Θ on the right.
    GrayLeftThenRight,
}
