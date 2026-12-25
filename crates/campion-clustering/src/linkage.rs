//! Hierarchical agglomerative clustering (solver `clustering.linkage`): single, complete,
//! average and Ward linkage over a dissimilarity matrix, its [`Instance`], its
//! [`Dendrogram`] result, the cut into flat clusters and the checker.
//!
//! Starting from one cluster per object, each merge joins a closest pair of current
//! clusters, until one cluster holds every object. The [`Method`] gives the linkage, the
//! distance between two clusters A and B, from the dissimilarities d:
//!
//! - single: the least d(a, b) over a in A and b in B;
//! - complete: the largest d(a, b);
//! - average: the mean of d(a, b) over the |A|·|B| pairs;
//! - Ward: sqrt(2·ΔSSE), where ΔSSE is the rise in the sum of squared distances to the
//!   cluster means that merging A and B causes, over a matrix of squared Euclidean
//!   distances. For two points this is their Euclidean distance, as in SciPy.
//!
//! [`solve`] builds the dendrogram, and the checker, the
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation of [`Instance`],
//! confirms every merge from the definitions alone. The cost is the sum of the merge
//! heights:
//!
//! ```
//! use campion_clustering::linkage::{self, Instance, Merge};
//! use campion_clustering::Dissimilarity;
//! use campion_core::SolutionChecker;
//!
//! // Objects at 0, 1 and 10 on a line.
//! let entries = [0, 1, 10, 1, 0, 9, 10, 9, 0];
//! let matrix = Dissimilarity::from_square(&entries, 3)?;
//! let instance = Instance::single(&matrix)?;
//! let report = linkage::solve(&instance);
//!
//! let dendrogram = report.outcome.solution().unwrap();
//! assert_eq!(
//!     dendrogram.assignment().merges,
//!     [
//!         Merge { first: 0, second: 1, height: 1, size: 2 },
//!         Merge { first: 2, second: 3, height: 9, size: 3 },
//!     ]
//! );
//! assert_eq!(dendrogram.cost(), 10);
//! assert_eq!(instance.check(dendrogram), Ok(()));
//! assert_eq!(dendrogram.assignment().cut(2), Ok(vec![0, 0, 1]));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Dendrograms
//!
//! A dendrogram over n objects follows SciPy's linkage-matrix convention. It has n − 1
//! merges in order of height. Objects are clusters 0 to n − 1, and merge i forms cluster
//! n + i. Each merge names its two children, the smaller first, its height and the
//! number of objects in the cluster it forms. Merges of equal height keep the order in
//! which the algorithm found them.
//!
//! # Algorithms
//!
//! Single linkage follows Prim's algorithm on the dense matrix, in O(n²) time and O(n)
//! extra space: the edges of a minimum spanning tree, sorted by weight, are its merges.
//! Complete, average and Ward linkage follow the nearest-neighbour chain algorithm with
//! the Lance-Williams updates (Müllner, 2011, <https://arxiv.org/abs/1109.2378>), in
//! O(n²) time on a copy of the matrix. That algorithm finds the merges out of order, so
//! they are sorted stably by height and their clusters renumbered, as SciPy does. Ward
//! keeps the squared linkage 2·ΔSSE while it runs and reports its square root.
//!
//! Single and complete linkage take `i64` or `f64` dissimilarities, because their heights
//! are entries of the matrix. Average and Ward linkage divide, so they take `f64`, and
//! Ward needs a matrix that is [squared Euclidean](Dissimilarity::is_squared_euclidean):
//! one built from points, or one the caller declares so.
//!
//! # Ties and status
//!
//! Every valid single-linkage dendrogram has the weights of a minimum spanning tree as its
//! heights, so its cost is fixed and [`solve`] reports it as optimal. For the other
//! methods, a tie between closest pairs can change later heights: complete linkage on the
//! points 0, 1, 2 and 3.5 has height sums 6 and 6.5 depending on which tied pair merges
//! first. So [`solve`] reports their dendrograms as feasible, with no bound, and the
//! checker accepts any choice among tied pairs.
//!
//! # Checking
//!
//! The checker replays the merges and recomputes each linkage from sums over the matrix,
//! not from the Lance-Williams updates. Single and complete heights are matrix entries
//! and must match exactly. Average and Ward heights, computed by the updates in `f64`,
//! must match within a relative tolerance of 1e-9 of the magnitude of the terms that the
//! recomputation sums, and another pair counts as closer only beyond that tolerance. It
//! takes O(n³) time and O(n²) space, so it suits instances of up to some hundreds of
//! objects.
//!
//! # Cost range
//!
//! An instance requires (n − 1) times the largest dissimilarity to be finite in the cost
//! type, and for average and Ward linkage n² times it. That bounds the height sum and the
//! sums that the checker forms, so neither needs an overflow error.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::str::FromStr;
use std::time::Instant;

use campion_core::{Cost, Outcome, Report, Solution, Statistics};

use crate::dissimilarity::Dissimilarity;

mod check;
mod nn_chain;

pub use check::Violation;

/// A linkage: how the distance between two clusters follows from the dissimilarities of
/// their objects, as the [module documentation](self) describes.
///
/// Each method has a name, which the command line, benchmark options and run records
/// use: `single`, `complete`, `average` and `ward`.
///
/// ```
/// use campion_clustering::linkage::Method;
///
/// assert_eq!("ward".parse(), Ok(Method::Ward));
/// assert_eq!(Method::Average.to_string(), "average");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// The least dissimilarity between the clusters' objects.
    Single,
    /// The largest dissimilarity between the clusters' objects.
    Complete,
    /// The mean dissimilarity between the clusters' objects.
    Average,
    /// sqrt(2·ΔSSE) over squared Euclidean distances.
    Ward,
}

impl Method {
    const ALL: [Self; 4] = [Self::Single, Self::Complete, Self::Average, Self::Ward];

    /// Returns the method's name.
    fn name(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Complete => "complete",
            Self::Average => "average",
            Self::Ward => "ward",
        }
    }
}

impl Display for Method {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for Method {
    type Err = ParseMethodError;

    /// Parses a method's name, which must match exactly.
    fn from_str(name: &str) -> Result<Self, ParseMethodError> {
        Self::ALL
            .into_iter()
            .find(|method| method.name() == name)
            .ok_or_else(|| ParseMethodError { name: name.to_owned() })
    }
}

/// The error of parsing a name that is not a linkage method's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseMethodError {
    /// The name that was given.
    pub name: String,
}

impl Display for ParseMethodError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "'{}' is not a linkage method; use single, complete, average or ward",
            self.name
        )
    }
}

impl Error for ParseMethodError {}

mod sealed {
    /// The real arithmetic of average and Ward linkage, which only `f64` supports.
    pub trait Real: Copy {
        /// Returns this cost as a real number.
        fn to_real(self) -> f64;
        /// Returns the cost of a real number.
        fn from_real(real: f64) -> Self;
    }

    /// Only an `Instance<f64>` can hold average or Ward linkage, so the real arithmetic
    /// is never reached on `i64`.
    const F64_ONLY: &str = "only an `Instance<f64>` holds average or Ward linkage";

    impl Real for i64 {
        fn to_real(self) -> f64 {
            unreachable!("{F64_ONLY}")
        }

        fn from_real(_real: f64) -> Self {
            unreachable!("{F64_ONLY}")
        }
    }

    impl Real for f64 {
        fn to_real(self) -> f64 {
            self
        }

        fn from_real(real: f64) -> Self {
            real
        }
    }
}

/// A cost type that merge heights can have: `i64` for single and complete linkage, and
/// `f64` for every method.
pub trait Height: Cost + Copy + sealed::Real {}

impl Height for i64 {}

impl Height for f64 {}

/// Objects, given by their dissimilarities, to cluster hierarchically with a linkage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance<'a, C> {
    dissimilarity: &'a Dissimilarity<C>,
    method: Method,
}

impl<'a, C: Height> Instance<'a, C> {
    /// Creates a single-linkage instance over the objects of `dissimilarity`, whose
    /// entries must be in the [range](self#cost-range) of the cost type.
    pub fn single(dissimilarity: &'a Dissimilarity<C>) -> Result<Self, InstanceError> {
        Self::with_method(dissimilarity, Method::Single)
    }

    /// Creates a complete-linkage instance over the objects of `dissimilarity`, whose
    /// entries must be in the [range](self#cost-range) of the cost type.
    pub fn complete(dissimilarity: &'a Dissimilarity<C>) -> Result<Self, InstanceError> {
        Self::with_method(dissimilarity, Method::Complete)
    }

    /// Creates an instance of a method that `C` supports, after checking the
    /// [cost range](self#cost-range).
    fn with_method(dissimilarity: &'a Dissimilarity<C>, method: Method) -> Result<Self, InstanceError> {
        let largest = largest_entry(dissimilarity);
        let height_bound = (1..dissimilarity.object_count()).fold(C::ZERO, |sum, _| sum.plus(largest));
        if height_bound.is_infinite() {
            return Err(InstanceError::CostOutOfRange);
        }
        Ok(Self { dissimilarity, method })
    }

    /// Returns the dissimilarities between the objects.
    pub fn dissimilarity(&self) -> &'a Dissimilarity<C> {
        self.dissimilarity
    }

    /// Returns the linkage.
    pub fn method(&self) -> Method {
        self.method
    }
}

impl<'a> Instance<'a, f64> {
    /// Creates an instance of `method` over the objects of `dissimilarity`, whose entries
    /// must be in the [range](self#cost-range) of `f64`. Ward linkage needs a
    /// [squared Euclidean](Dissimilarity::is_squared_euclidean) matrix.
    pub fn new(dissimilarity: &'a Dissimilarity<f64>, method: Method) -> Result<Self, InstanceError> {
        if method == Method::Ward && !dissimilarity.is_squared_euclidean() {
            return Err(InstanceError::NotSquaredEuclidean);
        }
        if matches!(method, Method::Average | Method::Ward) {
            let objects = dissimilarity.object_count() as f64;
            if (largest_entry(dissimilarity) * objects * objects).is_infinite() {
                return Err(InstanceError::CostOutOfRange);
            }
        }
        Self::with_method(dissimilarity, method)
    }
}

/// Returns the largest entry of `dissimilarity`, zero for a single object.
fn largest_entry<C: Cost + Copy>(dissimilarity: &Dissimilarity<C>) -> C {
    dissimilarity
        .upper_triangle()
        .iter()
        .fold(C::ZERO, |largest, &value| if value > largest { value } else { largest })
}

/// One merge of a dendrogram, a row of SciPy's linkage matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Merge<C> {
    /// The child cluster with the smaller id.
    pub first: usize,
    /// The child cluster with the larger id.
    pub second: usize,
    /// The linkage between the two children.
    pub height: C,
    /// The number of objects in the cluster that the merge forms.
    pub size: usize,
}

/// A hierarchical clustering: the merges that join n objects into one cluster, as the
/// [module documentation](self#dendrograms) describes.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Dendrogram<C> {
    /// The n − 1 merges, in order of height. Merge i forms cluster n + i.
    pub merges: Vec<Merge<C>>,
}

impl<C> Dendrogram<C> {
    /// Returns the flat clustering into `clusters` clusters that the first n − `clusters`
    /// merges make: each object's cluster, numbered from zero in the order of each
    /// cluster's first object.
    ///
    /// # Panics
    ///
    /// Panics if one of those merges names a child cluster that is not formed before it.
    /// A dendrogram from [`solve`], or one that the checker accepts, never does.
    pub fn cut(&self, clusters: usize) -> Result<Vec<usize>, CutError> {
        let objects = self.merges.len() + 1;
        if clusters == 0 {
            return Err(CutError::NoClusters);
        }
        if clusters > objects {
            return Err(CutError::TooManyClusters { clusters, objects });
        }
        let applied = objects - clusters;
        // Each cluster's parent, the cluster that a merge joins it into, if applied.
        let mut parents: Vec<Option<usize>> = vec![None; objects + applied];
        for (step, merge) in self.merges[..applied].iter().enumerate() {
            let formed = objects + step;
            for child in [merge.first, merge.second] {
                assert!(
                    child < formed,
                    "merge {step} joins cluster {child}, which is not yet formed"
                );
                parents[child] = Some(formed);
            }
        }
        // A parent has a larger id than its children, so a pass down the ids finds each
        // cluster's root, the cluster of the cut that holds it, after its parent's.
        let mut roots = vec![0; objects + applied];
        for cluster in (0..objects + applied).rev() {
            roots[cluster] = parents[cluster].map_or(cluster, |parent| roots[parent]);
        }
        // The label of each root, in the order of each cluster's first object.
        let mut root_labels: Vec<Option<usize>> = vec![None; objects + applied];
        let mut labels = Vec::with_capacity(objects);
        let mut labelled = 0;
        for &root in &roots[..objects] {
            let label = match root_labels[root] {
                Some(label) => label,
                None => {
                    root_labels[root] = Some(labelled);
                    labelled += 1;
                    labelled - 1
                }
            };
            labels.push(label);
        }
        Ok(labels)
    }
}

/// Builds the dendrogram of `instance` by its method, as the
/// [module documentation](self) describes.
///
/// The result is [`Optimal`](Outcome::Optimal) for single linkage and
/// [`Feasible`](Outcome::Feasible) without a bound otherwise, as the
/// [module documentation](self#ties-and-status) explains, and its cost is the sum of
/// the heights. The statistics count the merges as search nodes. It runs to the end.
pub fn solve<C: Height>(instance: &Instance<'_, C>) -> Report<C, Dendrogram<C>> {
    let start = Instant::now();
    let matrix = instance.dissimilarity();
    let merges = match instance.method() {
        Method::Single => prim(matrix),
        method => nn_chain::merges(matrix, method),
    };
    let dendrogram = renumber(merges, matrix.object_count());
    let nodes = dendrogram.merges.len() as u64;
    let cost = height_sum(&dendrogram);
    let solution = Solution::new(dendrogram, cost).expect("the cost range keeps the height sum finite");
    let outcome = match instance.method() {
        Method::Single => Outcome::Optimal { solution, witness: () },
        Method::Complete | Method::Average | Method::Ward => Outcome::Feasible { solution, bound: None },
    };
    Report {
        outcome,
        statistics: Statistics {
            nodes,
            elapsed: start.elapsed(),
        },
    }
}

/// A merge as an algorithm finds it: two objects, one from each cluster it joins, and
/// the height. Renumbering turns it into a [`Merge`].
#[derive(Debug, Clone, Copy)]
struct ObjectMerge<C> {
    first: usize,
    second: usize,
    height: C,
}

/// Returns the merges of single linkage: the edges of a minimum spanning tree of the
/// complete graph that Prim's algorithm grows from object 0, each with the tree object
/// it joins, in the order it adds them. On ties it adds the lowest object.
fn prim<C: Cost + Copy>(matrix: &Dissimilarity<C>) -> Vec<ObjectMerge<C>> {
    let objects = matrix.object_count();
    let mut in_tree = vec![false; objects];
    in_tree[0] = true;
    // For each object outside the tree, its least dissimilarity to the tree and the tree
    // object at that dissimilarity.
    let mut tree_distances: Vec<C> = (0..objects).map(|object| matrix.dissimilarity(0, object)).collect();
    let mut nearest_tree_objects = vec![0; objects];
    let mut merges = Vec::with_capacity(objects - 1);
    for _ in 1..objects {
        let mut next: Option<usize> = None;
        for object in (0..objects).filter(|&object| !in_tree[object]) {
            if next.is_none_or(|best| tree_distances[object] < tree_distances[best]) {
                next = Some(object);
            }
        }
        let next = next.expect("an object is outside the tree until the last step");
        in_tree[next] = true;
        merges.push(ObjectMerge {
            first: nearest_tree_objects[next],
            second: next,
            height: tree_distances[next],
        });
        for object in (0..objects).filter(|&object| !in_tree[object]) {
            let distance = matrix.dissimilarity(next, object);
            if distance < tree_distances[object] {
                tree_distances[object] = distance;
                nearest_tree_objects[object] = next;
            }
        }
    }
    merges
}

/// Sorts `merges` stably by height and names each merge's children by their cluster ids,
/// as the [module documentation](self#dendrograms) describes, with the sizes of the
/// clusters they form.
///
/// A union-find over the objects and the formed clusters tracks the cluster that holds
/// each object. The heights must be in an order in which every merge comes after the
/// merges that formed its clusters, which they are for the reducible linkages here.
fn renumber<C: Cost + Copy>(mut merges: Vec<ObjectMerge<C>>, objects: usize) -> Dendrogram<C> {
    merges.sort_by(|a, b| a.height.partial_cmp(&b.height).expect("heights are never NaN"));
    // Each object's or formed cluster's parent, itself until a merge joins it.
    let mut parents: Vec<usize> = (0..2 * objects - 1).collect();
    let mut sizes = vec![1; 2 * objects - 1];
    let mut renumbered = Vec::with_capacity(merges.len());
    for (step, merge) in merges.into_iter().enumerate() {
        let first = current_cluster(&mut parents, merge.first);
        let second = current_cluster(&mut parents, merge.second);
        let formed = objects + step;
        parents[first] = formed;
        parents[second] = formed;
        sizes[formed] = sizes[first] + sizes[second];
        renumbered.push(Merge {
            first: first.min(second),
            second: first.max(second),
            height: merge.height,
            size: sizes[formed],
        });
    }
    Dendrogram { merges: renumbered }
}

/// Returns the root of `cluster` in the union-find `parents`, the cluster that holds it
/// now, and points every cluster on the way straight at it.
fn current_cluster(parents: &mut [usize], cluster: usize) -> usize {
    let mut root = cluster;
    while parents[root] != root {
        root = parents[root];
    }
    let mut on_path = cluster;
    while parents[on_path] != root {
        let next = parents[on_path];
        parents[on_path] = root;
        on_path = next;
    }
    root
}

/// Returns the sum of the heights of `dendrogram`, in merge order, which is its cost.
pub(crate) fn height_sum<C: Cost + Copy>(dendrogram: &Dendrogram<C>) -> C {
    dendrogram
        .merges
        .iter()
        .fold(C::ZERO, |sum, merge| sum.plus(merge.height))
}

/// The reason an instance cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    /// Ward linkage is asked of a matrix that is not known to be squared Euclidean.
    NotSquaredEuclidean,
    /// The dissimilarities are too large for the cost type, as the
    /// [module documentation](self#cost-range) describes.
    CostOutOfRange,
}

impl Display for InstanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotSquaredEuclidean => write!(
                formatter,
                "Ward linkage needs squared Euclidean distances, built from points or declared"
            ),
            Self::CostOutOfRange => write!(
                formatter,
                "the dissimilarities are too large for the cost type to hold the sums of linkage"
            ),
        }
    }
}

impl Error for InstanceError {}

/// The reason a dendrogram cannot be cut into a number of clusters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutError {
    /// The number of clusters is zero.
    NoClusters,
    /// There are more clusters than objects.
    TooManyClusters { clusters: usize, objects: usize },
}

impl Display for CutError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoClusters => write!(formatter, "the number of clusters is zero"),
            Self::TooManyClusters { clusters, objects } => {
                write!(formatter, "{clusters} clusters are more than the {objects} objects")
            }
        }
    }
}

impl Error for CutError {}
