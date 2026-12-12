//! Incremental all-pairs closure for small difference-constraint systems.

use super::{ConstraintError, DifferenceConstraint, EdgeId, Mark, NodeId};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// A failure to construct a [`DenseDifferenceConstraints`] workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenseError {
    /// Dense workspaces accept at most [`DenseDifferenceConstraints::MAX_NODES`] nodes.
    TooManyNodes { nodes: u32 },
    /// The weight limit violates the module's kW < `i64::MAX` range rule.
    Overflow,
}

impl Display for DenseError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyNodes { nodes } => write!(
                f,
                "{nodes} nodes exceed the dense limit of {}",
                DenseDifferenceConstraints::MAX_NODES
            ),
            Self::Overflow => super::Overflow.fmt(f),
        }
    }
}
impl Error for DenseError {}

/// One ordered pair whose shortest distance strictly decreased.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistanceChange {
    pub from: NodeId,
    pub to: NodeId,
    /// The new finite shortest distance.
    pub distance: i64,
}

/// The borrowed result of [`DenseDifferenceConstraints::add`]. Consuming it before
/// another mutable operation lets the workspace reuse its output buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenseAddition<'a> {
    /// Changed pairs in increasing (from, to) order, once per pair. Redundant
    /// constraints are accepted and have an empty change list.
    Accepted { changes: &'a [DistanceChange] },
    /// A walk of existing constraint ids from the new constraint's head to its tail.
    /// Adding the refused constraint closes a negative cycle; a negative self-loop
    /// gives an empty path. Interpret ids through [`DenseDifferenceConstraints::constraints`].
    Rejected { path: &'a [EdgeId] },
}

// Each version is both an immutable witness and a rollback entry. References
// always point to earlier entries, so reverse removal keeps restored roots valid.
#[derive(Debug, Clone)]
struct DistanceVersion {
    cell: usize,
    previous: Option<usize>,
    prefix: Option<usize>,
    suffix: Option<usize>,
    edge: EdgeId,
    distance: i64,
}

#[derive(Debug, Clone, Copy)]
enum PathStep {
    Version(usize),
    Edge(EdgeId),
}

/// A reversible all-pairs distance matrix for at most 512 nodes.
///
/// ```
/// use campion_path_search::difference_constraints::{
///     DenseDifferenceConstraints, DenseAddition, DifferenceConstraint, NodeId,
/// };
/// let (a, b) = (NodeId::new(0), NodeId::new(1));
/// let mut system = DenseDifferenceConstraints::new(2, 10)?;
/// let start = system.mark();
/// if let DenseAddition::Accepted { changes } = system.add(DifferenceConstraint {
///     from: a, to: b, weight: -3,
/// })? {
///     assert_eq!(changes[0].distance, -3);
/// }
/// assert_eq!(system.distance(a, b), Some(-3));
/// let now = system.mark();
/// assert!(system.bounded_path(a, b, -3, now).is_some());
/// system.rollback(start);
/// assert_eq!(system.distance(a, b), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// An addition u → v of weight w changes a cell only to d(i,u) + w + d(v,j).
/// It first selects sources for which d(i,u) + w < d(i,v) and targets for which
/// w + d(v,j) < d(u,j), then visits their product. Time is O(n + sources·targets),
/// plus output and witness expansion; storage is O(n² + constraints + distance
/// versions). Each strict decrease stores an immutable witness referring to the
/// old prefix, new edge and old suffix. A historical query follows older versions
/// of its cell until it reaches the requested constraint count, then expands that
/// witness. Its time is O(skipped versions + returned walk length). Rollback
/// restores cell roots and removes versions in reverse order, keeping surviving
/// witnesses valid.
///
/// Construction uses the module's range rule: k = next_power_of_two(4·max(n,1)),
/// kW < `i64::MAX`. Finite distances come from simple paths of at most n−1 edges;
/// an update candidate combines at most 2n−1 weights. Infinity operands are skipped,
/// never added. Closure arithmetic stays in i64. Historical queries compare a
/// stored distance directly with the bound, including arbitrary i64 extremes.
///
/// Once warm, operations allocate nothing while staying within retained constraint,
/// distance-version, changed-output, path and expansion-stack capacities.
/// Constraint count alone does not bound version or output peaks on other traces.
///
/// Marks belong to this workspace and its active history. After rollback, discard
/// later marks even if a future addition reuses their count. As with
/// [`super::DifferenceConstraints`], only a count beyond current history is detected.
#[derive(Debug, Clone)]
pub struct DenseDifferenceConstraints {
    nodes: usize,
    constraints: Vec<DifferenceConstraint>,
    // Row-major real-node distances; infinity is i64::MAX.
    distances: Vec<i64>,
    sources: Vec<(usize, i64)>,
    targets: Vec<(usize, i64)>,
    changes: Vec<DistanceChange>,
    roots: Vec<Option<usize>>,
    versions: Vec<DistanceVersion>,
    path: Vec<EdgeId>,
    stack: Vec<PathStep>,
    weight_limit: u64,
}

impl DenseDifferenceConstraints {
    /// Maximum supported node count, bounding the distance and root matrices to 512² cells each.
    pub const MAX_NODES: u32 = 512;

    /// Creates an empty system with zero diagonal and every other distance absent.
    /// Refuses excessive nodes or an unsafe weight limit with [`DenseError`].
    pub fn new(nodes: u32, weight_limit: u64) -> Result<Self, DenseError> {
        if nodes > Self::MAX_NODES {
            return Err(DenseError::TooManyNodes { nodes });
        }
        let k = (4 * u64::from(nodes.max(1))).next_power_of_two();
        if u128::from(k) * u128::from(weight_limit) >= i64::MAX as u128 {
            return Err(DenseError::Overflow);
        }
        let nodes = nodes as usize;
        let mut distances = vec![i64::MAX; nodes * nodes];
        for i in 0..nodes {
            distances[i * nodes + i] = 0;
        }
        Ok(Self {
            nodes,
            constraints: Vec::new(),
            distances,
            sources: Vec::with_capacity(nodes),
            targets: Vec::with_capacity(nodes),
            changes: Vec::new(),
            roots: vec![None; nodes * nodes],
            versions: Vec::new(),
            path: Vec::with_capacity(nodes),
            stack: Vec::with_capacity(nodes * 3),
            weight_limit,
        })
    }

    /// Adds a constraint, reporting strict distance decreases or a negative-cycle
    /// path. Rejection and invalid input preserve all logical state and marks.
    /// Returns [`ConstraintError`] for an unknown node or excessive weight.
    /// Panics if there are already 2³² constraints.
    pub fn add(&mut self, constraint: DifferenceConstraint) -> Result<DenseAddition<'_>, ConstraintError> {
        self.validate(constraint)?;
        let DifferenceConstraint { from, to, weight } = constraint;
        let reverse = self.distances[to.index() * self.nodes + from.index()];
        if reverse != i64::MAX && reverse + weight < 0 {
            let mark = self.mark();
            let found = self.find_path(to, from, i64::MAX, mark);
            assert!(found, "a finite reverse distance has a witness");
            return Ok(DenseAddition::Rejected { path: &self.path });
        }
        self.select_pairs(from.index(), to.index(), weight);
        let added = super::edge_id(self.constraints.len());
        self.constraints.push(constraint);
        self.changes.clear();
        for &(source, prefix) in &self.sources {
            for &(target, suffix) in &self.targets {
                let index = source * self.nodes + target;
                let candidate = prefix + weight + suffix;
                if candidate < self.distances[index] {
                    self.versions.push(DistanceVersion {
                        cell: index,
                        previous: self.roots[index],
                        // No distance into `from` or out of `to` can improve:
                        // that would require a negative cycle through the new edge.
                        // These roots therefore still describe the old prefix/suffix.
                        prefix: self.roots[source * self.nodes + from.index()],
                        suffix: self.roots[to.index() * self.nodes + target],
                        edge: added,
                        distance: candidate,
                    });
                    self.roots[index] = Some(self.versions.len() - 1);
                    self.distances[index] = candidate;
                    self.changes.push(DistanceChange {
                        from: NodeId::new(source as u32),
                        to: NodeId::new(target as u32),
                        distance: candidate,
                    });
                }
            }
        }
        Ok(DenseAddition::Accepted { changes: &self.changes })
    }

    /// Returns the shortest distance in constant time, or `None` if unreachable.
    /// Every diagonal distance is zero. Panics for an unknown node.
    pub fn distance(&self, source: NodeId, target: NodeId) -> Option<i64> {
        assert!(
            source.index() < self.nodes && target.index() < self.nodes,
            "unknown node"
        );
        let distance = self.distances[source.index() * self.nodes + target.index()];
        (distance != i64::MAX).then_some(distance)
    }

    /// Returns a count-based mark of the accepted constraints, redundant ones included.
    pub fn mark(&self) -> Mark {
        Mark(self.constraints.len())
    }

    /// Restores distances and constraints to `mark`, retaining all buffer capacities.
    /// Later marks become invalid. Panics for a mark beyond the current count.
    pub fn rollback(&mut self, mark: Mark) {
        self.assert_mark(mark);
        // A version's newest edge also dates the change on the rollback trail.
        while self.versions.last().is_some_and(|v| v.edge.index() >= mark.0) {
            let version = self.versions.pop().expect("the last version exists");
            self.roots[version.cell] = version.previous;
            // Diagonal cells never change. An absent previous version of a
            // changed cell therefore means the pair used to be unreachable.
            self.distances[version.cell] = version.previous.map_or(i64::MAX, |root| self.versions[root].distance);
        }
        self.constraints.truncate(mark.0);
    }

    /// Returns constraints indexed by [`EdgeId`], oldest first.
    pub fn constraints(&self) -> &[DifferenceConstraint] {
        &self.constraints
    }

    /// Returns a shortest walk using ids below `mark.constraint_count()` if its
    /// weight is at most `bound`, or `None`. The borrowed slice lasts until the next
    /// mutable operation. Ties are deterministic; a diagonal query returns an empty
    /// walk exactly when the bound is nonnegative.
    ///
    /// Resolves the cell at the marked prefix before expanding its witness. Panics for
    /// unknown nodes or a mark beyond the present constraint count.
    pub fn bounded_path(&mut self, source: NodeId, target: NodeId, bound: i64, mark: Mark) -> Option<&[EdgeId]> {
        self.assert_mark(mark);
        assert!(
            source.index() < self.nodes && target.index() < self.nodes,
            "unknown node"
        );
        let found = self.find_path(source, target, bound, mark);
        found.then_some(self.path.as_slice())
    }

    fn find_path(&mut self, source: NodeId, target: NodeId, bound: i64, mark: Mark) -> bool {
        self.path.clear();
        if source == target {
            return bound >= 0;
        }
        let mut root = self.roots[source.index() * self.nodes + target.index()];
        while let Some(index) = root {
            let witness = &self.versions[index];
            if witness.edge.index() < mark.0 {
                break;
            }
            root = witness.previous;
        }
        let Some(root) = root else {
            return false;
        };
        if self.versions[root].distance > bound {
            return false;
        }
        self.stack.clear();
        self.stack.push(PathStep::Version(root));
        while let Some(step) = self.stack.pop() {
            match step {
                PathStep::Edge(edge) => self.path.push(edge),
                PathStep::Version(index) => {
                    let witness = &self.versions[index];
                    if let Some(suffix) = witness.suffix {
                        self.stack.push(PathStep::Version(suffix));
                    }
                    self.stack.push(PathStep::Edge(witness.edge));
                    if let Some(prefix) = witness.prefix {
                        self.stack.push(PathStep::Version(prefix));
                    }
                }
            }
        }
        true
    }

    fn validate(&self, constraint: DifferenceConstraint) -> Result<(), ConstraintError> {
        for node in [constraint.from, constraint.to] {
            if node.index() >= self.nodes {
                return Err(ConstraintError::UnknownNode {
                    node,
                    nodes: self.nodes as u32,
                });
            }
        }
        if constraint.weight.unsigned_abs() > self.weight_limit {
            return Err(ConstraintError::Overflow {
                weight: constraint.weight,
                limit: self.weight_limit,
            });
        }
        Ok(())
    }

    fn assert_mark(&self, mark: Mark) {
        assert!(mark.0 <= self.constraints.len(), "mark {mark:?} has been rolled back");
    }

    // Snapshot the old column and row before changing any cell.
    fn select_pairs(&mut self, from: usize, to: usize, weight: i64) {
        self.sources.clear();
        self.targets.clear();
        for source in 0..self.nodes {
            let prefix = self.distances[source * self.nodes + from];
            if prefix != i64::MAX && prefix + weight < self.distances[source * self.nodes + to] {
                self.sources.push((source, prefix));
            }
        }
        for target in 0..self.nodes {
            let suffix = self.distances[to * self.nodes + target];
            if suffix != i64::MAX && weight + suffix < self.distances[from * self.nodes + target] {
                self.targets.push((target, suffix));
            }
        }
    }
}
