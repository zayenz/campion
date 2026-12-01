//! The `campion clustering` subcommands.

use std::num::{NonZeroU32, NonZeroUsize};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

#[cfg(feature = "clustering-experimental")]
use campion_clustering::experimental::e_means::{self, BatchSize, Epochs, PeakStep};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmedoids::{self, Initialisation};
use campion_clustering::linkage::Method;
use campion_clustering::runner::{
    BruteForce, Dbscan, FasterPamPmed, FasterPamPoints, GonzalezPmed, GonzalezPoints, Hamerly, KMeans1d,
    KMeansCertificate, Linkage, LinkageCertificate, Lloyd, MiniBatch, MiniBatchCertificate,
};
#[cfg(feature = "clustering-experimental")]
use campion_clustering::runner::{EMeans, EMeansCertificate};
use campion_clustering::{dbscan, fasterpam, gonzalez, kcenter, lloyd, minibatch};
use campion_core::Limits;
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, Subcommand, ValueEnum};

use crate::{Certificate, Cli, EXIT_CODES, parse_seconds, solve, solve_with_limits, spaced};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Split points into k clusters of least partition SSE, the sum of squared distances
    /// from each point to the mean of its cluster
    #[command(after_help = EXIT_CODES)]
    Kmeans(KMeansArgs),
    /// Choose k objects as medoids so that the sum of each object's dissimilarity to its
    /// nearest medoid is least, by FasterPAM
    #[command(after_help = EXIT_CODES)]
    Kmedoids(KMedoidsArgs),
    /// Choose k objects as centres so that the largest dissimilarity of an object to its
    /// nearest centre is small, by Gonzalez's farthest-first traversal, which is within
    /// twice the least on a metric
    #[command(after_help = EXIT_CODES)]
    Kcenter(KCenterArgs),
    /// Label each object with a cluster of densely packed objects, or as noise, by DBSCAN
    #[command(after_help = EXIT_CODES)]
    Dbscan(DbscanArgs),
    /// Merge points into a hierarchy of clusters by single, complete, average or Ward
    /// linkage, and optionally cut it into k flat clusters
    #[command(after_help = EXIT_CODES)]
    Linkage(LinkageArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Kmeans(args) => solve_kmeans(&args),
        Command::Kmedoids(args) => solve_kmedoids(&args),
        Command::Kcenter(args) => solve_kcenter(&args),
        Command::Dbscan(args) => solve(
            &Dbscan {
                eps: args.eps,
                min_points: args.min_points.get(),
            },
            &args.instance,
            args.json,
        ),
        Command::Linkage(args) => solve(
            &Linkage {
                method: args.method,
                clusters: args.clusters,
            },
            &args.instance,
            args.json,
        ),
    }
}

#[derive(Args)]
pub(crate) struct KMeansArgs {
    /// The points file: `.fvecs`, `.bvecs` or `.fbin` vectors, read as `f32` points, or
    /// for any other extension one point per line with its coordinates separated by
    /// spaces or tabs, read as `f64` points. It may be compressed as `.gz`, `.xz` or
    /// `.zst`
    instance: PathBuf,

    /// Read only the first COUNT points of the file
    #[arg(long, value_name = "COUNT")]
    rows: Option<NonZeroUsize>,

    /// The number of clusters
    #[arg(short = 'k', long)]
    clusters: NonZeroUsize,

    /// The algorithm to run. Lloyd finds a local optimum. Hamerly finds the same one
    /// with fewer distance computations. Minibatch trains on random batches of points,
    /// then labels every point with its nearest trained centroid. Kmeans-1d proves the optimum of points in one
    /// dimension by dynamic programming.
    #[cfg_attr(
        feature = "clustering-experimental",
        doc = "E-means, which is experimental, trains on shuffled batches for a budget of epochs,"
    )]
    #[cfg_attr(
        feature = "clustering-experimental",
        doc = "then labels every point with its nearest final centroid."
    )]
    /// Brute force tries every partition and proves the optimum, so it takes at most 12
    /// points
    #[arg(long, value_enum, default_value_t = KMeansAlgorithm::Lloyd)]
    algorithm: KMeansAlgorithm,

    /// The seed of the seeding and of any other random choices, by default 0
    #[arg(long)]
    seed: Option<u64>,

    /// How the seeded algorithms choose their initial centres: `uniform`, `k-means++` or
    /// `greedy-k-means++`, which is the default
    #[cfg_attr(
        feature = "clustering-experimental",
        doc = "except for e-means, which uses `uniform`"
    )]
    #[arg(long, value_name = "NAME")]
    seeding: Option<Seeding>,

    /// Start Lloyd or Hamerly from these points instead of seeding: one per cluster,
    /// counted from zero and separated by commas, such as `0,17,42`
    #[arg(long, value_name = "INDICES", value_delimiter = ',', conflicts_with_all = ["seed", "seeding"])]
    initial_centres: Option<Vec<usize>>,

    /// The most iterations Lloyd or Hamerly runs, by default 300, or the most batches
    /// Minibatch trains on, by default 100
    #[arg(long, value_name = "COUNT")]
    max_iterations: Option<NonZeroU32>,

    /// The points in each of Minibatch's batches, drawn with replacement, by default 1024
    #[cfg_attr(
        feature = "clustering-experimental",
        arg(
            help = "The points in each batch of Minibatch, drawn with replacement, by default 1024, \
                    or of e-means, by default from its scaling law"
        )
    )]
    #[arg(long, value_name = "COUNT")]
    batch_size: Option<NonZeroUsize>,

    /// The training budget of e-means in passes over the points, above zero and possibly
    /// fractional, such as 2.5. E-means needs it
    #[cfg(feature = "clustering-experimental")]
    #[arg(long, value_parser = parse_epochs)]
    epochs: Option<Epochs>,

    /// The step of e-means's first batch, in (0, 1], by default from its scaling law
    #[cfg(feature = "clustering-experimental")]
    #[arg(long, value_name = "STEP", value_parser = parse_peak_step)]
    peak_step: Option<PeakStep>,

    /// Stop the solve after this many seconds, with the best solution found
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum KMeansAlgorithm {
    Lloyd,
    Hamerly,
    #[value(name = "minibatch")]
    MiniBatch,
    #[value(name = "kmeans-1d")]
    KMeans1d,
    BruteForce,
    #[cfg(feature = "clustering-experimental")]
    #[value(name = "e-means")]
    EMeans,
}

fn solve_kmeans(args: &KMeansArgs) -> ExitCode {
    let limits = Limits {
        time: args.time_limit,
        ..Limits::default()
    };
    let clusters = args.clusters.get();
    let rows = args.rows;
    if args.batch_size.is_some() && !takes_batch_size(args.algorithm) {
        Cli::command()
            .error(ErrorKind::ArgumentConflict, BATCH_SIZE_CONFLICT)
            .exit();
    }
    let takes_initial_centres = matches!(args.algorithm, KMeansAlgorithm::Lloyd | KMeansAlgorithm::Hamerly);
    if args.initial_centres.is_some() && !takes_initial_centres {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--initial-centres applies only to lloyd and hamerly",
            )
            .exit();
    }
    #[cfg(feature = "clustering-experimental")]
    refuse_e_means_options(args);
    let defaults = lloyd::Options::default();
    let options = lloyd::Options {
        seeding: args.seeding.unwrap_or(defaults.seeding),
        seed: args.seed.unwrap_or(defaults.seed),
        max_iterations: args.max_iterations.or(defaults.max_iterations),
    };
    match args.algorithm {
        KMeansAlgorithm::Lloyd => solve_with_limits(
            &Lloyd {
                clusters,
                rows,
                options,
                initial_centres: args.initial_centres.clone(),
            },
            &args.instance,
            limits,
            args.json,
        ),
        KMeansAlgorithm::Hamerly => solve_with_limits(
            &Hamerly {
                clusters,
                rows,
                options,
                initial_centres: args.initial_centres.clone(),
            },
            &args.instance,
            limits,
            args.json,
        ),
        KMeansAlgorithm::MiniBatch => {
            let options = minibatch_options(args);
            solve_with_limits(
                &MiniBatch {
                    clusters,
                    rows,
                    options,
                },
                &args.instance,
                limits,
                args.json,
            )
        }
        KMeansAlgorithm::KMeans1d => {
            refuse_iteration_options(args);
            solve_with_limits(&KMeans1d { clusters, rows }, &args.instance, limits, args.json)
        }
        KMeansAlgorithm::BruteForce => {
            refuse_iteration_options(args);
            solve_with_limits(&BruteForce { clusters, rows }, &args.instance, limits, args.json)
        }
        #[cfg(feature = "clustering-experimental")]
        KMeansAlgorithm::EMeans => {
            let options = e_means_options(args);
            solve_with_limits(
                &EMeans {
                    clusters,
                    rows,
                    options,
                },
                &args.instance,
                limits,
                args.json,
            )
        }
    }
}

#[cfg(not(feature = "clustering-experimental"))]
const BATCH_SIZE_CONFLICT: &str = "--batch-size applies only to minibatch";
#[cfg(feature = "clustering-experimental")]
const BATCH_SIZE_CONFLICT: &str = "--batch-size applies only to minibatch and e-means";

#[cfg(not(feature = "clustering-experimental"))]
const ITERATION_OPTIONS_CONFLICT: &str =
    "--seed, --seeding and --max-iterations apply only to lloyd, hamerly and minibatch";
#[cfg(feature = "clustering-experimental")]
const ITERATION_OPTIONS_CONFLICT: &str =
    "--seed and --seeding apply only to lloyd, hamerly, minibatch and e-means, and --max-iterations to the first three";

/// Returns whether `algorithm` trains on batches of points, whose size `--batch-size`
/// sets.
fn takes_batch_size(algorithm: KMeansAlgorithm) -> bool {
    match algorithm {
        KMeansAlgorithm::MiniBatch => true,
        #[cfg(feature = "clustering-experimental")]
        KMeansAlgorithm::EMeans => true,
        KMeansAlgorithm::Lloyd | KMeansAlgorithm::Hamerly | KMeansAlgorithm::KMeans1d | KMeansAlgorithm::BruteForce => {
            false
        }
    }
}

/// Returns the options of mini-batch k-means that `args` give, with
/// [`minibatch::Options::default`] for any left out.
fn minibatch_options(args: &KMeansArgs) -> minibatch::Options {
    let defaults = minibatch::Options::default();
    minibatch::Options {
        seeding: args.seeding.unwrap_or(defaults.seeding),
        seed: args.seed.unwrap_or(defaults.seed),
        batch_size: args.batch_size.unwrap_or(defaults.batch_size),
        max_iterations: args.max_iterations.unwrap_or(defaults.max_iterations),
    }
}

/// Exits with a usage error if `args` give an option of the iterative algorithms, which
/// the exact ones do not take.
fn refuse_iteration_options(args: &KMeansArgs) {
    let has_iteration_option = args.seed.is_some() || args.seeding.is_some() || args.max_iterations.is_some();
    if has_iteration_option {
        Cli::command()
            .error(ErrorKind::ArgumentConflict, ITERATION_OPTIONS_CONFLICT)
            .exit();
    }
}

/// Returns the options of e-means that `args` give, with uniform seeding, as in the
/// reference code, and seed 0 for any left out, and the scaling laws for a batch size
/// or peak step left out. Exits with a usage error without `--epochs`, which has no
/// default, or with `--max-iterations`.
#[cfg(feature = "clustering-experimental")]
fn e_means_options(args: &KMeansArgs) -> e_means::Options {
    if args.max_iterations.is_some() {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--max-iterations does not apply to e-means, whose training --epochs bounds",
            )
            .exit();
    }
    let Some(epochs) = args.epochs else {
        Cli::command()
            .error(ErrorKind::MissingRequiredArgument, "e-means needs --epochs")
            .exit()
    };
    e_means::Options {
        seeding: args.seeding.unwrap_or(Seeding::Uniform),
        seed: args.seed.unwrap_or(0),
        epochs,
        batch_size: args.batch_size.map(BatchSize::from),
        peak_step: args.peak_step,
    }
}

/// Exits with a usage error if `args` give an option of e-means for another algorithm.
#[cfg(feature = "clustering-experimental")]
fn refuse_e_means_options(args: &KMeansArgs) {
    let is_e_means = matches!(args.algorithm, KMeansAlgorithm::EMeans);
    if !is_e_means && (args.epochs.is_some() || args.peak_step.is_some()) {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--epochs and --peak-step apply only to e-means",
            )
            .exit();
    }
}

/// Parses an epoch budget for e-means.
#[cfg(feature = "clustering-experimental")]
fn parse_epochs(text: &str) -> Result<Epochs, String> {
    Epochs::new(parse_number(text)?).map_err(|error| error.to_string())
}

/// Parses a peak step for e-means.
#[cfg(feature = "clustering-experimental")]
fn parse_peak_step(text: &str) -> Result<PeakStep, String> {
    PeakStep::new(parse_number(text)?).map_err(|error| error.to_string())
}

#[cfg(feature = "clustering-experimental")]
fn parse_number(text: &str) -> Result<f64, String> {
    text.parse().map_err(|_| format!("'{text}' is not a number"))
}

#[derive(Args)]
pub(crate) struct KMedoidsArgs {
    /// An OR-Library p-median file with the extension `.pmed`, whose dissimilarities are
    /// the graph's shortest distances, or a points or vector file as for `kmeans`, whose
    /// dissimilarities are the Euclidean distances between the points. It may be
    /// compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The number of clusters, which a points file needs. A p-median file gives its p
    /// unless this overrides it
    #[arg(short = 'k', long)]
    clusters: Option<NonZeroUsize>,

    /// How to choose the initial medoids: `build`, the default, or `random`
    #[arg(long, value_name = "NAME")]
    initialisation: Option<Initialisation>,

    /// The seed of a random initialisation, by default 0
    #[arg(long)]
    seed: Option<u64>,

    /// The most passes over the objects, by default 100
    #[arg(long, value_name = "COUNT")]
    max_iterations: Option<NonZeroU32>,

    /// Stop the solve after this many seconds, with the best solution found
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

fn solve_kmedoids(args: &KMedoidsArgs) -> ExitCode {
    let limits = Limits {
        time: args.time_limit,
        ..Limits::default()
    };
    let options = fasterpam_options(args);
    let clusters = args.clusters.map(NonZeroUsize::get);
    if campion_runner::instance_format(&args.instance).as_deref() == Some("pmed") {
        return solve_with_limits(&FasterPamPmed { clusters, options }, &args.instance, limits, args.json);
    }
    let Some(clusters) = clusters else {
        Cli::command()
            .error(ErrorKind::MissingRequiredArgument, "a points file needs -k")
            .exit()
    };
    solve_with_limits(
        &FasterPamPoints { clusters, options },
        &args.instance,
        limits,
        args.json,
    )
}

/// Returns the options of FasterPAM that `args` give, with
/// [`fasterpam::Options::default`] for any left out. Exits with a usage error for a seed
/// without a random initialisation.
fn fasterpam_options(args: &KMedoidsArgs) -> fasterpam::Options {
    let defaults = fasterpam::Options::default();
    let initialisation = args.initialisation.unwrap_or(defaults.initialisation);
    if args.seed.is_some() && initialisation != Initialisation::Random {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--seed applies only to --initialisation random",
            )
            .exit();
    }
    fasterpam::Options {
        initialisation,
        seed: args.seed.unwrap_or(defaults.seed),
        max_iterations: args.max_iterations.or(defaults.max_iterations),
    }
}

/// The medoids on one line and the labels on another.
impl Certificate for kmedoids::Clustering {
    fn summary(&self) -> String {
        format!("medoids: {}\nlabels: {}", spaced(&self.medoids), spaced(&self.labels))
    }
}

#[derive(Args)]
pub(crate) struct KCenterArgs {
    /// An OR-Library p-median file with the extension `.pmed`, or a points or vector file,
    /// as for `kmedoids`
    instance: PathBuf,

    /// The number of clusters, which a points file needs. A p-median file gives its p
    /// unless this overrides it
    #[arg(short = 'k', long)]
    clusters: Option<NonZeroUsize>,

    /// The object to make the first centre, counted from zero, by default 0
    #[arg(long, value_name = "OBJECT", conflicts_with = "seed")]
    start: Option<usize>,

    /// Draw the first centre at random from this seed instead
    #[arg(long)]
    seed: Option<u64>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

fn solve_kcenter(args: &KCenterArgs) -> ExitCode {
    let start = match (args.start, args.seed) {
        (_, Some(seed)) => gonzalez::Start::Random { seed },
        (Some(object), None) => gonzalez::Start::Object(object),
        (None, None) => gonzalez::Start::default(),
    };
    let options = gonzalez::Options { start };
    let clusters = args.clusters.map(NonZeroUsize::get);
    if campion_runner::instance_format(&args.instance).as_deref() == Some("pmed") {
        return solve(&GonzalezPmed { clusters, options }, &args.instance, args.json);
    }
    let Some(clusters) = clusters else {
        Cli::command()
            .error(ErrorKind::MissingRequiredArgument, "a points file needs -k")
            .exit()
    };
    solve(&GonzalezPoints { clusters, options }, &args.instance, args.json)
}

/// The centres on one line and the labels on another.
impl Certificate for kcenter::Clustering {
    fn summary(&self) -> String {
        format!("centres: {}\nlabels: {}", spaced(&self.centres), spaced(&self.labels))
    }
}

#[derive(Args)]
pub(crate) struct DbscanArgs {
    /// An OR-Library p-median file with the extension `.pmed`, whose p is ignored, or a
    /// points or vector file, whose dissimilarities are the Euclidean distances between
    /// the points. Points in two dimensions find their neighbours with an R-tree rather
    /// than a matrix, with the same labels
    instance: PathBuf,

    /// The radius of a neighbourhood: objects at most this dissimilarity apart are
    /// neighbours. A p-median file's integer dissimilarities compare with its floor
    #[arg(long, value_parser = parse_eps)]
    eps: f64,

    /// The least number of objects within eps of a core object, itself included
    #[arg(long, value_name = "COUNT")]
    min_points: NonZeroUsize,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

fn parse_eps(text: &str) -> Result<f64, String> {
    let eps: f64 = text.parse().map_err(|_| format!("'{text}' is not a number"))?;
    if eps.is_nan() || eps < 0.0 {
        return Err(format!("eps '{text}' is negative or not a number"));
    }
    Ok(eps)
}

/// The labels on one line, with `noise` for a noise object.
impl Certificate for dbscan::Clustering {
    fn summary(&self) -> String {
        let labels: Vec<String> = self
            .labels
            .iter()
            .map(|label| label.map_or_else(|| "noise".to_owned(), |label| label.to_string()))
            .collect();
        format!("labels: {}", labels.join(" "))
    }
}

#[derive(Args)]
pub(crate) struct LinkageArgs {
    /// A points or vector file, whose dissimilarities are the Euclidean distances between
    /// the points, squared for Ward linkage
    instance: PathBuf,

    /// The linkage: `single`, `complete`, `average` or `ward`
    #[arg(long, value_name = "NAME")]
    method: Method,

    /// Cut the hierarchy into this many flat clusters and print each point's cluster
    #[arg(short = 'k', long)]
    clusters: Option<NonZeroUsize>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

/// The merges on one line, each as its two children, height and size, separated by
/// semicolons, then the labels of the cut, if any, on another.
impl Certificate for LinkageCertificate {
    fn summary(&self) -> String {
        let merges: Vec<String> = self
            .dendrogram
            .merges
            .iter()
            .map(|merge| format!("{} {} {} {}", merge.first, merge.second, merge.height, merge.size))
            .collect();
        let merges = format!("merges: {}", merges.join("; "));
        match &self.labels {
            Some(labels) => format!("{merges}\nlabels: {}", spaced(labels)),
            None => merges,
        }
    }
}

/// The labels on one line and the centroids on another, separated by semicolons.
impl Certificate for KMeansCertificate {
    fn summary(&self) -> String {
        let centroids: Vec<String> = self.centroids.iter().map(|centroid| spaced(centroid)).collect();
        format!("labels: {}\ncentroids: {}", spaced(&self.labels), centroids.join("; "))
    }
}

/// The labels and centroids as for [`KMeansCertificate`], then the training batches and
/// rows on one line and the rows of the final assignment pass on another.
impl Certificate for MiniBatchCertificate {
    fn summary(&self) -> String {
        format!(
            "{}\ntraining: {} batches, {} rows\nfinal pass: {} rows",
            self.clustering.summary(),
            self.training.batches,
            self.training.rows,
            self.final_pass.rows
        )
    }
}

/// The labels and centroids as for [`KMeansCertificate`], then the training batches,
/// rows and epochs on one line and the rows of the final assignment pass on another.
#[cfg(feature = "clustering-experimental")]
impl Certificate for EMeansCertificate {
    fn summary(&self) -> String {
        format!(
            "{}\ntraining: {} batches, {} rows, {} epochs\nfinal pass: {} rows",
            self.clustering.summary(),
            self.training.batches,
            self.training.rows,
            self.training.epochs,
            self.final_pass.rows
        )
    }
}
