"""Clustering of points, or of objects given by their dissimilarities, into
groups.

The k-means solvers take points as an array of shape (n, d) with dtype
`float32` or `float64` in the machine's byte order, and compute in that type.
`dbscan_plane` takes points of shape (n, 2) the same way and computes their
distances in `float64`. An aligned C-contiguous array is read in place. Other layouts are copied
first. Other dtypes raise `TypeError`, since nothing is cast implicitly,
and a list becomes the array NumPy gives it. The solve runs without the GIL, so
do not change the points while it runs.

k-medoids, k-center, `dbscan` and linkage take a square matrix of
dissimilarities with dtype `int64` or `float64`, which must be symmetric with a
zero diagonal and finite, non-negative entries. Build one from points with
SciPy's `scipy.spatial.distance.cdist`, for example.

Objects, labels, medoids and centres are indices counting from 0, as `int64`
arrays. Results match the Rust solvers and the command line exactly for the
same input and options. These are preview algorithms, so their API may still
change.
"""

from typing import Literal

import numpy as np
import numpy.typing as npt

from ._campion import clustering as _native

KMeansClustering = _native.KMeansClustering
KMedoidsClustering = _native.KMedoidsClustering
KCenterClustering = _native.KCenterClustering

Seeding = Literal["uniform", "k-means++", "greedy-k-means++"]
Method = Literal["single", "complete", "average", "ward"]

__all__ = [
    "KCenterClustering",
    "KMeansClustering",
    "KMedoidsClustering",
    "Method",
    "Seeding",
    "brute_force",
    "dbscan",
    "dbscan_plane",
    "hamerly",
    "kcenter",
    "kmeans_1d",
    "kmedoids",
    "linkage",
    "lloyd",
    "minibatch",
]


def lloyd(
    points: npt.ArrayLike,
    k: int,
    *,
    seeding: Seeding = "greedy-k-means++",
    seed: int = 0,
    max_iterations: int | None = 300,
    initial_centres: list[int] | None = None,
) -> KMeansClustering:
    """Splits `points` into `k` clusters at a local optimum of the partition
    SSE, from preview Lloyd's algorithm.

    It starts from centres chosen by `seeding` from `seed`, or from the points
    at `initial_centres`, one per cluster, and stops when no point moves or
    after `max_iterations` iterations; `None` runs until no point moves.

    `KMeansClustering.labels` holds each point's cluster, `centroids` the
    clusters' means as a (k, d) array of the points' dtype, and `cost` the
    partition SSE, the sum of squared distances from each point to the mean of
    its cluster.

    Raises `ValueError` if `points` do not have shape (n, d) with at least one
    point and dimension, or a coordinate is not finite, if `k` is zero or more
    than n, if `max_iterations` is zero, if `seeding` is unknown, if
    `initial_centres` are not `k` distinct points, or if the arithmetic leaves
    the finite range. Raises `TypeError` for another dtype.
    """
    return _native.lloyd(np.asarray(points), k, seeding, seed, max_iterations, initial_centres)


def hamerly(
    points: npt.ArrayLike,
    k: int,
    *,
    seeding: Seeding = "greedy-k-means++",
    seed: int = 0,
    max_iterations: int | None = 300,
    initial_centres: list[int] | None = None,
) -> KMeansClustering:
    """Returns what `lloyd` returns for the same arguments, from preview
    Hamerly's algorithm, which skips distance computations that bounds show
    cannot move a point.

    Raises as `lloyd` does.
    """
    return _native.hamerly(np.asarray(points), k, seeding, seed, max_iterations, initial_centres)


def minibatch(
    points: npt.ArrayLike,
    k: int,
    *,
    seeding: Seeding = "greedy-k-means++",
    seed: int = 0,
    batch_size: int = 1024,
    max_iterations: int = 100,
) -> KMeansClustering:
    """Splits `points` into `k` clusters from preview Sculley mini-batch
    k-means.

    From centres chosen by `seeding` from `seed`, it trains on
    `max_iterations` batches of `batch_size` points drawn with replacement,
    then labels every point with its nearest trained centroid. The
    `centroids` are the trained ones, which need not be the clusters' means;
    `cost` is the partition SSE of the labels.

    Raises as `lloyd` does, and `ValueError` if `batch_size` or
    `max_iterations` is zero.
    """
    return _native.minibatch(np.asarray(points), k, seeding, seed, batch_size, max_iterations)


def kmeans_1d(points: npt.ArrayLike, k: int) -> KMeansClustering:
    """Splits one-dimensional `points`, of shape (n, 1), into `k` clusters of
    least partition SSE, from preview exact one-dimensional k-means.

    Clusters are numbered from the smallest values up, and the centroids are
    the clusters' means.

    Raises as `lloyd` does, and `ValueError` if the points have more than one
    dimension.
    """
    return _native.kmeans_1d(np.asarray(points), k)


def brute_force(points: npt.ArrayLike, k: int) -> KMeansClustering:
    """Splits `points` into `k` clusters of least partition SSE by trying
    every partition, from the preview k-means oracle, for at most 12 points.

    Raises as `lloyd` does, and `ValueError` for more than 12 points.
    """
    return _native.brute_force(np.asarray(points), k)


def kmedoids(
    dissimilarities: npt.ArrayLike,
    k: int,
    *,
    initialisation: Literal["build", "random"] = "build",
    seed: int = 0,
    max_iterations: int | None = 100,
) -> KMedoidsClustering:
    """Chooses `k` objects as medoids so that the sum of each object's
    dissimilarity to its nearest medoid is small, from preview FasterPAM.

    It starts from BUILD, or from `k` objects drawn at random from `seed`, and
    makes at most `max_iterations` passes; `None` runs until no swap lowers the
    cost. `KMedoidsClustering.medoids` holds the medoids, `labels` each
    object's position among them, and `cost` the sum, with the matrix's
    dtype.

    Raises `ValueError` for a matrix that is not square or not a valid
    dissimilarity matrix, if `k` is zero or more than n, if `max_iterations` is
    zero, if `initialisation` is unknown, or if the sum could leave the cost
    type's range. Raises `TypeError` for another dtype.
    """
    return _native.kmedoids(np.asarray(dissimilarities), k, initialisation, seed, max_iterations)


def kcenter(
    dissimilarities: npt.ArrayLike,
    k: int,
    *,
    start: int | None = None,
    seed: int | None = None,
    metric: bool = False,
) -> KCenterClustering:
    """Chooses `k` objects as centres so that the largest dissimilarity of an
    object to its nearest centre is small, from preview Gonzalez's
    farthest-first traversal.

    The first centre is object `start`, by default 0, or one drawn at random
    from `seed` instead. `KCenterClustering.centres` holds the centres, `labels` each
    object's position among them, and `radius` the largest dissimilarity to a
    centre, with the matrix's dtype. Pass `metric=True` to declare that the
    matrix satisfies the triangle inequality, which is not checked; the radius
    is then at most twice the optimum, and `lower_bound` is a lower bound on
    the optimal radius, rounded up for `int64`. Otherwise, or for k = n, it is
    `None`.

    Raises `ValueError` for a matrix that is not square or not a valid
    dissimilarity matrix, if `k` is zero or more than n, if `start` is not an
    object, or if both `start` and `seed` are given. Raises `TypeError` for
    another dtype.
    """
    if start is not None and seed is not None:
        raise ValueError("give a start object or a seed, not both")
    return _native.kcenter(np.asarray(dissimilarities), k, start or 0, seed, metric)


def dbscan(dissimilarities: npt.ArrayLike, eps: float | np.integer, min_points: int) -> npt.NDArray[np.int64]:
    """Returns each object's cluster, numbered from 0, or -1 for noise, from
    preview DBSCAN.

    Objects at most `eps` apart are neighbours, and an object with at least
    `min_points` neighbours, itself included, is a core object, as in
    scikit-learn. On an `int64` matrix, an integer `eps` is used exactly, one
    above the largest `int64` covers every distance, and a float `eps` counts
    as its floor. On a `float64` matrix, `eps` is converted to a float.

    Raises `ValueError` for a matrix that is not square or not a valid
    dissimilarity matrix, if `eps` is negative or NaN, or if `min_points` is
    zero. Raises `TypeError` for another dtype.
    """
    if isinstance(eps, np.integer):
        eps = int(eps)
    return _native.dbscan(np.asarray(dissimilarities), eps, min_points)


def dbscan_plane(points: npt.ArrayLike, eps: float, min_points: int) -> npt.NDArray[np.int64]:
    """Returns the labels that `dbscan` returns over the Euclidean distances
    between two-dimensional `points`, without building that matrix, from
    preview DBSCAN on points in the plane.

    `points` has shape (n, 2). An R-tree finds each point's neighbours, so this
    serves point sets far too large for a matrix. Two points are neighbours
    exactly when their distance, computed in `float64` as the matrix's entries
    are, is at most `eps`, so even pairs at the boundary agree with `dbscan`.
    Each nonzero coordinate must have a magnitude between 2**-480 and 2**480;
    every `float32` coordinate does.

    Raises `ValueError` if `points` do not have shape (n, 2) with at least one
    point, or a coordinate is not finite or out of range, if `eps` is negative
    or NaN, or if `min_points` is zero. Raises `TypeError` for another dtype.
    """
    return _native.dbscan_plane(np.asarray(points), eps, min_points)


def linkage(dissimilarities: npt.ArrayLike, method: Method) -> npt.NDArray[np.float64]:
    """Returns the dendrogram of single, complete, average or Ward linkage as a
    SciPy linkage matrix, from preview hierarchical linkage.

    The matrix has shape (n - 1, 4) and dtype `float64`. Row i is a merge,
    which forms cluster n + i: its two children, the smaller id first, its
    height and the number of objects in it. Rows are in order of height.
    Ward linkage takes the entries as squared Euclidean distances between
    points, which is not checked, and its heights are as in SciPy.

    Raises `ValueError` for a matrix that is not square or not a valid
    dissimilarity matrix, for an unknown `method`, or if the heights could
    leave the cost type's range. Raises `TypeError` for another dtype, or for
    average or Ward linkage on an `int64` matrix.
    """
    return _native.linkage(np.asarray(dissimilarities), method)
