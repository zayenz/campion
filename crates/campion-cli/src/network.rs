//! The `campion network` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;

use campion_graph::{NodeId, Ratio};
use campion_network::modularity::Objective;
use campion_network::pagerank::Dangling;
use campion_network::runner::{
    BetweennessCertificate, Brandes, ClosenessCertificate, ClosenessSearch, CommunityCertificate, DiameterCertificate,
    EigenvectorCertificate, HitsCertificate, HitsIteration, Ifub, KatzCertificate, KatzIteration, Leiden, Louvain,
    PageRankCertificate, PowerIteration, ShiftedPowerIteration, TakesKosters,
};
use clap::{Args, Subcommand, ValueEnum};

use crate::{Certificate, EXIT_CODES, GraphFileArgs, solve, spaced};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Find the diameter, the largest distance from one node to another, of a connected
    /// graph by iFUB, or of a strongly connected digraph by a search from every node, with
    /// two nodes that far apart, counted from zero, and the number of searches it ran. A
    /// distance counts edges, ignoring self-loops and counting parallel edges once, or with
    /// `--weighted` sums weights, taking the lightest parallel edge
    #[command(after_help = EXIT_CODES)]
    Diameter(DistanceArgs),
    /// Find each node's eccentricity, its largest distance to another node, counted from
    /// zero, of a connected graph by Takes-Kosters bounding, or of a strongly connected
    /// digraph by a search from every node. The cost is the diameter, the largest
    /// eccentricity. Distances are counted as for `campion network diameter`
    #[command(after_help = EXIT_CODES)]
    Eccentricity(DistanceArgs),
    /// Find each node's closeness, from the distances to it, with the Wasserman-Faust
    /// correction for the nodes that do not reach it, as an exact rational and an f64, or
    /// with `--harmonic` the sum of 1/d over those distances, by a search from every node.
    /// A digraph takes incoming distances. The cost is the sum of every finite distance
    /// from one node to another. Distances are counted as for `campion network diameter`
    #[command(after_help = EXIT_CODES)]
    Closeness(ClosenessArgs),
    /// Find each node's unnormalised betweenness, the sum over pairs of other nodes of the
    /// share of shortest paths between them that pass through it, by Brandes' algorithm
    /// with exact path counts, and with `--edges` each edge's too, in input order. Each of
    /// parallel edges as light as the lightest carries their pair's value, and a self-loop
    /// 0. A graph counts each unordered pair once. The cost is the largest node
    /// betweenness with three decimal digits. A path count beyond 128 bits is an error.
    /// Distances are counted as for `campion network diameter`
    #[command(after_help = EXIT_CODES)]
    Betweenness(BetweennessArgs),
    /// Find each node's PageRank score by power iteration, with the residual that bounds
    /// the scores' error. The cost is the iteration count, a summary, so the status is
    /// feasible, and the output says whether the scores converged before the iteration
    /// limit. Every link counts, self-loops and parallel edges included
    #[command(after_help = EXIT_CODES)]
    Pagerank(PageRankArgs),
    /// Find each node's eigenvector centrality in a connected graph by power iteration on
    /// A + I, which converges on bipartite graphs too, with its eigenvalue and the residual
    /// of the pair. The cost is the iteration count, a summary, so the status is feasible,
    /// and the output says whether the centrality converged before the iteration limit.
    /// Every link counts, self-loops and parallel edges included
    #[command(after_help = EXIT_CODES)]
    Eigenvector(GraphFileArgs),
    /// Find each node's unnormalised Katz centrality x = αAᵀx + β1 by fixed-point
    /// iteration, with its residual, and the error bound it gives when alpha times the
    /// largest in-degree is below 1. The cost is the iteration count. An alpha at which the
    /// iteration does not converge is an error. Every link counts, self-loops and parallel
    /// edges included
    #[command(after_help = EXIT_CODES)]
    Katz(KatzArgs),
    /// Find each node's HITS hub and authority score by power iteration on AᵀA, each
    /// summing to 1, with their eigenvalue and the residual of each. The cost is the
    /// iteration count. A graph on which they are not unique, such as a connected
    /// bipartite graph, and an iteration that does not converge are errors. Every link
    /// counts, self-loops and parallel edges included
    #[command(after_help = EXIT_CODES)]
    Hits(LinkFileArgs),
    /// Find communities by seeded Louvain, which moves single nodes and then merged
    /// communities while that raises the modularity, and ends where no single node can
    /// move to raise it. Each node's community is counted from zero, numbered in order of
    /// its lowest node. The cost is the modularity scaled by q·4m² for resolution p/q and
    /// m edges, an exact integer, printed with the scale q·4m², so the modularity is
    /// exactly cost / scale. The status is feasible, since Louvain is a heuristic. The
    /// graph's simple graph counts, without self-loops and with parallel edges once
    #[command(after_help = EXIT_CODES)]
    Louvain(LouvainArgs),
    /// Find connected communities by seeded Leiden, which moves single nodes, refines each
    /// community into well-connected subcommunities and merges those, while that raises
    /// the modularity, or with `--cpm` the constant Potts model, and ends where no single
    /// node can move to raise it. Each node's community is counted from zero, numbered in
    /// order of its lowest node. The cost is the modularity scaled by q·4m², or the CPM
    /// quality scaled by q, for resolution p/q and m edges, an exact integer, printed with
    /// its scale, so the quality is exactly cost / scale. The status is feasible, since
    /// Leiden is a heuristic. The graph's simple graph counts, without self-loops and with
    /// parallel edges once
    #[command(after_help = EXIT_CODES)]
    Leiden(LeidenArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Diameter(args) => solve(
            &Ifub {
                weighted: args.weighted,
            },
            &args.instance,
            args.json,
        ),
        Command::Eccentricity(args) => solve(
            &TakesKosters {
                weighted: args.weighted,
            },
            &args.instance,
            args.json,
        ),
        Command::Closeness(args) => solve(
            &ClosenessSearch {
                weighted: args.distance.weighted,
                harmonic: args.harmonic,
            },
            &args.distance.instance,
            args.distance.json,
        ),
        Command::Betweenness(args) => solve(
            &Brandes {
                weighted: args.distance.weighted,
                edges: args.edges,
            },
            &args.distance.instance,
            args.distance.json,
        ),
        Command::Pagerank(args) => {
            let adapter = PowerIteration {
                alpha: args.alpha,
                dangling: match args.dangling {
                    DanglingPolicy::Personalisation => Dangling::Personalisation,
                    DanglingPolicy::Uniform => Dangling::Uniform,
                },
                personalised: args.personalise.iter().map(|&node| NodeId::new(node - 1)).collect(),
            };
            solve(&adapter, &args.instance, args.json)
        }
        Command::Eigenvector(args) => solve(&ShiftedPowerIteration, &args.instance, args.json),
        Command::Katz(args) => {
            let adapter = KatzIteration {
                alpha: args.alpha,
                beta: args.beta,
            };
            solve(&adapter, &args.instance, args.json)
        }
        Command::Hits(args) => solve(&HitsIteration, &args.instance, args.json),
        Command::Louvain(args) => {
            let adapter = Louvain {
                resolution: args.resolution,
                seed: args.seed,
            };
            solve(&adapter, &args.instance, args.json)
        }
        Command::Leiden(args) => {
            let adapter = Leiden {
                objective: if args.cpm {
                    Objective::Cpm
                } else {
                    Objective::Modularity
                },
                resolution: args.resolution,
                seed: args.seed,
            };
            solve(&adapter, &args.instance, args.json)
        }
    }
}

#[derive(Args)]
pub(crate) struct DistanceArgs {
    /// The graph file, which may be compressed as `.gz`, `.xz` or `.zst`. A DIMACS `p sp`
    /// file is a digraph. Any other file is a graph: another `p` line makes it DIMACS
    /// `p edge` and a `%%MatrixMarket` banner Matrix Market, and otherwise the extension
    /// decides: `.txt`, `.edges`, `.el` and `.tsv` are edge lists, `.graph` and `.metis`
    /// METIS and `.mtx` Matrix Market. Only DIMACS, METIS and `integer` Matrix Market
    /// files carry weights
    instance: PathBuf,

    /// Use each edge's weight as its length, rather than counting edges. A weight must be
    /// a positive, finite integer, small enough that no distance can overflow
    #[arg(long)]
    weighted: bool,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct ClosenessArgs {
    #[command(flatten)]
    distance: DistanceArgs,

    /// Find the harmonic closeness rather than the closeness
    #[arg(long)]
    harmonic: bool,
}

#[derive(Args)]
pub(crate) struct BetweennessArgs {
    #[command(flatten)]
    distance: DistanceArgs,

    /// Find each edge's betweenness as well as each node's
    #[arg(long)]
    edges: bool,
}

#[derive(Args)]
pub(crate) struct PageRankArgs {
    /// The graph file, which may be compressed as `.gz`, `.xz` or `.zst`. A DIMACS `p sp`
    /// file is a digraph. Any other file is a graph, whose edges link both ways, and its
    /// layout is decided as for `campion network diameter`: another `p` line makes it
    /// DIMACS `p edge`, a `%%MatrixMarket` banner Matrix Market, and otherwise the
    /// extension decides. Its weights are ignored
    instance: PathBuf,

    /// The probability of following a link rather than jumping, strictly between 0 and 1
    #[arg(long, default_value_t = 0.85)]
    alpha: f64,

    /// Where a node without out-links sends its score: along the personalisation, as
    /// NetworkX does, or uniformly to every node
    #[arg(long, value_enum, default_value_t = DanglingPolicy::Personalisation)]
    dangling: DanglingPolicy,

    /// Jump only to these nodes, numbered from one, with equal shares. An edge list's
    /// nodes are its ids in ascending order. The default jumps to every node
    #[arg(long, value_name = "NODES", value_delimiter = ',', value_parser = clap::value_parser!(u32).range(1..))]
    personalise: Vec<u32>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct KatzArgs {
    /// The graph file, read as for `campion network pagerank`: a DIMACS `p sp` file is a
    /// digraph, and any other file a graph, whose edges link both ways. Its weights are
    /// ignored
    instance: PathBuf,

    /// The attenuation per link, finite and non-negative
    #[arg(long, default_value_t = KatzIteration::default().alpha, allow_negative_numbers = true)]
    alpha: f64,

    /// The base score of every node, finite
    #[arg(long, default_value_t = KatzIteration::default().beta, allow_negative_numbers = true)]
    beta: f64,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct LinkFileArgs {
    /// The graph file, read as for `campion network pagerank`: a DIMACS `p sp` file is a
    /// digraph, and any other file a graph, whose edges link both ways. Its weights are
    /// ignored
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct LouvainArgs {
    /// The graph file, read as for `campion network diameter`. A DIMACS `p sp` file is a
    /// digraph, which is refused. Its weights are ignored
    instance: PathBuf,

    /// The resolution γ, at least zero: an integer, a fraction such as `1/2` or a decimal
    /// such as `0.5`, taken exactly
    #[arg(long, default_value = "1", value_parser = parse_resolution, allow_hyphen_values = true)]
    resolution: Ratio,

    /// The seed of the order in which nodes are visited
    #[arg(long, default_value_t = Louvain::default().seed)]
    seed: u64,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct LeidenArgs {
    /// The graph file, read as for `campion network diameter`. A DIMACS `p sp` file is a
    /// digraph, which is refused. Its weights are ignored
    instance: PathBuf,

    /// The resolution γ, at least zero: an integer, a fraction such as `1/2` or a decimal
    /// such as `0.5`, taken exactly
    #[arg(long, default_value = "1", value_parser = parse_resolution, allow_hyphen_values = true)]
    resolution: Ratio,

    /// The seed of the orders in which nodes are visited and of refinement's draws
    #[arg(long, default_value_t = Leiden::default().seed)]
    seed: u64,

    /// Maximise the constant Potts model instead of modularity. At resolution 1 no two
    /// nodes of an unweighted graph join, so a smaller one such as `1/2` is usual
    #[arg(long)]
    cpm: bool,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

/// Parses an integer, a fraction `p/q` or a decimal as an exact ratio.
fn parse_resolution(text: &str) -> Result<Ratio, String> {
    let invalid = || format!("{text} is not an integer, a fraction or a decimal");
    let integer = |part: &str| part.parse::<i128>().map_err(|_| invalid());
    let (numerator, denominator) = if let Some((numerator, denominator)) = text.split_once('/') {
        (integer(numerator)?, integer(denominator)?)
    } else if let Some((whole, fraction)) = text.split_once('.') {
        let digits = u32::try_from(fraction.len()).map_err(|_| invalid())?;
        if !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(invalid());
        }
        let denominator = 10_i128.checked_pow(digits).ok_or_else(invalid)?;
        let magnitude = (integer(whole.trim_start_matches('-'))?.checked_mul(denominator))
            .and_then(|scaled| scaled.checked_add(integer(fraction).ok()?))
            .ok_or_else(invalid)?;
        let numerator = if whole.starts_with('-') { -magnitude } else { magnitude };
        (numerator, denominator)
    } else {
        (integer(text)?, 1)
    };
    Ratio::new(numerator, denominator).ok_or_else(invalid)
}

#[derive(Clone, Copy, ValueEnum)]
enum DanglingPolicy {
    Personalisation,
    Uniform,
}

/// The witness pair on one `pair` line, then the number of searches.
impl Certificate for DiameterCertificate {
    fn summary(&self) -> String {
        format!("pair: {}\nsearches: {}", spaced(&self.pair), self.searches)
    }
}

/// Each node's community on one `labels` line, then the scale of the cost.
impl Certificate for CommunityCertificate {
    fn summary(&self) -> String {
        format!("labels: {}\nscale: {}", spaced(&self.labels), self.scale)
    }
}

/// The scores on one `scores` line, and for closeness the exact values on an `exact` line.
impl Certificate for ClosenessCertificate {
    fn summary(&self) -> String {
        match self {
            Self::Closeness { scores, exact } => format!("scores: {}\nexact: {}", spaced(scores), spaced(exact)),
            Self::Harmonic { scores } => format!("scores: {}", spaced(scores)),
        }
    }
}

/// The node values on one `nodes` line, and with edges the edge values on an `edges` line.
impl Certificate for BetweennessCertificate {
    fn summary(&self) -> String {
        match &self.edges {
            Some(edges) => format!("nodes: {}\nedges: {}", spaced(&self.nodes), spaced(edges)),
            None => format!("nodes: {}", spaced(&self.nodes)),
        }
    }
}

/// The scores on one `scores` line, then the residual, the error bound it gives and
/// whether the scores converged.
impl Certificate for PageRankCertificate {
    fn summary(&self) -> String {
        format!(
            "scores: {}\nresidual: {:e}\nerror bound: {:e}\nconverged: {}",
            spaced(&self.scores),
            self.residual,
            self.error_bound,
            self.converged
        )
    }
}

/// The centrality on one `scores` line, then its eigenvalue, its residual and whether it
/// converged.
impl Certificate for EigenvectorCertificate {
    fn summary(&self) -> String {
        format!(
            "scores: {}\neigenvalue: {}\nresidual: {:e}\nconverged: {}",
            spaced(&self.scores),
            self.eigenvalue,
            self.residual,
            self.converged
        )
    }
}

/// The centrality on one `scores` line, then its residual and the error bound, or `none`
/// when alpha times the largest in-degree is at least 1.
impl Certificate for KatzCertificate {
    fn summary(&self) -> String {
        let error_bound = self
            .error_bound
            .map_or_else(|| "none".to_owned(), |bound| format!("{bound:e}"));
        format!(
            "scores: {}\nresidual: {:e}\nerror bound: {error_bound}",
            spaced(&self.scores),
            self.residual
        )
    }
}

/// The hubs and the authorities on one line each, then their eigenvalue and residuals.
impl Certificate for HitsCertificate {
    fn summary(&self) -> String {
        format!(
            "hubs: {}\nauthorities: {}\neigenvalue: {}\nhub residual: {:e}\nauthority residual: {:e}",
            spaced(&self.hubs),
            spaced(&self.authorities),
            self.eigenvalue,
            self.hub_residual,
            self.authority_residual
        )
    }
}
