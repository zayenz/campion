from collections.abc import Callable
from pathlib import Path
from typing import Any

import gecode_iris as iris
import numpy as np
import numpy.typing as npt
import pytest
from campion import clustering
from campion._campion import clustering as native

CRATE = Path(__file__).parents[3] / "crates/campion-clustering"
POINTS_SPEC = iris.Spec.load(CRATE / "formats/points.iris")
COORDINATE_DTYPES = [np.float32, np.float64]
KMeansSolver = Callable[..., clustering.KMeansClustering]


def read_points(name: str) -> npt.NDArray[np.float64]:
    """Reads a points fixture with Iris, as an (n, d) `float64` array."""
    path = CRATE / "tests/fixtures" / f"{name}.points"
    coordinates = POINTS_SPEC.read(path.read_bytes(), origin=str(path)).array("coordinates")
    assert isinstance(coordinates, np.ndarray)
    return coordinates


def squared_distances(points: np.ndarray) -> npt.NDArray[np.float64]:
    """Returns the squared Euclidean distances between `points`, summed axis by axis
    as campion-clustering sums them, so the command line's matrix has the same
    entries."""
    differences = points[:, np.newaxis, :] - points[np.newaxis, :, :]
    return (differences**2).sum(axis=2)


def distances(points: np.ndarray) -> npt.NDArray[np.float64]:
    return np.sqrt(squared_distances(points))


# The command-line tests in crates/campion-cli/tests/clustering.rs assert the same
# results for these fixtures and options.
@pytest.mark.parametrize("dtype", COORDINATE_DTYPES)
@pytest.mark.parametrize("solve", [clustering.lloyd, clustering.hamerly])
def test_lloyd_and_hamerly_cluster_the_two_pairs(solve: KMeansSolver, dtype: Any):
    points = read_points("two-pairs").astype(dtype)

    result = solve(points, 2, seed=1)

    assert result.labels.tolist() == [0, 0, 1, 1]
    assert result.centroids.dtype == dtype
    assert result.centroids.tolist() == [[0.0, 0.5], [10.0, 10.5]]
    assert result.cost == 1.0


@pytest.mark.parametrize("solve", [clustering.lloyd, clustering.hamerly])
def test_lloyd_and_hamerly_start_from_initial_centres(solve: KMeansSolver):
    result = solve(read_points("two-pairs"), 2, initial_centres=[3, 0])

    assert result.labels.tolist() == [1, 1, 0, 0]
    assert result.centroids.tolist() == [[10.0, 10.5], [0.0, 0.5]]


def test_minibatch_keeps_its_trained_centroids():
    result = clustering.minibatch(read_points("two-pairs"), 2, seed=1, batch_size=2, max_iterations=3)

    assert result.labels.tolist() == [0, 0, 1, 1]
    assert result.centroids.tolist() == [[0.0, 1.0], [10.0, 10.500000000000002]]
    assert result.cost == 1.0


def test_kmeans_1d_proves_the_optimum_of_points_on_a_line():
    result = clustering.kmeans_1d(read_points("line"), 2)

    assert result.labels.tolist() == [1, 0, 0, 1]
    assert result.centroids.tolist() == [[1.5], [7.0]]
    assert result.cost == 12.5


def test_brute_force_finds_the_optimal_partition():
    result = clustering.brute_force(read_points("two-pairs"), 2)

    assert result.labels.tolist() == [0, 0, 1, 1]
    assert result.cost == 1.0


def test_kmedoids_clusters_by_euclidean_distance():
    result = clustering.kmedoids(distances(read_points("two-pairs")), 2)

    assert result.medoids.tolist() == [1, 2]
    assert result.labels.tolist() == [0, 0, 1, 1]
    assert result.cost == 2.0


def test_kcenter_bounds_the_radius_of_a_metric():
    matrix = distances(read_points("two-pairs"))

    result = clustering.kcenter(matrix, 2, start=3, metric=True)

    assert result.centres.tolist() == [3, 0]
    assert result.labels.tolist() == [1, 1, 0, 0]
    assert result.radius == 1.0
    assert result.lower_bound == 0.5
    assert clustering.kcenter(matrix, 2, start=3).lower_bound is None


def test_packed_coordinates_keep_their_byte_stride():
    records = np.zeros(3, dtype=[("value", "f8"), ("flag", "u1")])
    records["value"] = [1.0, 2.0, 3.0]
    points = records["value"].reshape(3, 1)
    result = clustering.lloyd(points, 1)
    assert result.centroids.tolist() == [[2.0]]
    assert result.cost == 2.0


def test_dbscan_keeps_integer_radii_exact():
    distance = 2**53 + 1
    matrix = np.array([[0, distance], [distance, 0]], dtype=np.int64)
    for radius in (distance, np.int64(distance), np.uint64(distance)):
        assert clustering.dbscan(matrix, radius, 2).tolist() == [0, 0]
    assert clustering.dbscan(matrix, distance - 1, 2).tolist() == [-1, -1]
    assert clustering.dbscan(matrix, float(distance), 2).tolist() == [-1, -1]
    assert clustering.dbscan(matrix, 2**63, 2).tolist() == [0, 0]
    with pytest.raises(ValueError, match="eps is NaN or negative"):
        clustering.dbscan(matrix, -1, 2)


def test_dbscan_floors_a_float_radius_on_an_int64_matrix():
    matrix = np.array([[0, 2], [2, 0]], dtype=np.int64)

    assert clustering.dbscan(matrix, 2.5, 2).tolist() == [0, 0]
    assert clustering.dbscan(matrix, 1.9, 2).tolist() == [-1, -1]


def test_dbscan_labels_clusters_and_noise():
    matrix = distances(read_points("two-pairs"))

    assert clustering.dbscan(matrix, 1.0, 2).tolist() == [0, 0, 1, 1]
    assert clustering.dbscan(matrix, 1.0, 3).tolist() == [-1, -1, -1, -1]


@pytest.mark.parametrize("dtype", COORDINATE_DTYPES)
def test_dbscan_plane_gives_the_labels_of_the_matrix(dtype: Any):
    rng = np.random.default_rng(7)
    blobs = [rng.normal(centre, 1.0, size=(60, 2)) for centre in (0.0, 6.0)]
    points = np.concatenate([*blobs, rng.uniform(-4.0, 10.0, size=(30, 2))]).astype(dtype)
    matrix = distances(points.astype(np.float64))

    for eps, min_points in [(0.5, 3), (1.0, 5), (2.0, 12)]:
        labels = clustering.dbscan(matrix, eps, min_points).tolist()
        assert {-1, 0} <= set(labels)
        assert clustering.dbscan_plane(points, eps, min_points).tolist() == labels


def test_dbscan_plane_refuses_points_outside_the_plane():
    points = read_points("two-pairs")

    with pytest.raises(ValueError, match=r"shape \(n, 2\), not \[8\]"):
        clustering.dbscan_plane(points.ravel(), 1.0, 2)
    with pytest.raises(ValueError, match="3 dimensions rather than two"):
        clustering.dbscan_plane(np.zeros((4, 3)), 1.0, 2)
    with pytest.raises(ValueError, match="outside the range"):
        clustering.dbscan_plane(np.array([[0.0, 1e-300]]), 1.0, 2)
    with pytest.raises(TypeError, match="float32 or float64"):
        clustering.dbscan_plane(points.astype(np.int64), 1.0, 2)


def test_linkage_gives_a_scipy_linkage_matrix():
    dendrogram = clustering.linkage(squared_distances(read_points("two-pairs")), "ward")

    assert dendrogram.shape == (3, 4)
    assert dendrogram.dtype == np.float64
    assert dendrogram.tolist() == [[0, 1, 1, 2], [2, 3, 1, 2], [4, 5, 20, 4]]


def test_int64_matrices_keep_integer_costs():
    # Objects at 0, 1, 10 and 12 on a line.
    matrix = np.array([[0, 1, 10, 12], [1, 0, 9, 11], [10, 9, 0, 2], [12, 11, 2, 0]])

    assert clustering.kmedoids(matrix, 2).cost == 3
    assert clustering.kcenter(matrix, 2, metric=True).lower_bound == 1
    assert clustering.linkage(matrix, "single").tolist() == [[0, 1, 1, 2], [2, 3, 2, 2], [4, 5, 9, 4]]
    with pytest.raises(TypeError, match="average linkage takes float64"):
        clustering.linkage(matrix, "average")


@pytest.mark.parametrize("dtype", COORDINATE_DTYPES)
def test_c_contiguous_points_are_read_without_a_copy(dtype: Any):
    points = read_points("two-pairs").astype(dtype)
    fortran = np.asfortranarray(points)

    assert native._coordinates_address(points) == points.ctypes.data
    assert native._coordinates_address(fortran) != fortran.ctypes.data
    assert clustering.lloyd(fortran, 2, seed=1).labels.tolist() == [0, 0, 1, 1]


def test_points_of_another_dtype_or_shape_are_refused():
    points = read_points("two-pairs")

    with pytest.raises(TypeError, match="float32 or float64"):
        clustering.lloyd(points.astype(np.int64), 2)
    with pytest.raises(TypeError, match="float32 or float64"):
        clustering.lloyd(points.astype(">f8"), 2)
    with pytest.raises(ValueError, match=r"shape \(n, d\), not \[8\]"):
        clustering.lloyd(points.ravel(), 2)
    with pytest.raises(ValueError, match="5 clusters are more than the 4 points"):
        clustering.lloyd(points, 5)


def test_matrices_that_are_not_square_or_symmetric_are_refused():
    with pytest.raises(ValueError, match="must be square"):
        clustering.kmedoids(np.zeros((2, 3)), 1)
    with pytest.raises(ValueError, match="differs from the one at row 0, column 1"):
        clustering.kmedoids(np.array([[0.0, 1.0], [2.0, 0.0]]), 1)
    with pytest.raises(TypeError, match="int64 or float64"):
        clustering.dbscan(np.zeros((2, 2), dtype=np.float32), 1.0, 1)
