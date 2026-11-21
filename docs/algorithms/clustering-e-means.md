# e-means

Maturity: experimental, and it stays experimental until measurements on SIFT and DEEP
subsets show where it stands against Lloyd's algorithm and a later task promotes it. It
may change or disappear in any release. The module is
`campion_clustering::experimental::e_means`, behind the crate's `experimental` feature,
which is never a default, and its id in run records and `algorithms.toml` is
`clustering.e_means`. The facade's features do not turn `experimental` on, and no
binding reaches it. `campion-cli` and `campion-bench` reach it only when built with
their `clustering-experimental` feature, which is not a default either.

## What it does

`e_means::solve` takes a `kmeans::Instance` and trains k centroids on shuffled batches
of points for a budget of epochs, passes over the points, which may be fractional. Each
batch moves a centroid towards the mean of its batch points by an exponential moving
average whose step falls along a cosine schedule, and clusters that fall out of use are
revived by splitting busy ones. After training, each centroid becomes the mean of the
points it took in the closing pass, and one full assignment pass labels every point with
its nearest centroid. The result is reported as feasible: e-means has no convergence or
approximation guarantee, and every claim about its quality is empirical.

`e_means::Options` has no default, because the epoch budget has none. It holds:

- `seeding` and `seed`, as for [Lloyd's algorithm](clustering-lloyd.md). The reference
  code draws its initial centres uniformly, so `Seeding::Uniform` matches it. The seed
  also drives the shuffles and the revival draws.
- `epochs`, an `Epochs`: a finite budget above zero.
- `batch_size`, an optional `BatchSize` of at least one point, and `peak_step`, an
  optional `PeakStep` α₀ in (0, 1]. Left out, the scaling laws choose them.

`Epochs::new`, `BatchSize::new` and `PeakStep::new` return an `OptionsError` for a
value out of range, NaN and the infinities included, so `solve` fails only when its
arithmetic leaves its finite range.

`solve` returns an `e_means::Run`, which holds:

- `report`: the `kmeans::Clustering`, with the labels of the final pass and the
  finalised centroids, its cost, and statistics that count completed training batches
  as nodes;
- `schedule`: the batch size B, the peak step α₀ and the number of batches M that
  training planned, which show what the scaling laws chose;
- `training`: the training batches completed, the rows they took, and those rows as
  epochs, rows / n;
- `final_pass`: the rows of the final assignment pass, which is every point.

The cost is the partition SSE of the labels, which the checker recomputes from the
labels. The finalised centroids are the means of the closing pass's batch clusters, not
of the final clusters, so comparing them with another implementation's needs the
nearest-centroid SSE instead, which Campion does not report.

## The algorithm

It follows Faiss's reference code, `contrib/e_means`, which refits the constants of
Bessa et al. (2026). Where the paper and the code differ, Campion follows the code.

1. **Passes.** A budget of T epochs, ⌊T⌋ whole and a fraction, gives a partial pass of
   (T − ⌊T⌋) · n rows, rounded to the nearest integer with halves to even. With no whole
   epoch, that pass is the only one. Otherwise ⌊T⌋ − 1 full passes come first, then the
   partial pass if it has rows, then a closing full pass. So T = 2.5 trains on n, n/2
   and n rows, n = 5 with T = 0.5 trains on 2 rows, and a budget whose rows round to
   zero trains on none. Each pass takes the first rows of a fresh random order of all
   points.
2. **Batches.** A pass goes in batches of B rows, the last one partial. Every point of a
   batch is matched to its nearest centroid of lowest index, all against the centroids
   as the batch found them.
3. **Update.** Each cluster has a usage count N_j, which starts at 2^−16. For a batch
   with step α, every count decays by 1 − α, unless α = 1. A cluster that took n_j > 0
   points with sum s_j then gets the count N_j + α · n_j, or n_j when α = 1, and its
   centroid moves to c_j + w · (s_j/n_j − c_j) with w = α · n_j / N_j for the new count,
   or to s_j/n_j exactly when w = 1. A cluster that took no point keeps its centroid.
4. **Schedule.** Batch t of M in all, counted from zero across passes, has the step
   α₀ · (0.1 + 0.9 · ½ · (1 + cos(π · min(t, M) / max(1, M)))), from α₀ at the first
   batch to about 0.1 · α₀ at the last.
5. **Revival.** In more than two dimensions, after every fifth batch, clusters whose
   count is below 0.1 times the mean count are unused, and the other clusters with a
   positive count are donors. Donors are drawn without replacement with chances
   proportional to their counts, and the i-th donor drawn splits into the i-th
   lowest-indexed unused cluster, for as many splits as there are unused clusters or
   donors, whichever is fewer. With s = +1 on even and −1 on odd axes, counted from
   zero, and δ = 10^−4, the donor's centroid c becomes c · (1 − δ · s) and the target's
   c · (1 + δ · s). If the two coincide, as for a zero centroid, the target's first
   coordinate moves up one unit in the last place. Each gets half the donor's count.
6. **Finalisation.** The closing pass, the last one, sums the points each cluster takes,
   before each update. After training, each cluster that took points becomes their
   mean; one that took none keeps its moving-average centroid.
7. **Labels.** One full assignment pass gives each point the nearest finalised centroid
   of lowest index. A centroid may be nearest to no point, so a cluster may be empty.

Without an explicit batch size, B comes from one of two laws. The throughput law is
0.035134 · k^0.134749 · n^0.876473 · T^0.813344, rounded to a power of two and capped
at n/2 rounded the same way. The quality law has an eighth of that coefficient,
0.00439175, is rounded the same way, and is capped at ⌊n/2⌋ without rounding. The
automatic choice takes the quality law in up to 16 dimensions and the throughput law
above. Rounding takes the power of two nearest in ratio: values up to 1 give 1, and
otherwise, between neighbouring powers low ≤ v < high, low if v/low < high/v and high if
not, so 5.8 gives 8. Both laws are then clamped to [1, n]. An explicit B is used as
min(B, n), unrounded. Without an explicit peak step,
α₀ = 0.8244 · k^−0.4617 · B^0.9003 · n^−0.4498 · T^−0.1057, clamped to [10^−4, 1], with
B the resolved batch size. The laws were fitted on 96-dimensional DEEP data with 10^5 to
10^8 points and k of at least 256, so small problems should set B and α₀ explicitly.

The update and the finaliser compute in `f64` and round to the coordinate type, and the
cluster sums are summed in `f64`. Batches are matched and summed on the shared
assignment kernel in fixed chunks of points, and the shuffles and revival draws come from
the crate's SplitMix64 generator, seeded by the seed with its bits flipped by a fixed
mask for each, so the `parallel` feature gives the same bits as the serial build, and a
seed the same result on every platform and in every release. Neither the seeding nor the
draws are NumPy's, so results do not match Faiss's bit for bit; comparisons with it can
only be statistical. The paper's optional slow-EMA finaliser was not found in the
reference code and is left out, as are its IVF and low-precision assignment.

Training takes O(M · B · k · d) time, and the final pass O(n · k · d). Extra space is
O(n + B + k · d), for the shuffle order and the labels, the batch's labels, and the
centroids and sums.

## Limits

`Limits.time` is checked before each batch, so a limit that has already expired gives
no batch at all and labels from the seeds. If the limit stops the closing pass,
finalisation uses the points that pass took so far, and clusters that took none keep
their moving-average centroids. If it stops an earlier pass, no finalisation happens and
every centroid keeps its moving-average value. `Limits.nodes` is not used; the epoch budget bounds
training. The final assignment pass runs whatever the limits, after training, and does
not count towards them, so every run labels every point and returns a clustering the
checker accepts. The `training` field and the record's certificate show how much
training happened apart from that pass.

## Checking a result

The result is a `kmeans::Clustering`, which the `kmeans::Instance` checker accepts as for
Lloyd: it recomputes the partition SSE from the labels and the points alone.

Unit tests check, against values worked out by hand from these rules, the passes of
fractional budgets (T = 2.5 and 1.25, n = 5 with T = 0.5 giving 2 rows, and budgets
whose rows round to zero), the step at the first, middle and last batches, the power of
two rounding of 5.8 to 8, both batch laws with their caps and clamp, the automatic
choice by dimension, and the step law's clamp at both ends. Others check one update by
hand, a full step, a revival that splits the only donor into the lowest-indexed unused
cluster with its offsets and halved counts, the zero-centroid case, and the finaliser,
with an empty cluster keeping its moving-average centroid. An expired time limit, a
budget of no rows, and an interruption during the closing pass each return a feasible
clustering of every point that the checker accepts. On ten identical points, revival
changes an unused centroid in three dimensions and not in two. Serial and parallel
builds give identical labels, centroids, SSE and batch counts on pools of 2, 3 and 8
threads, with the closing pass finalising and, for one of the seeds in each coordinate
type, revival splitting clusters.

## Measured quality

A regression test in `crates/campion-clustering/tests/e_means.rs` runs a fixed corpus
of Gaussian mixtures from `campion_clustering::generators::gaussian_mixture`, each with k
its number of components. e-means trains for 3 epochs in batches of 256 points from a
peak step of 0.5; Lloyd runs at most 25 iterations ("Lloyd@25"). Both use uniform
seeding with seeds 0, 1 and 2, so each pair starts from the same initial centroids. The
checker accepts every e-means result. The table gives e-means's partition SSE divided by
Lloyd@25's:

| Points | Dimension | k | Centre range | Deviation | Mixture seed | Seed 0 | Seed 1 | Seed 2 |
| -----: | --------: | -: | -----------: | --------: | -----------: | -----: | -----: | -----: |
| 5,000 | 4 | 8 | 100 | 20 | 2 | 1.000564 | 0.999464 | 1.000009 |
| 10,000 | 8 | 16 | 100 | 30 | 3 | 1.000003 | 1.043619 | 0.999440 |

These are measurements of this code on this small corpus, not a guarantee and not the
evidence that promotion needs: another seed, setting or data set can give a different
ratio, on either side of one. Here e-means's SSE is within 0.06% of Lloyd@25's in five
of six runs, below it in two, and 4.4% above it once. The test fails if a ratio changes,
so a change to the algorithm's arithmetic or random draws shows up here.

## Command line

The command needs `campion-cli` built with `clustering-experimental`:

```sh
cargo run --release -p campion-cli --features clustering-experimental -- clustering kmeans crates/campion-clustering/tests/fixtures/two-pairs.points -k 2 --algorithm e-means --epochs 3 --batch-size 2 --peak-step 0.5
```

```text
status: Feasible
cost: 1
labels: 1 1 0 0
centroids: 10 10.5; 0 0.5
training: 6 batches, 12 rows, 3 epochs
final pass: 4 rows
```

`--algorithm e-means` needs `--epochs`, the budget, which may be fractional. It takes
`-k`, `--seeding`, by default `uniform`, and `--seed`, by default 0, and optionally
`--batch-size` and `--peak-step`, which the scaling laws choose when left out.
`--time-limit` stops training before the next batch once that many seconds have passed.
The `centroids` line gives the finalised centroids, and the last two lines the work of
training and of the final pass. A budget, batch size or peak step out of range, a
missing `--epochs`, `--max-iterations` with e-means, and `--epochs` or `--peak-step`
with another algorithm are usage errors, with exit code 2.

With `--json`, the record's solver configuration holds the clusters, the rows, the
seeding, the `epochs`, and the `batch_size` and `peak_step`, each a value or `auto`, and
the record's seed is the seed. The certificate holds the `labels` and the `centroids`,
as for Lloyd, the `schedule`, with `batch_size`, `peak_step` and `batches`, `training`,
with `batches`, `rows` and `epochs`, and `final_pass`, with `rows`. The statistics count
the training batches as nodes.

## Rust

```rust
use campion_clustering::experimental::e_means::{self, BatchSize, Epochs, PeakStep};
use campion_clustering::kmeans::Instance;
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::Points;
use campion_core::{Limits, SolutionChecker};

// Two pairs of points, one around (0, 0.5) and one around (10, 10.5).
let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2)?;
let instance = Instance::new(points.view(), 2)?;
let options = e_means::Options {
    seeding: Seeding::Uniform,
    seed: 0,
    epochs: Epochs::new(3.0)?,
    batch_size: Some(BatchSize::new(2)?),
    peak_step: Some(PeakStep::new(0.5)?),
};

let run = e_means::solve(&instance, options, Limits::default())?;
let clustering = run.report.outcome.solution().unwrap();
assert_eq!(clustering.cost(), 1.0);
assert_eq!(instance.check(clustering), Ok(()));
assert_eq!(run.training.batches, 6);
assert_eq!(run.final_pass.rows, 4);
```

The crate must be built with its `experimental` feature:

```toml
campion-clustering = { version = "…", features = ["experimental"] }
```

## Benchmarks

`benchmarks/clustering-e-means.toml` holds the instances of
`benchmarks/clustering-lloyd.toml`: three overlapping Gaussian mixtures, up to 50,000
points in 8 dimensions with 16 clusters, whose known values are the partition SSE of the
generating components. Each entry's options give k, seed 1, 3 epochs, batches of 256
points and a peak step of 0.5. The manifest test, which runs when `campion-bench` is
built with `clustering-experimental`, solves each instance, checks the labels with the
checker and recomputes each known value. A `campion-bench` built without the feature
refuses the manifest with a message that names it. Results are not committed. To run
them:

```sh
cargo run --release --locked -p campion-bench --features clustering-experimental -- benchmarks/clustering-e-means.toml > target/clustering-e-means.jsonl
```

## References

- Bessa, Mazaré, Szilvasy, Touvron, Picard, Douze and Jégou, e-means: outperforming
  k-means (in one-tenth the epochs), arXiv 2611.09501, 2026.
- Faiss, `contrib/e_means`, https://github.com/facebookresearch/faiss/tree/main/contrib/e_means,
  the reference code whose constants and rules Campion follows.
- S. P. Lloyd, Least squares quantization in PCM, IEEE Transactions on Information
  Theory 28, 1982, for the comparison.
