"""Cross-checks Campion's clustering commands against scikit-learn and SciPy on generated
instances, for `just crosscheck`.

Every instance is generated here from a fixed seed with NumPy, written to
target/clustering-crosscheck, and solved with `campion clustering ... --json`. Instances of
`f64` points are points files, one point per line with each coordinate written so that it
reads back exactly, and instances of `f32` points are `.fvecs` files.

k-means. The four Gaussian mixtures of `kmeans_fixtures` start Lloyd and Hamerly
(`--initial-centres`) and scikit-learn's `KMeans(init=centroids, n_init=1,
algorithm="lloyd", tol=0)` from the same points, with a common budget of
`MAX_ITERATIONS` iterations. With `tol=0` scikit-learn stops only when no label changes, as
Campion does. Both must converge within the budget, and the fixtures must end without an
empty cluster or a point that is nearly as close to a second centroid as to its own, by a
relative `TIE_MARGIN`, since Campion's tie and empty-cluster rules are tested in Rust, not
here. Then the labels must be equal, and the centroids and SSEs agree within
`TOLERANCE` of the dtype: 1e-9 for `f64` and 1e-5 for `f32`, relative to the largest
coordinate or 1 for centroids and to the larger SSE for SSEs. scikit-learn computes `f32`
points in `f32` and Campion sums them in `f64`, so their `f32` results differ by more
than rounding; they differ by under 1e-7 here.

Mini-batch. On the same fixtures, Campion's mini-batch (Sculley) runs `MINIBATCH_EPOCHS`
passes' worth of batches of `MINIBATCH_SIZE` points, from greedy k-means++ seeding with
seed 0, and scikit-learn's `MiniBatchKMeans` the same number of steps of the same size,
from the Lloyd fixture's initial centroids, without early stopping or reassignment. Their
trajectories differ, so each output is checked on its own: it ran the whole budget, each
point's label is a nearest of its trained centroids, and its reported SSE is recomputed,
Campion's partition SSE and scikit-learn's SSE to the nearest trained centroid. Each
partition SSE is reported relative to Lloyd's, and must be within `MINIBATCH_SSE_RATIO`,
a loose bound that catches a broken trainer rather than a worse local optimum.

DBSCAN. The instances of `dbscan_fixtures` include points exactly `eps` apart and points
that are core only because a point counts in its own neighbourhood. scikit-learn's
`DBSCAN` runs on SciPy's exact distance matrix (`metric="precomputed"`). The script
computes the core points from the definition: at least `min_points` points, itself
included, within `eps`. scikit-learn's core points must be those, and the two labellings
must split the core points into the same clusters up to renumbering. Border assignment is
order-dependent, so each output is checked against the definition: every core point is in
a cluster, every other point within `eps` of a core point is in the cluster of one such
core point, and every other point is noise.

Linkage. On each tie-free instance of `linkage_fixtures`, whose pairwise distances are all
distinct, each of the four methods' merge heights must agree with SciPy's `linkage` within
a relative 1e-9. A tie can legitimately change later heights, so the tied instance of
grid points is not compared with SciPy. Every dendrogram, tied or not, is replayed instead:
each merge must join two current clusters at least as close as any other pair under the
method's definition, at that height, and form a cluster of the reported size.
"""

import json
import subprocess
from collections.abc import Iterator
from dataclasses import dataclass
from itertools import combinations
from pathlib import Path
from typing import Any

import numpy as np
from scipy.cluster.hierarchy import linkage
from scipy.sparse.csgraph import connected_components
from scipy.spatial.distance import cdist, pdist
from sklearn.cluster import DBSCAN, KMeans, MiniBatchKMeans

# (what, Campion's value, the reference's value), as crosscheck.report takes them.
Check = tuple[str, Any, Any]

FIXTURES = Path("target/clustering-crosscheck")
MAX_ITERATIONS = 300
TIE_MARGIN = 1e-3
TOLERANCE = {np.dtype(np.float64): 1e-9, np.dtype(np.float32): 1e-5}
MINIBATCH_EPOCHS = 5
MINIBATCH_SIZE = 50
MINIBATCH_SSE_RATIO = 1.5
HEIGHT_TOLERANCE = 1e-9
LINKAGE_METHODS = ("single", "complete", "average", "ward")


@dataclass(frozen=True)
class KMeansFixture:
    """Points, of dtype `float64` or `float32`, and the indices of the k points that
    Lloyd and Hamerly start from."""

    name: str
    points: np.ndarray
    initial_centres: list[int]


@dataclass(frozen=True)
class DbscanFixture:
    name: str
    points: np.ndarray
    eps: float
    min_points: int


@dataclass(frozen=True)
class LinkageFixture:
    """Points, and whether they are known to have tied pairwise distances."""

    name: str
    points: np.ndarray
    has_ties: bool


def comparisons(binary: str) -> Iterator[tuple[str, str, Iterator[Check]]]:
    """Yields (section, instance name, checks) for every clustering comparison."""
    FIXTURES.mkdir(parents=True, exist_ok=True)
    for fixture in kmeans_fixtures():
        path = write_points(fixture.name, fixture.points)
        yield "clustering-kmeans", fixture.name, kmeans_checks(binary, fixture, path)
    for fixture in dbscan_fixtures():
        path = write_points(fixture.name, fixture.points)
        yield "clustering-dbscan", fixture.name, dbscan_checks(binary, fixture, path)
    for fixture in linkage_fixtures():
        path = write_points(fixture.name, fixture.points)
        yield "clustering-linkage", fixture.name, linkage_checks(binary, fixture, path)


def gaussian_mixture(seed: int, clusters: int, per_cluster: int, dimension: int, spread: float) -> np.ndarray:
    """Returns `per_cluster` points around each of `clusters` centres drawn uniformly in a
    cube of side 10, with standard deviation `spread`, in random order."""
    random = np.random.default_rng(seed)
    centres = random.uniform(0, 10, (clusters, dimension))
    points = np.concatenate([random.normal(centre, spread, (per_cluster, dimension)) for centre in centres])
    return random.permutation(points)


def kmeans_fixtures() -> list[KMeansFixture]:
    """Returns four Gaussian mixtures of 100 points per cluster, two of `f64` and two of
    `f32` points."""
    return [
        kmeans_fixture("mixture-2d-k4-f64", seed=1, clusters=4, dimension=2, spread=1.0, dtype=np.float64),
        kmeans_fixture("mixture-5d-k6-f64", seed=2, clusters=6, dimension=5, spread=1.2, dtype=np.float64),
        kmeans_fixture("mixture-3d-k5-f32", seed=3, clusters=5, dimension=3, spread=1.0, dtype=np.float32),
        kmeans_fixture("mixture-8d-k8-f32", seed=4, clusters=8, dimension=8, spread=1.5, dtype=np.float32),
    ]


def kmeans_fixture(name: str, seed: int, clusters: int, dimension: int, spread: float, dtype: type) -> KMeansFixture:
    """Returns a Gaussian mixture of 100 points per cluster, started from k distinct points
    drawn uniformly with `seed`."""
    points = gaussian_mixture(seed, clusters, 100, dimension, spread).astype(dtype)
    centres = np.random.default_rng(seed).choice(len(points), clusters, replace=False)
    return KMeansFixture(name, points, sorted(int(index) for index in centres))


def dbscan_fixtures() -> list[DbscanFixture]:
    """Returns the DBSCAN instances:

    - `exact-eps-line`: integer points 0 to 5 on a line and an outlier at 9, with eps 1 and
      min_points 3, so that every neighbour is exactly eps away. Points 1 to 4 are core,
      0 and 5 are border and 9 is noise.
    - `exact-eps-triples`: two clusters, each of a core point, (-3, 4) or (3, 4), whose
      three neighbours are all exactly 5 away, among them the border point (0, 0) that both
      core points reach, and an outlier, with eps 5 and min_points 4.
    - `self-counting`: two triangles of points less than 1 apart and a pair exactly 1
      apart, with eps 1 and min_points 3. Each triangle's points have two neighbours
      besides themselves, so they are core only because they count themselves, and the
      pair is noise.
    - `mixture-with-noise`: a Gaussian mixture of 3 clusters in 2-D with uniform noise, with
      eps 0.6 and min_points 5.
    """
    line = np.array([[x, 0.0] for x in (0, 1, 2, 3, 4, 5, 9)])
    triples = np.array([[0, 0], [-3, 4], [-6, 8], [-3, 9], [3, 4], [6, 8], [3, 9], [40, 40]], dtype=np.float64)
    self_counting = np.array(
        [[0, 0], [0.6, 0], [0.3, 0.5], [10, 0], [10.7, 0.1], [10.2, 0.6], [20, 0], [21, 0]], dtype=np.float64
    )
    random = np.random.default_rng(5)
    noisy = np.concatenate([gaussian_mixture(5, 3, 40, 2, 0.4), random.uniform(0, 10, (20, 2))])
    return [
        DbscanFixture("exact-eps-line", line, 1.0, 3),
        DbscanFixture("exact-eps-triples", triples, 5.0, 4),
        DbscanFixture("self-counting", self_counting, 1.0, 3),
        DbscanFixture("mixture-with-noise", noisy, 0.6, 5),
    ]


def linkage_fixtures() -> list[LinkageFixture]:
    """Returns three tie-free Gaussian mixtures, of 12 points in 2-D, 16 in 3-D and 20 in
    5-D, and the tied 4 × 4 grid of integer points."""
    grid = np.array([[x, y] for x in range(4) for y in range(4)], dtype=np.float64)
    return [
        LinkageFixture("mixture-12-2d", gaussian_mixture(6, 3, 4, 2, 1.0), False),
        LinkageFixture("mixture-16-3d", gaussian_mixture(7, 4, 4, 3, 1.5), False),
        LinkageFixture("mixture-20-5d", gaussian_mixture(8, 5, 4, 5, 2.0), False),
        LinkageFixture("grid-4x4", grid, True),
    ]


def write_points(name: str, points: np.ndarray) -> Path:
    """Writes `points` to FIXTURES, as an `.fvecs` file of `f32` vectors or a points file
    of `f64` coordinates that read back exactly, and returns its path."""
    if points.dtype == np.float32:
        path = FIXTURES / f"{name}.fvecs"
        dimensions = np.full((len(points), 1), points.shape[1], dtype="<i4")
        # Each vector is its dimension as a 32-bit integer, then its coordinates.
        path.write_bytes(np.hstack([dimensions.view("<f4"), points.astype("<f4")]).tobytes())
        return path
    path = FIXTURES / f"{name}.points"
    path.write_text("".join(" ".join(repr(float(x)) for x in point) + "\n" for point in points))
    return path


def campion(binary: str, command: str, path: Path, *flags: str) -> dict[str, Any]:
    """Runs `campion clustering <command>` with `--json` and returns its run record."""
    result = subprocess.run(
        [binary, "clustering", command, str(path), "--json", *flags], check=False, capture_output=True, text=True
    )
    if result.returncode != 0:
        raise RuntimeError(f"campion clustering {command} {path} failed: {result.stderr.strip()}")
    return json.loads(result.stdout)


def kmeans_checks(binary: str, fixture: KMeansFixture, path: Path) -> Iterator[Check]:
    """Yields the comparisons of Lloyd and Hamerly with scikit-learn's Lloyd, then the
    checks of both mini-batch implementations, on one fixture."""
    points = fixture.points
    clusters = len(fixture.initial_centres)
    reference = KMeans(
        n_clusters=clusters,
        init=points[fixture.initial_centres],
        n_init=1,
        algorithm="lloyd",
        max_iter=MAX_ITERATIONS,
        tol=0.0,
    ).fit(points)
    yield "sklearn converged", reference.n_iter_ < MAX_ITERATIONS, True
    yield "fixture tie-free", has_clear_assignment(points, reference.cluster_centers_), True
    yield "no empty cluster", len(set(reference.labels_)) == clusters, True
    start = ",".join(map(str, fixture.initial_centres))
    records = {
        algorithm: campion(
            binary,
            "kmeans",
            path,
            "-k",
            str(clusters),
            "--algorithm",
            algorithm,
            "--initial-centres",
            start,
            "--max-iterations",
            str(MAX_ITERATIONS),
        )
        for algorithm in ("lloyd", "hamerly")
    }
    for algorithm, record in records.items():
        solution = record["solution"]
        yield f"{algorithm} converged", record["statistics"]["nodes"] < MAX_ITERATIONS, True
        yield f"{algorithm} labels", solution["certificate"]["labels"], reference.labels_.tolist()
        ours = np.array(solution["certificate"]["centroids"])
        yield f"{algorithm} centroids", within_tolerance(points, ours, reference.cluster_centers_), True
        yield f"{algorithm} sse", within_tolerance(points, solution["cost"], reference.inertia_), True
    yield from minibatch_checks(binary, fixture, path, records["lloyd"]["solution"]["cost"])


def has_clear_assignment(points: np.ndarray, centroids: np.ndarray) -> bool:
    """Returns whether every point's second-nearest centroid is farther, in squared
    distance, than its nearest by more than a relative TIE_MARGIN."""
    distances = np.sort(cdist(points.astype(np.float64), centroids.astype(np.float64), "sqeuclidean"), axis=1)
    return bool(np.all(distances[:, 1] > distances[:, 0] * (1 + TIE_MARGIN) + TIE_MARGIN))


def within_tolerance(points: np.ndarray, ours: Any, theirs: Any) -> bool:
    """Returns whether `ours` and `theirs`, numbers or arrays, agree within the TOLERANCE of
    the points' dtype, relative to the largest coordinate or 1 for coordinates, and to
    the larger value for an SSE."""
    tolerance = TOLERANCE[points.dtype]
    ours, theirs = np.asarray(ours, dtype=np.float64), np.asarray(theirs, dtype=np.float64)
    if ours.shape != theirs.shape:
        return False
    if ours.ndim == 0:
        return bool(abs(ours - theirs) <= tolerance * max(abs(ours), abs(theirs)))
    scale = max(1.0, float(np.abs(points).max()))
    return bool(np.all(np.abs(ours - theirs) <= tolerance * scale))


def minibatch_checks(binary: str, fixture: KMeansFixture, path: Path, lloyd_sse: float) -> Iterator[Check]:
    """Yields the independent checks of Campion's and scikit-learn's mini-batch k-means on
    one fixture, under the same budget, and their partition SSE relative to Lloyd's."""
    points = fixture.points
    clusters = len(fixture.initial_centres)
    steps = MINIBATCH_EPOCHS * len(points) // MINIBATCH_SIZE
    record = campion(
        binary,
        "kmeans",
        path,
        "-k",
        str(clusters),
        "--algorithm",
        "minibatch",
        "--batch-size",
        str(MINIBATCH_SIZE),
        "--max-iterations",
        str(steps),
    )
    certificate = record["solution"]["certificate"]
    labels = np.array(certificate["labels"])
    centroids = np.array(certificate["centroids"])
    yield "campion mb budget", certificate["training"]["batches"], steps
    yield "campion mb nearest", labels_are_nearest(points, labels, centroids), True
    sse = partition_sse(points, labels, clusters)
    yield "campion mb sse", within_tolerance(points, record["solution"]["cost"], sse), True
    yield from sse_ratio_checks("campion mb", sse, lloyd_sse)

    reference = MiniBatchKMeans(
        n_clusters=clusters,
        init=points[fixture.initial_centres],
        n_init=1,
        batch_size=MINIBATCH_SIZE,
        max_iter=MINIBATCH_EPOCHS,
        max_no_improvement=None,
        tol=0.0,
        reassignment_ratio=0.0,
        random_state=0,
    ).fit(points)
    yield "sklearn mb budget", reference.n_steps_, steps
    yield "sklearn mb nearest", labels_are_nearest(points, reference.labels_, reference.cluster_centers_), True
    nearest_sse = nearest_centroid_sse(points, reference.cluster_centers_)
    yield "sklearn mb inertia", within_tolerance(points, reference.inertia_, nearest_sse), True
    yield from sse_ratio_checks("sklearn mb", partition_sse(points, reference.labels_, clusters), lloyd_sse)


def sse_ratio_checks(what: str, sse: float, lloyd_sse: float) -> Iterator[Check]:
    """Yields whether `sse` is within MINIBATCH_SSE_RATIO of Lloyd's, showing the ratio."""
    ratio = sse / lloyd_sse
    yield f"{what} sse/lloyd {ratio:.4f}", ratio <= MINIBATCH_SSE_RATIO, True


def labels_are_nearest(points: np.ndarray, labels: np.ndarray, centroids: np.ndarray) -> bool:
    """Returns whether each point's label is in range and names one of its nearest
    centroids, within the TOLERANCE of the points' dtype."""
    if labels.min() < 0 or labels.max() >= len(centroids):
        return False
    distances = cdist(points.astype(np.float64), centroids.astype(np.float64), "sqeuclidean")
    own = distances[np.arange(len(points)), labels]
    slack = TOLERANCE[points.dtype] * max(1.0, float(np.max(distances)))
    return bool(np.all(own <= distances.min(axis=1) + slack))


def partition_sse(points: np.ndarray, labels: np.ndarray, clusters: int) -> float:
    """Returns the sum of squared distances from each point to the mean of its cluster, in
    `f64`."""
    points = points.astype(np.float64)
    members = [points[labels == cluster] for cluster in range(clusters)]
    return float(sum(((cluster - cluster.mean(axis=0)) ** 2).sum() for cluster in members if len(cluster)))


def nearest_centroid_sse(points: np.ndarray, centroids: np.ndarray) -> float:
    """Returns the sum of squared distances from each point to its nearest centroid, in
    `f64`."""
    return float(cdist(points.astype(np.float64), centroids.astype(np.float64), "sqeuclidean").min(axis=1).sum())


def dbscan_checks(binary: str, fixture: DbscanFixture, path: Path) -> Iterator[Check]:
    """Yields the comparisons of Campion's DBSCAN with scikit-learn's on one fixture, and
    the definition checks of both outputs."""
    distances = cdist(fixture.points, fixture.points)
    neighbours = distances <= fixture.eps
    is_core = neighbours.sum(axis=1) >= fixture.min_points
    record = campion(binary, "dbscan", path, "--eps", repr(fixture.eps), "--min-points", str(fixture.min_points))
    ours = np.array([-1 if label is None else label for label in record["solution"]["certificate"]["labels"]])
    reference = DBSCAN(eps=fixture.eps, min_samples=fixture.min_points, metric="precomputed").fit(distances)
    theirs = reference.labels_
    yield "sklearn core points", sorted(reference.core_sample_indices_.tolist()), np.flatnonzero(is_core).tolist()
    yield "core components", canonical(ours[is_core]), canonical(theirs[is_core])
    yield "core components def", canonical(ours[is_core]), core_components(neighbours, is_core)
    yield "campion border/noise", definition_violations(ours, neighbours, is_core), 0
    yield "sklearn border/noise", definition_violations(theirs, neighbours, is_core), 0


def canonical(labels: np.ndarray) -> list[int]:
    """Renumbers labels in order of first appearance, so that equal partitions compare
    equal."""
    seen: dict[int, int] = {}
    return [seen.setdefault(int(label), len(seen)) for label in labels]


def core_components(neighbours: np.ndarray, is_core: np.ndarray) -> list[int]:
    """Returns the connected components of the core points under the neighbour relation,
    numbered in order of first appearance."""
    _, labels = connected_components(neighbours[np.ix_(is_core, is_core)], directed=False)
    return canonical(labels)


def definition_violations(labels: np.ndarray, neighbours: np.ndarray, is_core: np.ndarray) -> int:
    """Returns the number of points whose label, -1 for noise, breaks the definition: a
    core point must be in a cluster, another point within eps of a core point in the
    cluster of one such core point, and every other point noise."""
    violations = 0
    for point, label in enumerate(labels):
        core_neighbours = np.flatnonzero(neighbours[point] & is_core)
        if is_core[point]:
            violations += int(label < 0)
        elif len(core_neighbours):
            violations += int(label not in labels[core_neighbours])
        else:
            violations += int(label != -1)
    return violations


def linkage_checks(binary: str, fixture: LinkageFixture, path: Path) -> Iterator[Check]:
    """Yields, for each method, the replay check of Campion's dendrogram and, on a tie-free
    fixture, the comparison of its heights with SciPy's."""
    if not fixture.has_ties:
        distances = pdist(fixture.points)
        yield "fixture tie-free", len(np.unique(distances)) == len(distances), True
    for method in LINKAGE_METHODS:
        record = campion(binary, "linkage", path, "--method", method)
        merges = record["solution"]["certificate"]["dendrogram"]["merges"]
        yield f"{method} replay", replay_violations(fixture.points, method, merges), 0
        if not fixture.has_ties:
            ours = [merge["height"] for merge in merges]
            theirs = linkage(fixture.points, method=method)[:, 2]
            agrees = np.allclose(ours, theirs, rtol=HEIGHT_TOLERANCE, atol=0.0)
            yield f"{method} heights", agrees, True


def replay_violations(points: np.ndarray, method: str, merges: list[dict[str, Any]]) -> int:
    """Returns the number of merges that do not join two current clusters at least as
    close as any other pair under `method`, at that height, into a cluster of the reported
    size. Merge i forms cluster n + i, as in SciPy."""
    clusters: dict[int, list[int]] = {point: [point] for point in range(len(points))}
    violations = int(len(merges) != len(points) - 1)
    for step, merge in enumerate(merges):
        first, second = merge["first"], merge["second"]
        if first not in clusters or second not in clusters or first == second:
            return violations + len(merges) - step
        joined = linkage_distance(points, clusters[first], clusters[second], method)
        closest = min(linkage_distance(points, clusters[a], clusters[b], method) for a, b in combinations(clusters, 2))
        is_closest = joined <= closest * (1 + HEIGHT_TOLERANCE)
        is_height = np.isclose(merge["height"], joined, rtol=HEIGHT_TOLERANCE, atol=0.0)
        members = clusters.pop(first) + clusters.pop(second)
        violations += int(not (is_closest and is_height and merge["size"] == len(members)))
        clusters[len(points) + step] = members
    return violations


def linkage_distance(points: np.ndarray, first: list[int], second: list[int], method: str) -> float:
    """Returns the linkage between two clusters of points by its definition: the least,
    largest or mean Euclidean distance between their members, or for Ward sqrt(2 ΔSSE),
    where ΔSSE is the rise in the sum of squared distances to the means that merging
    them causes."""
    if method == "ward":
        a, b = points[first], points[second]
        gap = ((a.mean(axis=0) - b.mean(axis=0)) ** 2).sum()
        return float(np.sqrt(2 * len(a) * len(b) / (len(a) + len(b)) * gap))
    distances = cdist(points[first], points[second])
    match method:
        case "single":
            return float(np.min(distances))
        case "complete":
            return float(np.max(distances))
        case "average":
            return float(distances.mean())
    raise ValueError(f"no linkage {method}")
