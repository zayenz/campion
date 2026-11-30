//! Clustering of points, or of objects given by their dissimilarities, into groups.
//!
//! [`Points`] holds n points in d dimensions with `f32` or `f64` coordinates, and
//! [`PointsView`] the same over a borrowed buffer. A [`kmeans::Instance`] asks for k
//! clusters of least partition SSE, the sum of squared distances from each point to the
//! mean of its cluster. [`lloyd::solve`] finds a local optimum, and the instance's
//! checker confirms its cost from the labels alone:
//!
//! ```
//! use campion_clustering::kmeans::Instance;
//! use campion_clustering::{Points, lloyd};
//! use campion_core::{Limits, SolutionChecker};
//!
//! // Two pairs of points, one around (0, 0.5) and one around (10, 10.5).
//! let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2)?;
//! let instance = Instance::new(points.view(), 2)?;
//!
//! let report = lloyd::solve(&instance, lloyd::Options::default(), Limits::default())?;
//! let clustering = report.outcome.solution().unwrap();
//! assert_eq!(clustering.cost(), 1.0);
//! assert_eq!(instance.check(clustering), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - [`points`] holds the point sets and their validation.
//! - [`dissimilarity`] holds [`Dissimilarity`] matrices between objects, built from a
//!   caller's matrix or from points, and whether each is known to be a metric.
//! - [`kmeans`] holds the k-means instance, its result, the seeding methods and the
//!   checker.
//! - [`lloyd`] holds Lloyd's algorithm, and [`hamerly`] Hamerly's acceleration of it,
//!   which gives the same iterates with fewer distance computations.
//! - [`minibatch`] holds Sculley's mini-batch k-means, which trains on random batches
//!   of points.
//! - [`kmeans_1d`] holds the exact dynamic programme for one-dimensional points.
//! - [`kmedoids`] holds the k-medoids instance over a [`Dissimilarity`], its result,
//!   the initialisation methods and the checker, and [`fasterpam`] the FasterPAM swap
//!   search for it.
//! - [`kcenter`] holds the k-center instance over a [`Dissimilarity`], its result, the
//!   separation that certifies a lower bound in a metric and the checkers, and
//!   [`gonzalez`] Gonzalez's farthest-first traversal for it.
//! - [`dbscan`] holds DBSCAN over a [`Dissimilarity`], which labels each object with a
//!   cluster or as noise, its instance, its result and the checker.
//! - [`linkage`] holds single, complete, average and Ward linkage over a
//!   [`Dissimilarity`], which build dendrograms that cut into flat clusters, its
//!   instance, its result and the checker.
//! - [`brute_force`] holds the oracles that tests compare the algorithms with: every
//!   partition for k-means, every set of medoids for k-medoids and every set of centres
//!   for k-center.
//! - [`agreement`] compares two labellings of the same items by the adjusted Rand index,
//!   exactly, and normalised mutual information.
//! - [`formats`] reads and writes points and labels as text, reads `.fvecs`, `.bvecs`
//!   and `.fbin` vector files and writes `.fvecs`, and reads and writes OR-Library
//!   p-median files, read as dissimilarity matrices.
//! - `generators` holds seeded point and dissimilarity generators, behind the `generators` feature, and
//!   `runner` the `campion-runner` adapters, behind the `runner` feature.
//! - `experimental` holds algorithms that are still being explored, behind the
//!   `experimental` feature, which is never a default: `experimental::e_means`, the
//!   e-means mini-batch method.
//!
//! The `parallel` feature, off by default, runs the k-means assignment step of Lloyd,
//! Hamerly, mini-batch and e-means, and the building of dissimilarity matrices from
//! points, on rayon's current thread pool. Points go in chunks of a size that does not
//! depend on the threads, and the chunks' sums are combined in chunk order, so results
//! are bit for bit those of the serial build. A pool of one thread runs the serial code.
//!
//! Randomised methods take a `u64` seed and use the crate's own generator, so a seed
//! gives the same result on every platform and in every release.

pub mod agreement;
pub mod brute_force;
pub mod dbscan;
pub mod dissimilarity;
#[cfg(feature = "experimental")]
pub mod experimental;
pub mod fasterpam;
#[cfg(feature = "formats")]
pub mod formats;
#[cfg(feature = "generators")]
pub mod generators;
pub mod gonzalez;
pub mod hamerly;
pub mod kcenter;
pub mod kmeans;
pub mod kmeans_1d;
pub mod kmedoids;
pub mod linkage;
pub mod lloyd;
pub mod minibatch;
pub mod points;
mod random;
#[cfg(feature = "runner")]
pub mod runner;

pub use dissimilarity::{Dissimilarity, DissimilarityError, Distance};
pub use points::{Coordinate, Points, PointsError, PointsView};
