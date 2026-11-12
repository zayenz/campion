# e-means: implementation facts

Read this file when implementing or measuring e-means. It records what the
paper and the reference code say, and where they differ.

## Sources

- Bessa, Mazaré, Szilvasy, Touvron, Picard, Douze and Jégou, "e-means:
  outperforming k-means (in one-tenth the epochs)", arXiv 2611.09501v1,
  6 November 2026, CC BY 4.0. https://arxiv.org/abs/2611.09501 (Algorithm 1,
  equations 2–7 and Table 2 checked in the PDF; appendices K–M not read).
- Reference code: Faiss `contrib/e_means`, branch `main` as served on
  2026-11-12 (commit not recorded): `base.py`, `e_means.py`,
  `e_means_torch.py`, `e_means_spherical.py` and the README. The GPU kernels,
  the distributed, sharded, IVF and quantised paths, and `__init__.py` were not
  read. https://github.com/facebookresearch/faiss/tree/main/contrib/e_means

Where the two differ, Campion follows the code, because the paper says that the
released constants come from a refit, and the code is what users of Faiss run.

## Problem

Batch k-means on a fixed set of n points in R^d with k centroids, minimising
the mean squared distance to the nearest centroid. It is a mini-batch method
with exponential moving averages (EMA). It has no convergence or approximation
guarantee; every quality claim is empirical.

## State and update

Per cluster j: a usage count N_j (a real number) and a centroid c_j. The paper
stores a sum S_j = N_j·c_j and reads c_j = S_j/N_j; the code stores c_j directly.
They are equivalent.

For a batch with step α (decay γ = 1 − α), n_j points and their sum s_j assigned
to cluster j by exact nearest-centroid search:

- every cluster: N_j ← γ·N_j (skipped when α = 1, so N_j is replaced instead);
- a cluster with n_j > 0: N_j ← N_j + α·n_j, then
  c_j ← c_j + w·(s_j/n_j − c_j) with w = α·n_j / N_j (the new N_j), and
  c_j = s_j/n_j exactly when w = 1;
- a cluster with n_j = 0 keeps c_j; only its count decays.

There is no division by zero: division happens only for touched clusters, and
there N_j ≥ α·n_j > 0 as long as α > 0. Campion rejects α₀ ≤ 0. Counts of
untouched clusters may underflow to 0; revival never picks such a cluster as a
donor.

Initial values: N_j = 2^-16 (the paper uses 10^-10). Initial centroids are k
distinct points chosen uniformly at random; when n = k, the points themselves.

## Schedule

- Epoch budget T may be fractional. Passes: `whole = floor(T)`,
  `rem = round((T − whole)·n)`, rounding halves to even as Python's `round`
  does (n = 5, T = 0.5 gives 2 rows). With `whole = 0`, one pass of `rem` rows.
  Otherwise `whole − 1` full passes, then a pass of `rem` rows if `rem > 0`,
  then a final full pass. So T = 2.5 runs passes of n, n/2 and n rows. Each
  pass uses the first `rows` entries of a fresh permutation of all n points.
- A pass has `ceil(rows/B)` batches; the last, partial batch is a normal update.
  M is the total number of batches over all passes.
- Step t runs from 0 to M − 1, counted across passes:
  `α(t) = α₀·(0.1 + 0.9·½·(1 + cos(π·min(t, M)/max(1, M))))`. The first update
  uses α₀; the last uses about 0.1·α₀.

## Scaling laws (code constants)

- Batch size, "throughput" law:
  `B = 0.035134 · k^0.134749 · n^0.876473 · T^0.813344`, rounded to a power of
  two: values ≤ 1 give 1; otherwise, with neighbouring powers `low ≤ v ≤ high`,
  the result is `low` if `v/low < high/v` and `high` otherwise (the geometric
  midpoint, ties up; 5.8 gives 8). Then capped at n/2 rounded the same way.
- Batch size, "quality" law: the same with coefficient 0.00439175 (one eighth),
  rounded the same way, capped at ⌊n/2⌋.
- In both cases B is finally clamped to [1, n]. The code's `auto` choice uses
  the quality law when d ≤ 16, otherwise the throughput law. An explicit batch
  size is used as min(B, n), without rounding.
- Peak step: `α₀ = 0.8244 · k^-0.4617 · B^0.9003 · n^-0.4498 · T^-0.1057`,
  clamped to [10^-4, 1], with B the resolved batch size.
- The paper's Table 2 gives the rounded constants (0.824, −0.46, 0.90, −0.45,
  −0.11; 0.035, 0.13, 0.88, 0.81; knee/8 coefficient 0.0044). Its text says to
  divide the batch law by 8 when n > 2·10^6; that rule was not found in the
  code files that were read, which use the d ≤ 16 switch instead.
- The laws were fitted on DEEP (96-d) with n from 10^5 to 10^8, k a power of
  two of at least 256 and n/k ≥ 8. The paper says they are not tuned for very
  low-dimensional or tiny problems. Tests on small instances should pass B and
  α₀ explicitly.

## Dead-cluster revival

- After updates 5, 10, 15, … (global count), unless revival is off. The code
  turns it off for d ≤ 2.
- A cluster is unused when N_j < τ·(ΣN)/k, with τ = 0.1. Donors are the other
  clusters with N_j > 0. The number of splits is min(#unused, #donors).
- Donors are drawn without replacement with probability proportional to N_j
  (the code uses Gumbel keys log N_j − log(−log u) and takes the largest).
  Targets are the lowest-indexed unused clusters, not random ones.
- Split: with s = +1 on even and −1 on odd coordinates (0-based) and
  δ = 10^-4, the donor becomes c·(1 − δ·s) and the target c·(1 + δ·s). If the
  two coincide (for example a zero centroid), the target's first coordinate
  moves one ulp. Both get half the donor's old count; the target's old count
  and centroid are discarded.

## Finalisation

The default is the last-pass mean: during the final pass, the sums and counts
of the assignments are accumulated (before each EMA update), and at the end
c_j = sum_j/count_j for every cluster with count_j > 0. An empty cluster keeps
its EMA centroid. The paper states that this is guaranteed to decrease the
training MSE. The paper's optional "slow EMA" finaliser
was not found in the code that was read; Campion leaves it out.

The code returns the last pass's labels as well as the centroids.

## Randomness in the reference code

A seed (default 1234) drives the initial sample, the split sampler and the
per-pass shuffles; pass e (0-based) uses seed `(seed·1000003 + e) mod 2^32`.
NumPy's generators cannot be reproduced bit for bit, so comparisons with Faiss
are statistical (MSE over several seeds), never exact.

## Reported results worth reproducing

- e-means beats Lloyd after 25 iterations ("Lloyd@25", random init) in 1.4–2.6
  epochs on SIFT, DEEP, SPACEV, SimSearchNet++ and DINO subsets from 1M to 1B
  points, with k between 4√n and 32√n (paper, Table 4).
- Ablation on DEEP, n = 10^6, k = 16,384, T = 3: revival is the largest single
  contributor (+2.97% train MSE without it); cosine schedule, finalisation and
  k-means++ seeding each move MSE by a fraction of a percent (Table 1).
- On 1M points, k = 16,384, DEEP: e-means at 3 epochs has test MSE 3.8788
  against 3.8926 for Flash-KMeans with random init after 25 iterations
  (Table 5).
