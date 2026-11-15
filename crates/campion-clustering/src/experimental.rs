//! Clustering algorithms that are still being explored, behind the `experimental`
//! feature, which is never a default.
//!
//! They may change or disappear in any release, and no binding or facade feature reaches
//! them. Each has an entry at maturity `experimental` in `algorithms.toml`, which says
//! where it comes from.
//!
//! - [`e_means`] holds e-means, a mini-batch method with exponential moving averages.

pub mod e_means;
