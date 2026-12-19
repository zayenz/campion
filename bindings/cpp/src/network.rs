//! The `campion::network` part of the bridge: distances, centralities and communities.
//!
//! Every solve takes the opaque `Graph` or `Digraph` of `campion::graph` as it is, so one
//! graph serves every measure without being copied. Each solver has a workspace handle,
//! which keeps the Rust workspace's buffers between solves and returns each result as a
//! new opaque object, a copy of the one Rust computes. Node ids cross as `uint32_t`
//! values.
//!
//! Exact ratios cross as `campion::graph::Ratio`, whose `int64_t` parts hold Rust's
//! `i128` parts whole, or the solve returns `OutOfRange`: no part is narrowed. A path
//! count that overflows in betweenness is the error `PathCountOverflow`. An iteration
//! that stops at its limit is a result with its convergence flag where Rust returns one,
//! for PageRank and eigenvector centrality, and the error `NotConverged` where Rust
//! returns an error, for Katz and HITS.

use campion_graph::Ratio;
use campion_network::betweenness::BetweennessError;
use campion_network::diameter::DiameterError;
use campion_network::distance::{Instance, WeightError};
use campion_network::eccentricity::{Eccentricities, EccentricityError};
use campion_network::eigenvector::EigenvectorError;
use campion_network::hits::HitsError;
use campion_network::katz::KatzError;
use campion_network::leiden::LeidenError;
use campion_network::louvain::LouvainError;
use campion_network::modularity::{self, ModularityError, Quality};
use campion_network::pagerank::{Links, PageRankError};

use crate::graph::measures::ffi::Ratio as Int64Ratio;

impl From<WeightError> for ffi::NetworkError {
    fn from(error: WeightError) -> Self {
        match error {
            WeightError::WeightCount { .. } => Self::WeightCount,
            WeightError::NonPositive { .. } | WeightError::Infinite { .. } => Self::InvalidWeight,
            WeightError::Overflow => Self::Overflow,
        }
    }
}

impl From<DiameterError> for ffi::NetworkError {
    fn from(error: DiameterError) -> Self {
        match error {
            DiameterError::Empty => Self::NoNodes,
            DiameterError::Disconnected | DiameterError::NotStronglyConnected => Self::Disconnected,
        }
    }
}

impl From<EccentricityError> for ffi::NetworkError {
    fn from(error: EccentricityError) -> Self {
        match error {
            EccentricityError::Disconnected | EccentricityError::NotStronglyConnected => Self::Disconnected,
        }
    }
}

impl From<BetweennessError> for ffi::NetworkError {
    fn from(error: BetweennessError) -> Self {
        match error {
            BetweennessError::CountOverflow => Self::PathCountOverflow,
            BetweennessError::NonFinite => Self::NotFinite,
        }
    }
}

impl From<PageRankError> for ffi::NetworkError {
    fn from(error: PageRankError) -> Self {
        match error {
            PageRankError::Alpha { .. }
            | PageRankError::Tolerance { .. }
            | PageRankError::PersonalisationLength { .. }
            | PageRankError::PersonalisationWeight { .. }
            | PageRankError::PersonalisationSum { .. } => Self::InvalidOption,
        }
    }
}

impl From<EigenvectorError> for ffi::NetworkError {
    fn from(error: EigenvectorError) -> Self {
        match error {
            EigenvectorError::Tolerance { .. } => Self::InvalidOption,
            EigenvectorError::Empty => Self::NoNodes,
            EigenvectorError::Disconnected => Self::Disconnected,
            EigenvectorError::Directed => unreachable!("the bridge gives eigenvector centrality a Graph only"),
        }
    }
}

impl From<KatzError> for ffi::NetworkError {
    fn from(error: KatzError) -> Self {
        match error {
            KatzError::Alpha { .. } | KatzError::Beta { .. } | KatzError::Tolerance { .. } => Self::InvalidOption,
            KatzError::NotConverged { .. } => Self::NotConverged,
        }
    }
}

impl From<HitsError> for ffi::NetworkError {
    fn from(error: HitsError) -> Self {
        match error {
            HitsError::Tolerance { .. } => Self::InvalidOption,
            HitsError::NoArcs | HitsError::NotUnique => Self::NotUnique,
            HitsError::NotConverged { .. } => Self::NotConverged,
        }
    }
}

impl From<ModularityError> for ffi::NetworkError {
    fn from(error: ModularityError) -> Self {
        match error {
            ModularityError::WeightCount { .. } => Self::WeightCount,
            ModularityError::NegativeWeight { .. } => Self::InvalidWeight,
            ModularityError::Overflow => Self::Overflow,
            ModularityError::Directed | ModularityError::PartitionLength { .. } => {
                unreachable!("the bridge builds modularity instances of a Graph, without a partition")
            }
        }
    }
}

impl From<LouvainError> for ffi::NetworkError {
    fn from(error: LouvainError) -> Self {
        match error {
            LouvainError::NegativeResolution { .. } => Self::InvalidOption,
            LouvainError::Overflow => Self::Overflow,
        }
    }
}

impl From<LeidenError> for ffi::NetworkError {
    fn from(error: LeidenError) -> Self {
        match error {
            LeidenError::NegativeResolution { .. } => Self::InvalidOption,
            LeidenError::Overflow => Self::Overflow,
        }
    }
}

/// Returns `ratio` with `int64_t` parts, or `OutOfRange` if a part does not fit.
fn int64_ratio(ratio: Ratio) -> Result<Int64Ratio, ffi::NetworkError> {
    let part = |value: i128| i64::try_from(value).map_err(|_| ffi::NetworkError::OutOfRange);
    Ok(Int64Ratio {
        numerator: part(ratio.numerator())?,
        denominator: part(ratio.denominator())?,
    })
}

/// Returns the resolution that `ratio` gives, or `InvalidOption` for denominator 0.
fn resolution(ratio: Int64Ratio) -> Result<Ratio, ffi::NetworkError> {
    Ratio::new(ratio.numerator.into(), ratio.denominator.into()).ok_or(ffi::NetworkError::InvalidOption)
}

/// Returns the distance instance of the graph of `links`, with `weights` if given.
fn distance_instance<'a>(links: Links<'a>, weights: Option<&'a [i64]>) -> Result<Instance<'a>, WeightError> {
    match (links, weights) {
        (Links::Undirected(graph), None) => Ok(Instance::undirected(graph)),
        (Links::Directed(graph), None) => Ok(Instance::directed(graph)),
        (Links::Undirected(graph), Some(weights)) => Instance::weighted_undirected(graph, weights),
        (Links::Directed(graph), Some(weights)) => Instance::weighted_directed(graph, weights),
    }
}

/// Returns the modularity instance of `graph`, with `weights` if given.
fn modularity_instance(
    graph: &campion_graph::Graph,
    weights: Option<&[i64]>,
) -> Result<modularity::Instance, ModularityError> {
    let links = Links::Undirected(graph);
    match weights {
        Some(weights) => modularity::Instance::weighted(links, weights),
        None => modularity::Instance::unweighted(links),
    }
}

impl From<&Eccentricities> for ffi::Eccentricities {
    fn from(found: &Eccentricities) -> Self {
        Self {
            per_node: found.as_slice().to_vec(),
            radius: found.radius().ok(),
            diameter: found.diameter().ok(),
            centre: found.centre().map(|node| node.index() as u32).collect(),
            periphery: found.periphery().map(|node| node.index() as u32).collect(),
        }
    }
}

impl ffi::Closeness {
    /// Copies `found`, or returns `OutOfRange` if a part of a closeness does not fit.
    fn new(found: &campion_network::closeness::Closeness) -> Result<Self, ffi::NetworkError> {
        let ratios = found.as_slice().iter().map(|&ratio| int64_ratio(ratio));
        let ratios = ratios.collect::<Result<Vec<Int64Ratio>, _>>()?;
        Ok(Self {
            numerators: ratios.iter().map(|ratio| ratio.numerator).collect(),
            denominators: ratios.iter().map(|ratio| ratio.denominator).collect(),
            harmonic: found.harmonic().to_vec(),
            distance_total: u64::try_from(found.distance_total()).ok(),
        })
    }
}

impl ffi::Communities {
    /// Copies the labels and the exact quality, or returns `OutOfRange` if a part of the
    /// quality does not fit.
    fn new(labels: &[usize], quality: Quality) -> Result<Self, ffi::NetworkError> {
        // A quality without edges has scale 0 and is 0.
        let value = Ratio::new(quality.scaled, quality.scale).unwrap_or(Ratio::from_integer(0));
        Ok(Self {
            labels: labels.to_vec(),
            quality: int64_ratio(value)?,
        })
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_network_{0}"]
#[diplomat::attr(auto, namespace = "network")]
pub mod ffi {
    // Diplomat would take the solver modules, imported by name, for duplicates of the
    // workspaces below.
    use campion_network as solvers;
    use campion_network::pagerank::Links;

    use super::{distance_instance, int64_ratio, modularity_instance, resolution};
    use crate::graph::ffi::{Digraph, Graph};
    use crate::graph::measures::ffi::Ratio;
    use crate::guarded;

    /// Why a network solve returned no result.
    pub enum NetworkError {
        /// The weight span does not hold one weight per edge.
        WeightCount,
        /// A distance weight is zero, negative or `campion::graph::INF`, or a modularity
        /// weight is negative.
        InvalidWeight,
        /// The distance weights are so large that a distance could overflow, or the
        /// modularity weights and the resolution so large that a scaled gain could
        /// overflow 128 bits.
        Overflow,
        /// The graph has no node, and the measure needs one.
        NoNodes,
        /// A `Graph` is not connected, or a `Digraph` not strongly connected.
        Disconnected,
        /// An option is outside its range: a PageRank alpha not strictly between 0 and
        /// 1, a negative Katz alpha, an infinite Katz alpha or beta, a negative or NaN
        /// tolerance, a personalisation without one non-negative finite weight per node
        /// summing to one within 1e-9, or a resolution that is negative or has
        /// denominator 0.
        InvalidOption,
        /// Exact betweenness counted more than 2^128 - 1 shortest paths.
        PathCountOverflow,
        /// Float betweenness reached a path count or a value that is not finite.
        NotFinite,
        /// Katz or HITS still had a residual above the tolerance at the iteration limit.
        NotConverged,
        /// The HITS scores are not unique: the graph has nodes but no edge, or the
        /// largest eigenvalue of AᵀA is not simple, as on a connected bipartite graph.
        NotUnique,
        /// A part of an exact ratio does not fit an `int64_t`.
        OutOfRange,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Two nodes, from the first to the second.
    pub struct NodePair {
        pub from: u32,
        pub to: u32,
    }

    /// The diameter, the largest distance from one node to another, and two nodes that
    /// far apart.
    #[diplomat::opaque]
    pub struct Diameter(solvers::diameter::Diameter);

    impl Diameter {
        pub fn length(&self) -> u64 {
            self.0.length
        }

        /// Two nodes whose distance, from the first to the second, is the diameter.
        pub fn witness(&self) -> NodePair {
            let [from, to] = self.0.witness;
            NodePair {
                from: from.index() as u32,
                to: to.index() as u32,
            }
        }
    }

    /// The buffers of the diameter solve, reused between solves.
    #[diplomat::opaque_mut]
    pub struct DiameterWorkspace(solvers::diameter::DiameterWorkspace);

    impl DiameterWorkspace {
        pub fn create() -> Box<DiameterWorkspace> {
            Box::new(DiameterWorkspace(solvers::diameter::DiameterWorkspace::new()))
        }

        /// Finds the diameter of `graph` by iFUB. Without `weights` a distance counts the
        /// edges of a shortest path; with them, one positive finite weight per edge, it
        /// sums the weights.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_undirected(
            &mut self,
            graph: &Graph,
            weights: Option<&[i64]>,
        ) -> Result<Box<Diameter>, NetworkError> {
            self.measure(Links::Undirected(&graph.0), weights)
        }

        /// Finds the diameter of `graph` by a search from every node, along each edge
        /// from its source to its target.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_directed(
            &mut self,
            graph: &Digraph,
            weights: Option<&[i64]>,
        ) -> Result<Box<Diameter>, NetworkError> {
            self.measure(Links::Directed(&graph.0), weights)
        }

        fn measure(&mut self, links: Links<'_>, weights: Option<&[i64]>) -> Result<Box<Diameter>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let instance = distance_instance(links, weights)?;
                Ok(Box::new(Diameter(self.0.solve(&instance)?.clone())))
            })
        }
    }

    /// Each node's eccentricity, its largest distance to another node, with the radius,
    /// the diameter, the centre and the periphery.
    #[diplomat::opaque]
    pub struct Eccentricities {
        pub(super) per_node: Vec<u64>,
        pub(super) radius: Option<u64>,
        pub(super) diameter: Option<u64>,
        pub(super) centre: Vec<u32>,
        pub(super) periphery: Vec<u32>,
    }

    impl Eccentricities {
        pub fn per_node<'a>(&'a self) -> &'a [u64] {
            &self.per_node
        }

        /// The least eccentricity, or nothing for a graph without nodes.
        pub fn radius(&self) -> Option<u64> {
            self.radius
        }

        /// The largest eccentricity, or nothing for a graph without nodes.
        pub fn diameter(&self) -> Option<u64> {
            self.diameter
        }

        /// The nodes whose eccentricity is the radius, in ascending order.
        pub fn centre<'a>(&'a self) -> &'a [u32] {
            &self.centre
        }

        /// The nodes whose eccentricity is the diameter, in ascending order.
        pub fn periphery<'a>(&'a self) -> &'a [u32] {
            &self.periphery
        }
    }

    /// The buffers of the eccentricity solve, reused between solves.
    #[diplomat::opaque_mut]
    pub struct EccentricityWorkspace(solvers::eccentricity::EccentricityWorkspace);

    impl EccentricityWorkspace {
        pub fn create() -> Box<EccentricityWorkspace> {
            Box::new(EccentricityWorkspace(
                solvers::eccentricity::EccentricityWorkspace::new(),
            ))
        }

        /// Finds every node's eccentricity in `graph` by Takes-Kosters bounding, with
        /// distances as `DiameterWorkspace::solve` takes them.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_undirected(
            &mut self,
            graph: &Graph,
            weights: Option<&[i64]>,
        ) -> Result<Box<Eccentricities>, NetworkError> {
            self.measure(Links::Undirected(&graph.0), weights)
        }

        /// Finds every node's eccentricity in `graph` by a search from every node.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_directed(
            &mut self,
            graph: &Digraph,
            weights: Option<&[i64]>,
        ) -> Result<Box<Eccentricities>, NetworkError> {
            self.measure(Links::Directed(&graph.0), weights)
        }

        fn measure(&mut self, links: Links<'_>, weights: Option<&[i64]>) -> Result<Box<Eccentricities>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let instance = distance_instance(links, weights)?;
                Ok(Box::new(self.0.solve(&instance)?.into()))
            })
        }
    }

    /// Each node's exact closeness and harmonic closeness, and the sum of every finite
    /// distance from one node to another. Node `v`'s closeness is
    /// `numerators()[v] / denominators()[v]`, in lowest terms.
    #[diplomat::opaque]
    pub struct Closeness {
        pub(super) numerators: Vec<i64>,
        pub(super) denominators: Vec<i64>,
        pub(super) harmonic: Vec<f64>,
        pub(super) distance_total: Option<u64>,
    }

    impl Closeness {
        pub fn numerators<'a>(&'a self) -> &'a [i64] {
            &self.numerators
        }

        pub fn denominators<'a>(&'a self) -> &'a [i64] {
            &self.denominators
        }

        /// Per node, the sum of 1/d over the distances d to it from the other nodes that
        /// reach it.
        pub fn harmonic<'a>(&'a self) -> &'a [f64] {
            &self.harmonic
        }

        /// The exact sum of every finite distance over ordered pairs of different nodes,
        /// or nothing if it exceeds `uint64_t`.
        pub fn distance_total(&self) -> Option<u64> {
            self.distance_total
        }
    }

    /// The buffers of the closeness solve, reused between solves.
    #[diplomat::opaque_mut]
    pub struct ClosenessWorkspace(solvers::closeness::ClosenessWorkspace);

    impl ClosenessWorkspace {
        pub fn create() -> Box<ClosenessWorkspace> {
            Box::new(ClosenessWorkspace(solvers::closeness::ClosenessWorkspace::new()))
        }

        /// Finds every node's closeness, with the Wasserman-Faust correction, and
        /// harmonic closeness in `graph` by a search from every node, with distances as
        /// `DiameterWorkspace::solve` takes them.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_undirected(
            &mut self,
            graph: &Graph,
            weights: Option<&[i64]>,
        ) -> Result<Box<Closeness>, NetworkError> {
            self.measure(Links::Undirected(&graph.0), weights)
        }

        /// Finds every node's closeness in `graph` from the distances to it.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_directed(
            &mut self,
            graph: &Digraph,
            weights: Option<&[i64]>,
        ) -> Result<Box<Closeness>, NetworkError> {
            self.measure(Links::Directed(&graph.0), weights)
        }

        fn measure(&mut self, links: Links<'_>, weights: Option<&[i64]>) -> Result<Box<Closeness>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let instance = distance_instance(links, weights)?;
                Ok(Box::new(Closeness::new(self.0.solve(&instance))?))
            })
        }
    }

    /// The type that betweenness counts shortest paths in.
    #[diplomat::enum_convert(solvers::betweenness::Counting)]
    pub enum Counting {
        /// 128-bit unsigned integers, exact, or the error `PathCountOverflow`.
        Exact,
        /// `double`, which rounds above 2^53, or the error `NotFinite`.
        Float,
    }

    /// The options of betweenness. `normalized` divides by the number of pairs, and
    /// `endpoints` also counts each path towards the values of its two ends.
    pub struct BetweennessOptions {
        pub counting: Counting,
        pub normalized: bool,
        pub endpoints: bool,
    }

    impl BetweennessOptions {
        /// Rust's defaults: exact counting, neither normalised nor counting endpoints.
        pub fn defaults() -> BetweennessOptions {
            let options = solvers::betweenness::Options::default();
            BetweennessOptions {
                counting: options.counting.into(),
                normalized: options.normalized,
                endpoints: options.endpoints,
            }
        }
    }

    /// Each node's and each edge's betweenness.
    #[diplomat::opaque]
    pub struct Betweenness(solvers::betweenness::Betweenness);

    impl Betweenness {
        pub fn per_node<'a>(&'a self) -> &'a [f64] {
            self.0.as_slice()
        }

        /// Per edge, its betweenness. Each of several parallel edges of the lightest
        /// length has the whole value of the pair they join, and a heavier parallel edge
        /// and a self-loop have 0.
        pub fn per_edge<'a>(&'a self) -> &'a [f64] {
            self.0.edges()
        }

        /// The largest node betweenness, or 0 without nodes.
        pub fn maximum(&self) -> f64 {
            self.0.maximum()
        }
    }

    /// The buffers of Brandes' algorithm, reused between solves.
    #[diplomat::opaque_mut]
    pub struct BetweennessWorkspace(solvers::betweenness::BetweennessWorkspace);

    impl BetweennessWorkspace {
        pub fn create() -> Box<BetweennessWorkspace> {
            Box::new(BetweennessWorkspace(solvers::betweenness::BetweennessWorkspace::new()))
        }

        /// Finds every node's and every edge's betweenness in `graph` by Brandes'
        /// algorithm, with shortest paths as `DiameterWorkspace::solve` takes them. Each
        /// unordered pair of nodes counts once.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_undirected(
            &mut self,
            graph: &Graph,
            weights: Option<&[i64]>,
            options: BetweennessOptions,
        ) -> Result<Box<Betweenness>, NetworkError> {
            self.measure(Links::Undirected(&graph.0), weights, options)
        }

        /// Finds every node's and every edge's betweenness in `graph`, along each edge
        /// from its source to its target.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_directed(
            &mut self,
            graph: &Digraph,
            weights: Option<&[i64]>,
            options: BetweennessOptions,
        ) -> Result<Box<Betweenness>, NetworkError> {
            self.measure(Links::Directed(&graph.0), weights, options)
        }

        fn measure(
            &mut self,
            links: Links<'_>,
            weights: Option<&[i64]>,
            options: BetweennessOptions,
        ) -> Result<Box<Betweenness>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let instance = distance_instance(links, weights)?;
                let options = solvers::betweenness::Options {
                    counting: options.counting.into(),
                    normalized: options.normalized,
                    endpoints: options.endpoints,
                };
                Ok(Box::new(Betweenness(self.0.solve(&instance, &options)?.clone())))
            })
        }
    }

    /// Where a node without out-links sends its PageRank score.
    #[diplomat::enum_convert(solvers::pagerank::Dangling)]
    pub enum Dangling {
        /// Along the personalisation, as NetworkX does.
        Personalisation,
        /// To every node equally.
        Uniform,
    }

    /// The options of PageRank: the probability `alpha` of following a link, strictly
    /// between 0 and 1, the dangling policy, and the stopping rule. The solve stops when
    /// the residual is at most the node count times `tolerance`, or after
    /// `max_iterations` steps.
    pub struct PageRankOptions {
        pub alpha: f64,
        pub dangling: Dangling,
        pub tolerance: f64,
        pub max_iterations: u64,
    }

    impl PageRankOptions {
        /// Rust's defaults: alpha 0.85, dangling along the personalisation, tolerance
        /// 1e-12 and 1000 steps.
        pub fn defaults() -> PageRankOptions {
            let options = solvers::pagerank::Options::default();
            PageRankOptions {
                alpha: options.alpha,
                dangling: options.dangling.into(),
                tolerance: options.tolerance,
                max_iterations: options.max_iterations,
            }
        }
    }

    /// The PageRank scores, with the steps taken, the residual, its error bound and
    /// whether the residual met the tolerance before the iteration limit.
    #[diplomat::opaque]
    pub struct PageRank(solvers::pagerank::PageRank);

    impl PageRank {
        pub fn scores<'a>(&'a self) -> &'a [f64] {
            &self.0.scores
        }

        pub fn iterations(&self) -> u64 {
            self.0.iterations
        }

        /// The 1-norm residual of the scores.
        pub fn residual(&self) -> f64 {
            self.0.residual
        }

        /// The residual over 1 - alpha, which bounds the 1-norm distance of the scores
        /// from the exact ones, whether or not the solve converged.
        pub fn error_bound(&self) -> f64 {
            self.0.error_bound
        }

        /// Whether the residual met the tolerance; false when the iteration limit
        /// stopped the solve first.
        pub fn converged(&self) -> bool {
            self.0.converged
        }
    }

    /// The buffers of PageRank's power iteration, reused between solves.
    #[diplomat::opaque_mut]
    pub struct PageRankWorkspace(solvers::pagerank::PageRankWorkspace);

    impl PageRankWorkspace {
        pub fn create() -> Box<PageRankWorkspace> {
            Box::new(PageRankWorkspace(solvers::pagerank::PageRankWorkspace::new()))
        }

        /// Finds the PageRank scores of `graph`, whose edges each count as a link both
        /// ways, a self-loop as one link. `personalisation` has one non-negative weight
        /// per node, summing to one, or is absent for the uniform jump.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_undirected(
            &mut self,
            graph: &Graph,
            options: PageRankOptions,
            personalisation: Option<&[f64]>,
        ) -> Result<Box<PageRank>, NetworkError> {
            self.rank(Links::Undirected(&graph.0), options, personalisation)
        }

        /// Finds the PageRank scores of `graph`, whose edges each count as a link from
        /// their source to their target.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_directed(
            &mut self,
            graph: &Digraph,
            options: PageRankOptions,
            personalisation: Option<&[f64]>,
        ) -> Result<Box<PageRank>, NetworkError> {
            self.rank(Links::Directed(&graph.0), options, personalisation)
        }

        fn rank(
            &mut self,
            links: Links<'_>,
            options: PageRankOptions,
            personalisation: Option<&[f64]>,
        ) -> Result<Box<PageRank>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let options = solvers::pagerank::Options {
                    alpha: options.alpha,
                    personalisation,
                    dangling: options.dangling.into(),
                    tolerance: options.tolerance,
                    max_iterations: options.max_iterations,
                };
                Ok(Box::new(PageRank(self.0.solve(links, &options)?.clone())))
            })
        }
    }

    /// The stopping rule of eigenvector centrality: the solve stops when the residual is
    /// at most `tolerance` times the eigenvalue, or after `max_iterations` steps.
    pub struct EigenvectorOptions {
        pub tolerance: f64,
        pub max_iterations: u64,
    }

    impl EigenvectorOptions {
        /// Rust's defaults: tolerance 1e-12 and 10,000 steps.
        pub fn defaults() -> EigenvectorOptions {
            let options = solvers::eigenvector::Options::default();
            EigenvectorOptions {
                tolerance: options.tolerance,
                max_iterations: options.max_iterations,
            }
        }
    }

    /// The eigenvector centrality, positive with 2-norm 1, its eigenvalue and residual,
    /// the steps taken, and whether the residual met the tolerance before the iteration
    /// limit.
    #[diplomat::opaque]
    pub struct Eigenvector(solvers::eigenvector::Eigenvector);

    impl Eigenvector {
        pub fn scores<'a>(&'a self) -> &'a [f64] {
            &self.0.scores
        }

        /// The Rayleigh quotient of the scores.
        pub fn eigenvalue(&self) -> f64 {
            self.0.eigenvalue
        }

        /// The 2-norm of Ax minus the eigenvalue times x.
        pub fn residual(&self) -> f64 {
            self.0.residual
        }

        pub fn iterations(&self) -> u64 {
            self.0.iterations
        }

        /// Whether the residual met the tolerance; false when the iteration limit
        /// stopped the solve first.
        pub fn converged(&self) -> bool {
            self.0.converged
        }
    }

    /// The buffers of eigenvector centrality's power iteration, reused between solves.
    #[diplomat::opaque_mut]
    pub struct EigenvectorWorkspace(solvers::eigenvector::EigenvectorWorkspace);

    impl EigenvectorWorkspace {
        pub fn create() -> Box<EigenvectorWorkspace> {
            Box::new(EigenvectorWorkspace(solvers::eigenvector::EigenvectorWorkspace::new()))
        }

        /// Finds the eigenvector centrality of the connected `graph` by power iteration
        /// on A + I, where A counts links as PageRank does.
        pub fn solve(&mut self, graph: &Graph, options: EigenvectorOptions) -> Result<Box<Eigenvector>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let options = solvers::eigenvector::Options {
                    tolerance: options.tolerance,
                    max_iterations: options.max_iterations,
                };
                let found = self.0.solve(Links::Undirected(&graph.0), &options)?;
                Ok(Box::new(Eigenvector(found.clone())))
            })
        }
    }

    /// The options of Katz centrality x = alpha Aᵀx + beta: the attenuation `alpha`,
    /// finite and non-negative, the finite base score `beta`, and the stopping rule. The
    /// solve stops when the residual is at most `tolerance` times the largest score's
    /// magnitude, and fails with `NotConverged` after `max_iterations` steps.
    pub struct KatzOptions {
        pub alpha: f64,
        pub beta: f64,
        pub tolerance: f64,
        pub max_iterations: u64,
    }

    impl KatzOptions {
        /// Rust's defaults: alpha 0.1, beta 1, tolerance 1e-12 and 1000 steps.
        pub fn defaults() -> KatzOptions {
            let options = solvers::katz::Options::default();
            KatzOptions {
                alpha: options.alpha,
                beta: options.beta,
                tolerance: options.tolerance,
                max_iterations: options.max_iterations,
            }
        }
    }

    /// The Katz centrality, with the steps taken, the residual and its error bound.
    #[diplomat::opaque]
    pub struct Katz(solvers::katz::Katz);

    impl Katz {
        pub fn scores<'a>(&'a self) -> &'a [f64] {
            &self.0.scores
        }

        pub fn iterations(&self) -> u64 {
            self.0.iterations
        }

        /// The infinity-norm residual of the scores.
        pub fn residual(&self) -> f64 {
            self.0.residual
        }

        /// A bound on the largest distance of the scores from the exact ones, when alpha
        /// times the largest in-degree is below one, and otherwise nothing.
        pub fn error_bound(&self) -> Option<f64> {
            self.0.error_bound
        }
    }

    /// The buffers of Katz centrality's fixed-point iteration, reused between solves.
    #[diplomat::opaque_mut]
    pub struct KatzWorkspace(solvers::katz::KatzWorkspace);

    impl KatzWorkspace {
        pub fn create() -> Box<KatzWorkspace> {
            Box::new(KatzWorkspace(solvers::katz::KatzWorkspace::new()))
        }

        /// Finds the Katz centrality of `graph`, where A counts links as PageRank does.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_undirected(&mut self, graph: &Graph, options: KatzOptions) -> Result<Box<Katz>, NetworkError> {
            self.measure(Links::Undirected(&graph.0), options)
        }

        /// Finds the Katz centrality of `graph`, along each edge from its source to its
        /// target.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_directed(&mut self, graph: &Digraph, options: KatzOptions) -> Result<Box<Katz>, NetworkError> {
            self.measure(Links::Directed(&graph.0), options)
        }

        fn measure(&mut self, links: Links<'_>, options: KatzOptions) -> Result<Box<Katz>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let options = solvers::katz::Options {
                    alpha: options.alpha,
                    beta: options.beta,
                    tolerance: options.tolerance,
                    max_iterations: options.max_iterations,
                };
                Ok(Box::new(Katz(self.0.solve(links, &options)?.clone())))
            })
        }
    }

    /// The stopping rule of HITS: the solve stops when every residual is at most
    /// `tolerance` times its eigenvalue, and fails with `NotConverged` after
    /// `max_iterations` steps.
    pub struct HitsOptions {
        pub tolerance: f64,
        pub max_iterations: u64,
    }

    impl HitsOptions {
        /// Rust's defaults: tolerance 1e-12 and 10,000 steps.
        pub fn defaults() -> HitsOptions {
            let options = solvers::hits::Options::default();
            HitsOptions {
                tolerance: options.tolerance,
                max_iterations: options.max_iterations,
            }
        }
    }

    /// The hub and authority scores, each summing to 1, their common eigenvalue, the
    /// residual of each, and the steps taken.
    #[diplomat::opaque]
    pub struct Hits(solvers::hits::Hits);

    impl Hits {
        pub fn hubs<'a>(&'a self) -> &'a [f64] {
            &self.0.hubs
        }

        pub fn authorities<'a>(&'a self) -> &'a [f64] {
            &self.0.authorities
        }

        /// The largest eigenvalue of both AᵀA and AAᵀ.
        pub fn eigenvalue(&self) -> f64 {
            self.0.eigenvalue
        }

        /// The 2-norm residual of AAᵀh = λh for the hubs h.
        pub fn hub_residual(&self) -> f64 {
            self.0.hub_residual
        }

        /// The 2-norm residual of AᵀAa = λa for the authorities a.
        pub fn authority_residual(&self) -> f64 {
            self.0.authority_residual
        }

        pub fn iterations(&self) -> u64 {
            self.0.iterations
        }
    }

    /// The buffers of HITS's power iteration, reused between solves.
    #[diplomat::opaque_mut]
    pub struct HitsWorkspace(solvers::hits::HitsWorkspace);

    impl HitsWorkspace {
        pub fn create() -> Box<HitsWorkspace> {
            Box::new(HitsWorkspace(solvers::hits::HitsWorkspace::new()))
        }

        /// Finds the hubs and authorities of `graph`, where A counts links as PageRank
        /// does, so the hubs equal the authorities.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_undirected(&mut self, graph: &Graph, options: HitsOptions) -> Result<Box<Hits>, NetworkError> {
            self.measure(Links::Undirected(&graph.0), options)
        }

        /// Finds the hubs and authorities of `graph`, along each edge from its source to
        /// its target.
        #[diplomat::attr(cpp, rename = "solve")]
        pub fn solve_directed(&mut self, graph: &Digraph, options: HitsOptions) -> Result<Box<Hits>, NetworkError> {
            self.measure(Links::Directed(&graph.0), options)
        }

        fn measure(&mut self, links: Links<'_>, options: HitsOptions) -> Result<Box<Hits>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let options = solvers::hits::Options {
                    tolerance: options.tolerance,
                    max_iterations: options.max_iterations,
                };
                Ok(Box::new(Hits(self.0.solve(links, &options)?.clone())))
            })
        }
    }

    /// The options of Louvain: the resolution, at least zero, and the seed of the
    /// visiting orders.
    pub struct LouvainOptions {
        pub resolution: Ratio,
        pub seed: u64,
    }

    impl LouvainOptions {
        /// Rust's defaults: resolution 1 and seed 0.
        pub fn defaults() -> LouvainOptions {
            let options = solvers::louvain::Options::default();
            LouvainOptions {
                resolution: int64_ratio(options.resolution)
                    .unwrap_or_else(|_| unreachable!("the default resolution is 1")),
                seed: options.seed,
            }
        }
    }

    /// The quality that Leiden maximises.
    #[diplomat::enum_convert(solvers::modularity::Objective)]
    pub enum Objective {
        Modularity,
        /// The constant Potts model, which penalises each pair of nodes in a community
        /// by the resolution.
        Cpm,
    }

    /// The options of Leiden: the quality, the resolution, at least zero, and the seed of
    /// the visiting orders and of refinement's draws.
    pub struct LeidenOptions {
        pub objective: Objective,
        pub resolution: Ratio,
        pub seed: u64,
    }

    impl LeidenOptions {
        /// Rust's defaults: modularity, resolution 1 and seed 0.
        pub fn defaults() -> LeidenOptions {
            let options = solvers::leiden::Options::default();
            LeidenOptions {
                objective: options.objective.into(),
                resolution: int64_ratio(options.resolution)
                    .unwrap_or_else(|_| unreachable!("the default resolution is 1")),
                seed: options.seed,
            }
        }
    }

    /// Each node's community, numbered from 0 in order of each community's lowest node,
    /// and the exact quality of the partition.
    #[diplomat::opaque]
    pub struct Communities {
        pub(super) labels: Vec<usize>,
        pub(super) quality: Ratio,
    }

    impl Communities {
        pub fn labels<'a>(&'a self) -> &'a [usize] {
            &self.labels
        }

        /// The modularity, or for Leiden's CPM the CPM quality, at the resolution, in
        /// lowest terms. It is 0 for a graph without edges.
        pub fn quality(&self) -> Ratio {
            Ratio {
                numerator: self.quality.numerator,
                denominator: self.quality.denominator,
            }
        }
    }

    /// The buffers of Louvain, reused between solves.
    #[diplomat::opaque_mut]
    pub struct LouvainWorkspace(solvers::louvain::LouvainWorkspace);

    impl LouvainWorkspace {
        pub fn create() -> Box<LouvainWorkspace> {
            Box::new(LouvainWorkspace(solvers::louvain::LouvainWorkspace::new()))
        }

        /// Finds communities of `graph` by seeded Louvain, comparing gains exactly.
        /// Without `weights` it takes the simple graph underneath; with them, one
        /// non-negative weight per edge, every edge counts with its weight.
        pub fn solve(
            &mut self,
            graph: &Graph,
            weights: Option<&[i64]>,
            options: LouvainOptions,
        ) -> Result<Box<Communities>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let options = solvers::louvain::Options {
                    resolution: resolution(options.resolution)?,
                    seed: options.seed,
                };
                let instance = modularity_instance(&graph.0, weights)?;
                let found = self.0.solve(&instance, &options)?;
                Ok(Box::new(Communities::new(&found.labels, found.modularity)?))
            })
        }
    }

    /// The buffers of Leiden, reused between solves.
    #[diplomat::opaque_mut]
    pub struct LeidenWorkspace(solvers::leiden::LeidenWorkspace);

    impl LeidenWorkspace {
        pub fn create() -> Box<LeidenWorkspace> {
            Box::new(LeidenWorkspace(solvers::leiden::LeidenWorkspace::new()))
        }

        /// Finds connected communities of `graph` by seeded Leiden, with exact gains,
        /// reading the graph and the weights as `LouvainWorkspace::solve` does. A seed
        /// repeats its result on one platform, but not necessarily across platforms.
        pub fn solve(
            &mut self,
            graph: &Graph,
            weights: Option<&[i64]>,
            options: LeidenOptions,
        ) -> Result<Box<Communities>, NetworkError> {
            guarded(NetworkError::Panic, || {
                let options = solvers::leiden::Options {
                    objective: options.objective.into(),
                    resolution: resolution(options.resolution)?,
                    seed: options.seed,
                };
                let instance = modularity_instance(&graph.0, weights)?;
                let found = self.0.solve(&instance, &options)?;
                Ok(Box::new(Communities::new(&found.labels, found.quality)?))
            })
        }
    }
}
