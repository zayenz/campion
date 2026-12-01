//! The generator sources of the clustering family, the ground truth that its k-means runs
//! are compared with, and the tests of its manifests.

use campion_clustering::agreement::{adjusted_rand_index, normalised_mutual_information};
use campion_clustering::formats::{Pmed, read_labels, read_points, write_pmed, write_points};
use campion_clustering::generators::{
    GaussianMixture, LineClusters, line_clusters, noisy_gaussian_mixture, random_dissimilarity,
};
#[cfg(feature = "clustering-experimental")]
use campion_clustering::runner::EMeansCertificate;
use campion_clustering::runner::{KMeansCertificate, MiniBatchCertificate, PointSet};
use campion_clustering::{Coordinate, Points, PointsView};
use serde::{Deserialize, Serialize};

/// The seed and parameters of a
/// [`gaussian_mixture`](campion_clustering::generators::gaussian_mixture) point set, optionally followed by
/// `noise` uniform points, as [`noisy_gaussian_mixture`] draws them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGaussianMixture {
    seed: u64,
    points: usize,
    dimension: usize,
    clusters: usize,
    centre_range: f64,
    deviation: f64,
    #[serde(default)]
    noise: usize,
}

impl GeneratedGaussianMixture {
    /// Generates the points and returns their points file, or the reason the parameters
    /// give no points.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let points = self.points()?;
        let mut file = Vec::new();
        write_points(points.view(), &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn points(&self) -> Result<Points<f64>, String> {
        let mixture = GaussianMixture {
            points: self.points,
            dimension: self.dimension,
            clusters: self.clusters,
            centre_range: self.centre_range,
            deviation: self.deviation,
            seed: self.seed,
        };
        noisy_gaussian_mixture(&mixture, self.noise).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`line_clusters`] point set.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedLineClusters {
    seed: u64,
    points: usize,
    clusters: usize,
    spacing: u32,
    spread: u32,
    offset: f64,
}

impl GeneratedLineClusters {
    /// Generates the points and returns their points file, as
    /// [`GeneratedGaussianMixture::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let points = self.points()?;
        let mut file = Vec::new();
        write_points(points.view(), &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn points(&self) -> Result<Points<f64>, String> {
        let line = LineClusters {
            points: self.points,
            clusters: self.clusters,
            spacing: self.spacing,
            spread: self.spread,
            offset: self.offset,
            seed: self.seed,
        };
        line_clusters(&line).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`random_dissimilarity`] matrix, with the p of the
/// p-median file it becomes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRandomDissimilarity {
    seed: u64,
    objects: usize,
    max_dissimilarity: i64,
    medians: usize,
}

impl GeneratedRandomDissimilarity {
    /// Generates the matrix and returns it as a p-median file of the complete graph whose
    /// edge weights are its entries, or the reason the parameters give no matrix.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let dissimilarity =
            random_dissimilarity(self.objects, self.max_dissimilarity, self.seed).map_err(|error| error.to_string())?;
        let pmed = Pmed {
            dissimilarity,
            medians: self.medians,
        };
        let mut file = Vec::new();
        write_pmed(&pmed, &mut file).expect("a vector cannot fail");
        Ok(file)
    }
}

/// The ground truth of an entry's points, with which `campion-bench` compares the labels of
/// each k-means run, in an entry's optional `ground_truth` table:
///
/// ```toml
/// ground_truth = { centroids = { url = "https://cs.uef.fi/sipu/datasets/unbalance-gt.txt", sha256 = "..." } }
/// ```
///
/// The file is fetched into the cache and checked against its `sha256`, as an instance
/// file is, and it is never committed.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroundTruth {
    /// A clustering file, one label per line counted from zero, with a label for each
    /// point that the run reads.
    Labels(TruthFile),
    /// A points file of the true centroids, in the points' dimension. Each point's true
    /// cluster is that of its nearest centroid by Euclidean distance, the first on a tie,
    /// as Fränti's sets give their ground truth.
    Centroids(TruthFile),
}

impl GroundTruth {
    /// Returns where the ground truth's file comes from.
    pub fn file(&self) -> &TruthFile {
        match self {
            Self::Labels(file) | Self::Centroids(file) => file,
        }
    }

    /// Returns the true cluster of each of `points`, from the bytes of the ground
    /// truth's file, or why the file does not fit the points.
    pub fn labels(&self, points: &PointSet, file: &[u8]) -> Result<Vec<usize>, String> {
        let point_count = match points {
            PointSet::F64(points) => points.view().point_count(),
            PointSet::F32(points) => points.view().point_count(),
        };
        match self {
            Self::Labels(_) => {
                let labels = read_labels(file).map_err(|error| format!("its labels file, {error}"))?;
                if labels.len() != point_count {
                    return Err(format!("it has {} labels for {point_count} points", labels.len()));
                }
                Ok(labels)
            }
            Self::Centroids(_) => {
                let centroids = read_points(file).map_err(|error| format!("its centroids file, {error}"))?;
                match points {
                    PointSet::F64(points) => nearest_centroids(points.view(), &centroids),
                    PointSet::F32(points) => nearest_centroids(points.view(), &centroids),
                }
            }
        }
    }
}

/// A ground-truth file that `curl` fetches, and its checksum.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruthFile {
    /// A URL of the file.
    pub url: String,
    /// The lower-case hex SHA-256 of the file as fetched.
    pub sha256: String,
}

/// Returns the index of the centroid nearest each point, the first on a tie, or why the
/// centroids do not fit the points.
fn nearest_centroids<T: Coordinate>(points: PointsView<'_, T>, centroids: &Points<f64>) -> Result<Vec<usize>, String> {
    let centroids = centroids.view();
    if centroids.dimension() != points.dimension() {
        return Err(format!(
            "its centroids have {} coordinates, but the points have {}",
            centroids.dimension(),
            points.dimension()
        ));
    }
    let squared_distance = |point: &[T], centroid: &[f64]| -> f64 {
        let differences = point.iter().zip(centroid).map(|(&x, &centre)| x.to_f64() - centre);
        differences.map(|difference| difference * difference).sum()
    };
    let nearest = |point: &[T]| {
        (0..centroids.point_count())
            .map(|index| (index, squared_distance(point, centroids.point(index))))
            .min_by(|(_, first), (_, second)| first.total_cmp(second))
            .map(|(index, _)| index)
            .expect("a points file holds at least one centroid")
    };
    Ok((0..points.point_count())
        .map(|index| nearest(points.point(index)))
        .collect())
}

/// A k-means certificate, whose labels a run compares with ground truth.
pub trait Labelled {
    /// Returns the cluster of each point.
    fn labels(&self) -> &[usize];
}

impl Labelled for KMeansCertificate {
    fn labels(&self) -> &[usize] {
        &self.labels
    }
}

impl Labelled for MiniBatchCertificate {
    fn labels(&self) -> &[usize] {
        &self.clustering.labels
    }
}

#[cfg(feature = "clustering-experimental")]
impl Labelled for EMeansCertificate {
    fn labels(&self) -> &[usize] {
        &self.clustering.labels
    }
}

/// How a run's labels agree with the ground truth, as its bench record holds it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Agreement {
    /// The adjusted Rand index, from its exact value.
    pub ari: f64,
    /// The normalised mutual information.
    pub nmi: f64,
}

impl Agreement {
    /// Compares the labels a run `found` with the `truth`, which label the same points.
    pub fn between(truth: &[usize], found: &[usize]) -> Result<Self, String> {
        let ari = adjusted_rand_index(truth, found).map_err(|error| error.to_string())?;
        let nmi = normalised_mutual_information(truth, found).map_err(|error| error.to_string())?;
        Ok(Self { ari: ari.to_f64(), nmi })
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_clustering::brute_force::{MAX_POINTS, solve_kcenter};
    use campion_clustering::formats::read_pmed;
    use campion_clustering::kmeans::{Clustering, Instance as ClusteringInstance};
    use campion_clustering::linkage::Method;
    use campion_clustering::runner::{DbscanObjects, KMeansCertificate, PointSet};
    use campion_clustering::{dbscan, kcenter, linkage};
    use campion_core::{Bound, Limits, Solution, SolutionChecker, Status};
    use campion_runner::{Adapter, CostValue, run};

    use super::*;
    use crate::cache::Cache;
    use crate::known::Known;
    use crate::manifest::{Entry, Manifest, Source};
    use crate::options::Options;

    #[test]
    fn the_lloyd_manifest_holds_checked_results() {
        assert_clustering_manifest_holds("clustering-lloyd", crate::lloyd_adapter, |_, _, _| {});
    }

    #[test]
    fn the_hamerly_manifest_holds_checked_results() {
        let lloyd_agrees = |entry: &Entry, points: &Points<f64>, cost: f64| {
            let lloyd = crate::lloyd_adapter(&entry.options).unwrap();
            let report = lloyd.solve(&PointSet::F64(points.clone()), Limits::default()).unwrap();
            assert_eq!(report.outcome.solution().unwrap().cost(), cost, "{}", entry.name);
        };
        assert_clustering_manifest_holds("clustering-hamerly", crate::hamerly_adapter, lloyd_agrees);
    }

    #[test]
    fn the_minibatch_manifest_holds_checked_results() {
        assert_clustering_manifest_holds("clustering-minibatch", crate::minibatch_adapter, |_, _, _| {});
    }

    #[test]
    #[cfg(feature = "clustering-experimental")]
    fn the_e_means_manifest_holds_checked_results() {
        assert_clustering_manifest_holds("clustering-e-means", crate::e_means_adapter, |_, _, _| {});
    }

    #[test]
    fn the_kmeans_brute_force_manifest_holds_checked_results() {
        let lloyd_is_never_below = |entry: &Entry, points: &Points<f64>, optimum: f64| {
            let lloyd = crate::lloyd_adapter(&entry.options).unwrap();
            let report = lloyd.solve(&PointSet::F64(points.clone()), Limits::default()).unwrap();
            let cost = report.outcome.solution().unwrap().cost();
            // Both costs come from the same SSE computation, so they compare exactly.
            assert!(cost >= optimum, "{}: Lloyd's {cost} is below {optimum}", entry.name);
        };
        assert_clustering_manifest_holds(
            "clustering-brute-force",
            crate::kmeans_brute_force_adapter,
            lloyd_is_never_below,
        );
    }

    #[test]
    fn the_kmeans_1d_manifest_holds_checked_results() {
        let oracle_checks = std::cell::Cell::new(0);
        let oracle_agrees = |entry: &Entry, points: &Points<f64>, optimum: f64| {
            if points.view().point_count() > MAX_POINTS {
                let lloyd = crate::lloyd_adapter(&entry.options).unwrap();
                let report = lloyd.solve(&PointSet::F64(points.clone()), Limits::default()).unwrap();
                let cost = report.outcome.solution().unwrap().cost();
                // The checker's rounding may rank two optimal partitions apart.
                let slack = 1e-9 * optimum;
                assert!(
                    cost >= optimum - slack,
                    "{}: Lloyd's {cost} is below {optimum}",
                    entry.name
                );
                return;
            }
            let oracle = crate::kmeans_brute_force_adapter(&entry.options).unwrap();
            let report = oracle.solve(&PointSet::F64(points.clone()), Limits::default()).unwrap();
            assert_eq!(report.outcome.status(), Status::Optimal, "{}", entry.name);
            // Both costs come from the same SSE computation, and the oracle tries the
            // DP's partition among all others.
            assert_eq!(report.outcome.solution().unwrap().cost(), optimum, "{}", entry.name);
            oracle_checks.set(oracle_checks.get() + 1);
        };
        assert_clustering_manifest_holds("clustering-kmeans-1d", crate::kmeans_1d_adapter, oracle_agrees);
        assert!(oracle_checks.get() > 0);
    }

    /// Runs the generated entries of the Gonzalez manifest, whose pmed entries are fetched
    /// only. Asserts that no result contradicts its known value, that the k-center
    /// checker accepts the clustering and the separation's bound, that the known value is
    /// the oracle's optimum, and that the radius is at most twice it.
    #[test]
    fn the_gonzalez_manifest_holds_checked_results() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/clustering-gonzalez.toml");
        let manifest = Manifest::load(&path).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-clustering-gonzalez-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut generated = 0;

        for entry in &manifest.instances {
            let adapter = crate::gonzalez_adapter(&entry.options).unwrap();
            assert_eq!(manifest.solver, adapter.solver().id);
            if matches!(entry.source, Source::Url(_)) {
                continue;
            }
            generated += 1;
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let pmed = read_pmed(&fs::read(&file).unwrap()).unwrap();
            let instance = kcenter::Instance::new(&pmed.dissimilarity, pmed.medians).unwrap();
            let recorded = record.solution.unwrap();
            let CostValue::Integer(radius) = recorded.cost else {
                panic!("{} has no integer radius", entry.name);
            };
            let radius = i64::try_from(radius).expect("an i64 run records i64 costs");
            let solution = Solution::new(recorded.certificate, radius).unwrap();
            assert_eq!(instance.check(&solution), Ok(()), "{}", entry.name);
            let Some(CostValue::Integer(value)) = record.bound else {
                panic!("{} has no integer bound", entry.name);
            };
            let value = i64::try_from(value).expect("an i64 run records i64 costs");
            let bound = Bound {
                value,
                witness: record.witness.unwrap(),
            };
            assert_eq!(instance.check_bound(&bound), Ok(()), "{}", entry.name);

            let oracle = solve_kcenter(&instance, Limits::default()).unwrap();
            assert_eq!(oracle.outcome.status(), Status::Optimal, "{}", entry.name);
            let optimum = oracle.outcome.bound().unwrap();
            assert_eq!(known_value(known), optimum as f64, "{}", entry.name);
            assert!(
                radius <= 2 * optimum,
                "{}: {radius} is above twice {optimum}",
                entry.name
            );
        }
        assert!(generated > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Runs every entry of the DBSCAN manifest, all generated. Asserts that no result
    /// contradicts its known value, and that the DBSCAN checker accepts each recorded
    /// labelling with its noise count.
    #[test]
    fn the_dbscan_manifest_holds_checked_results() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/clustering-dbscan.toml");
        let manifest = Manifest::load(&path).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-clustering-dbscan-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let adapter = crate::dbscan_adapter(&entry.options).unwrap();
            assert_eq!(manifest.solver, adapter.solver().id);
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let recorded = record.solution.unwrap();
            let CostValue::Integer(noise) = recorded.cost else {
                panic!("{} has no integer noise count", entry.name);
            };
            let noise = i64::try_from(noise).expect("an i64 run records i64 costs");
            let solution = Solution::new(recorded.certificate, noise).unwrap();
            let format = campion_runner::instance_format(&file).unwrap();
            let checked = match adapter.read(&format, &fs::read(&file).unwrap()).unwrap() {
                DbscanObjects::Integer(matrix) => {
                    let eps = adapter.eps.floor() as i64;
                    dbscan::Instance::new(&matrix, eps, adapter.min_points)
                        .unwrap()
                        .check(&solution)
                }
                DbscanObjects::Real(matrix) => dbscan::Instance::new(&matrix, adapter.eps, adapter.min_points)
                    .unwrap()
                    .check(&solution),
                DbscanObjects::Plane(PointSet::F64(points)) => {
                    dbscan::PlaneInstance::new(points.view(), adapter.eps, adapter.min_points)
                        .unwrap()
                        .check(&solution)
                }
                DbscanObjects::Plane(PointSet::F32(points)) => {
                    dbscan::PlaneInstance::new(points.view(), adapter.eps, adapter.min_points)
                        .unwrap()
                        .check(&solution)
                }
            };
            assert_eq!(checked, Ok(()), "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Runs every entry of the linkage manifest, all generated. Asserts that no result
    /// contradicts its known value, that a known value is an optimum exactly for single
    /// linkage, that the linkage checker accepts each recorded dendrogram with its height
    /// sum, and that recorded labels are the dendrogram's cut.
    #[test]
    fn the_linkage_manifest_holds_checked_results() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/clustering-linkage.toml");
        let manifest = Manifest::load(&path).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-clustering-linkage-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let adapter = crate::linkage_adapter(&entry.options).unwrap();
            assert_eq!(manifest.solver, adapter.solver().id);
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);
            assert_eq!(
                matches!(known, Known::Optimum(_)),
                adapter.method == Method::Single,
                "{}",
                entry.name
            );

            let recorded = record.solution.unwrap();
            let CostValue::Float(cost) = recorded.cost else {
                panic!("{} has no float height sum", entry.name);
            };
            let format = campion_runner::instance_format(&file).unwrap();
            let matrix = adapter.read(&format, &fs::read(&file).unwrap()).unwrap();
            let instance = linkage::Instance::new(&matrix, adapter.method).unwrap();
            let dendrogram = recorded.certificate.dendrogram;
            let expected_labels = adapter.clusters.map(|clusters| dendrogram.cut(clusters.get()).unwrap());
            assert_eq!(recorded.certificate.labels, expected_labels, "{}", entry.name);
            let solution = Solution::new(dendrogram, cost).unwrap();
            assert_eq!(instance.check(&solution), Ok(()), "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Runs every entry of the clustering manifest `name` with the adapter that `build`
    /// makes from its options. Asserts that no result contradicts its known value and
    /// that the checker gives each certificate's labels the recorded cost. For a
    /// Gaussian mixture, it also asserts that the known value is the partition SSE of
    /// the generating components. Then passes the entry, its points and the recorded
    /// cost to `check_entry`.
    fn assert_clustering_manifest_holds<A>(
        name: &str,
        build: impl Fn(&Options) -> Result<A, String>,
        check_entry: impl Fn(&Entry, &Points<f64>, f64),
    ) where
        A: Adapter,
        A::Assignment: Into<KMeansCertificate>,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let adapter = build(&entry.options).unwrap();
            assert_eq!(manifest.solver, adapter.solver().id);
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            // The checksum ties these points to the file.
            let (points, clusters) = match &entry.source {
                Source::GaussianMixture(generator) => (generator.points().unwrap(), generator.clusters),
                Source::LineClusters(generator) => (generator.points().unwrap(), generator.clusters),
                _ => panic!("{} is not generated points", entry.name),
            };
            assert_eq!(
                record.solver.configuration["clusters"],
                clusters.to_string(),
                "{}",
                entry.name
            );
            let instance = ClusteringInstance::new(points.view(), clusters).unwrap();
            let solution = record.solution.unwrap();
            let CostValue::Float(cost) = solution.cost else {
                panic!("{} has no finite cost", entry.name);
            };
            let certificate: KMeansCertificate = solution.certificate.into();
            let found = Clustering {
                labels: certificate.labels,
                centroids: certificate.centroids.concat(),
            };
            assert_eq!(instance.recompute_cost(&found), Ok(cost), "{}", entry.name);

            if let Source::GaussianMixture(generator) = &entry.source {
                let components = Clustering {
                    labels: (0..generator.points).map(|point| point % clusters).collect(),
                    centroids: vec![0.0; clusters * generator.dimension],
                };
                let component_sse = instance.recompute_cost(&components).unwrap();
                let difference = (known_value(known) - component_sse).abs();
                assert!(
                    difference <= 1e-9 * component_sse,
                    "{}: {known} is not {component_sse}",
                    entry.name
                );
            }

            check_entry(entry, &points, cost);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns the value of `known` as the nearest `f64`, from its text in a manifest.
    fn known_value(known: &Known) -> f64 {
        let manifest_form = serde_json::to_value(known).unwrap();
        let (_, text) = manifest_form.as_object().unwrap().iter().next().unwrap();
        text.as_str().unwrap().parse().unwrap()
    }
}
