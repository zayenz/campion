#include <campion/clustering/ClusteringError.hpp>
#include <campion/clustering/DbscanClustering.hpp>
#include <campion/clustering/Float32KMeansClustering.hpp>
#include <campion/clustering/Float64Dendrogram.hpp>
#include <campion/clustering/Float64KCenterClustering.hpp>
#include <campion/clustering/Float64KMeansClustering.hpp>
#include <campion/clustering/Float64KMedoidsClustering.hpp>
#include <campion/clustering/Initialisation.hpp>
#include <campion/clustering/Int64Dendrogram.hpp>
#include <campion/clustering/Int64KCenterClustering.hpp>
#include <campion/clustering/Int64KMedoidsClustering.hpp>
#include <campion/clustering/LinkageMethod.hpp>
#include <campion/clustering/MiniBatchOptions.hpp>
#include <campion/clustering/Points.hpp>
#include <campion/clustering/ReadError.hpp>
#include <campion/clustering/Seeding.hpp>
#include <campion/clustering/free_functions.hpp>

#include "check.hpp"

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <memory>
#include <optional>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace clustering = campion::clustering;
using clustering::ClusteringError;
using clustering::Initialisation;
using clustering::LinkageMethod;
using clustering::ReadError;
using clustering::Seeding;

/// The iteration cap of Lloyd's and Hamerly's algorithms on the command line.
constexpr uint32_t lloyd_iterations = 300;
/// The pass cap of FasterPAM on the command line.
constexpr uint32_t fasterpam_iterations = 100;

/// A k-means solve on `T` coordinates that seeds its initial centres: Lloyd's or Hamerly's.
template <typename T, typename Clustering>
using SeededSolve = campion::diplomat::result<std::unique_ptr<Clustering>, ClusteringError> (*)(
    campion::diplomat::span<const T>, size_t, size_t, size_t, Seeding, uint64_t, std::optional<uint32_t>);

/// A k-means solve that starts from initial centres: Lloyd's or Hamerly's.
using CentresSolve = campion::diplomat::result<std::unique_ptr<clustering::Float64KMeansClustering>, ClusteringError> (
        *)(campion::diplomat::span<const double>, size_t, size_t, size_t, campion::diplomat::span<const size_t>,
           std::optional<uint32_t>);

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

/// Returns the bytes of a fixture of `crates/campion-clustering/tests/fixtures`.
std::vector<uint8_t> fixture_bytes(const std::string &name) {
    std::ifstream file(CAMPION_CLUSTERING_FIXTURES "/" + name, std::ios::binary);
    expect(file.is_open());
    return {std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};
}

/// The points of a `.points` fixture, row-major.
struct Fixture {
    std::vector<double> coordinates;
    size_t point_count = 0;
    size_t dimension = 0;

    [[nodiscard]] std::vector<float> as_floats() const { return {coordinates.begin(), coordinates.end()}; }
};

Fixture read_fixture(const std::string &name) {
    const auto points = value_of(clustering::Points::read(fixture_bytes(name + ".points")));
    const auto coordinates = points->coordinates();
    return {
        .coordinates = {coordinates.begin(), coordinates.end()},
        .point_count = points->point_count(),
        .dimension = points->dimension(),
    };
}

/// Returns the n × n squared Euclidean distances between the points, summed axis by axis
/// as campion-clustering sums them, so the command line's matrix has the same entries.
std::vector<double> squared_distances(const Fixture &points) {
    std::vector<double> matrix;
    matrix.reserve(points.point_count * points.point_count);
    for (size_t first = 0; first < points.point_count; ++first) {
        for (size_t second = 0; second < points.point_count; ++second) {
            double sum = 0.0;
            for (size_t axis = 0; axis < points.dimension; ++axis) {
                const double difference = points.coordinates[(first * points.dimension) + axis] -
                                          points.coordinates[(second * points.dimension) + axis];
                sum += difference * difference;
            }
            matrix.push_back(sum);
        }
    }
    return matrix;
}

std::vector<double> distances(const Fixture &points) {
    std::vector<double> matrix = squared_distances(points);
    for (double &entry : matrix) {
        entry = std::sqrt(entry);
    }
    return matrix;
}

// The command-line tests in crates/campion-cli/tests/clustering.rs assert the same results
// for these fixtures and options.

void lloyd_and_hamerly_cluster_the_two_pairs() {
    const Fixture points = read_fixture("two-pairs");
    const std::vector<size_t> labels{0, 0, 1, 1};
    const std::array<SeededSolve<double, clustering::Float64KMeansClustering>, 2> solvers{
        clustering::lloyd,
        clustering::hamerly,
    };
    for (const auto solve : solvers) {
        const auto result = value_of(solve(points.coordinates, points.point_count, points.dimension, 2,
                                           Seeding::GreedyKMeansPlusPlus, 1, lloyd_iterations));
        expect(holds(result->labels(), labels));
        expect(holds(result->centroids(), {0.0, 0.5, 10.0, 10.5}));
        expect(result->cost() == 1.0);
    }
    const std::vector<float> floats = points.as_floats();
    const std::array<SeededSolve<float, clustering::Float32KMeansClustering>, 2> float_solvers{
        clustering::lloyd,
        clustering::hamerly,
    };
    for (const auto solve : float_solvers) {
        const auto result = value_of(
            solve(floats, points.point_count, points.dimension, 2, Seeding::GreedyKMeansPlusPlus, 1, std::nullopt));
        expect(holds(result->labels(), labels));
        expect(holds(result->centroids(), {0.0F, 0.5F, 10.0F, 10.5F}));
        expect(result->cost() == 1.0);
    }
}

void lloyd_and_hamerly_start_from_initial_centres() {
    const Fixture points = read_fixture("two-pairs");
    const std::vector<size_t> centres{3, 0};
    const std::array<CentresSolve, 2> solvers{clustering::lloyd_from, clustering::hamerly_from};
    for (const auto solve : solvers) {
        const auto result =
            value_of(solve(points.coordinates, points.point_count, points.dimension, 2, centres, std::nullopt));
        expect(holds(result->labels(), {1, 1, 0, 0}));
        expect(holds(result->centroids(), {10.0, 10.5, 0.0, 0.5}));
    }
    const std::vector<size_t> repeated{0, 0};
    expect(clustering::lloyd_from(points.coordinates, points.point_count, points.dimension, 2, repeated, std::nullopt)
               .err() == ClusteringError::RepeatedCentre);
}

void minibatch_keeps_its_trained_centroids() {
    const Fixture points = read_fixture("two-pairs");
    clustering::MiniBatchOptions options{
        .seeding = Seeding::GreedyKMeansPlusPlus,
        .seed = 1,
        .batch_size = 2,
        .max_iterations = 3,
    };

    const auto result =
        value_of(clustering::minibatch(points.coordinates, points.point_count, points.dimension, 2, options));
    expect(holds(result->labels(), {0, 0, 1, 1}));
    // The trained centroids are not the clusters' means, which give the cost.
    expect(holds(result->centroids(), {0.0, 1.0, 10.0, 10.500000000000002}));
    expect(result->cost() == 1.0);

    options.batch_size = 0;
    expect(clustering::minibatch(points.coordinates, points.point_count, points.dimension, 2, options).err() ==
           ClusteringError::ZeroBatchSize);
}

void kmeans_1d_proves_the_optimum_of_points_on_a_line() {
    const Fixture line = read_fixture("line");
    const auto result = value_of(clustering::kmeans_1d(line.coordinates, line.point_count, line.dimension, 2));
    expect(holds(result->labels(), {1, 0, 0, 1}));
    expect(holds(result->centroids(), {1.5, 7.0}));
    expect(result->cost() == 12.5);

    const Fixture points = read_fixture("two-pairs");
    expect(clustering::kmeans_1d(points.coordinates, points.point_count, points.dimension, 2).err() ==
           ClusteringError::NotOneDimensional);
}

void brute_force_finds_the_optimal_partition() {
    const Fixture points = read_fixture("two-pairs");
    const auto result = value_of(clustering::brute_force(points.coordinates, points.point_count, points.dimension, 2));
    expect(holds(result->labels(), {0, 0, 1, 1}));
    expect(result->cost() == 1.0);
}

void kmedoids_clusters_by_euclidean_distance() {
    const Fixture points = read_fixture("two-pairs");
    const auto result = value_of(
        clustering::kmedoids(distances(points), points.point_count, 2, Initialisation::Build, 0, fasterpam_iterations));
    expect(holds(result->medoids(), {1, 2}));
    expect(holds(result->labels(), {0, 0, 1, 1}));
    expect(result->cost() == 2.0);
}

void kcenter_bounds_the_radius_of_a_metric() {
    const Fixture points = read_fixture("two-pairs");
    const std::vector<double> matrix = distances(points);

    const auto result = value_of(clustering::kcenter(matrix, points.point_count, 2, 3, true));
    expect(holds(result->centres(), {3, 0}));
    expect(holds(result->labels(), {1, 1, 0, 0}));
    expect(result->radius() == 1.0);
    expect(result->lower_bound() == 0.5);

    expect(!value_of(clustering::kcenter(matrix, points.point_count, 2, 3, false))->lower_bound().has_value());
    expect(clustering::kcenter(matrix, points.point_count, 2, 4, true).err() == ClusteringError::StartOutOfRange);
}

void dbscan_labels_clusters_and_noise() {
    const Fixture points = read_fixture("two-pairs");
    const std::vector<double> matrix = distances(points);

    expect(holds(value_of(clustering::dbscan(matrix, points.point_count, 1.0, 2))->labels(), {0, 0, 1, 1}));
    expect(holds(value_of(clustering::dbscan(matrix, points.point_count, 1.0, 3))->labels(), {-1, -1, -1, -1}));
    expect(clustering::dbscan(matrix, points.point_count, 1.0, 0).err() == ClusteringError::NoMinPoints);
}

void dbscan_plane_gives_the_labels_of_the_matrix() {
    const Fixture points = read_fixture("two-pairs");
    const std::vector<double> matrix = distances(points);
    const std::vector<float> floats = points.as_floats();

    for (const double eps : {0.5, 1.0, 15.0}) {
        for (const size_t min_points : {1, 2, 3}) {
            const auto expected = value_of(clustering::dbscan(matrix, points.point_count, eps, min_points));
            const std::vector<int64_t> labels(expected->labels().begin(), expected->labels().end());
            expect(holds(value_of(clustering::dbscan_plane(points.coordinates, points.point_count, points.dimension,
                                                           eps, min_points))
                             ->labels(),
                         labels));
            expect(
                holds(value_of(clustering::dbscan_plane(floats, points.point_count, points.dimension, eps, min_points))
                          ->labels(),
                      labels));
        }
    }
    expect(holds(value_of(clustering::dbscan_plane(points.coordinates, points.point_count, 2, 1.0, 2))->labels(),
                 {0, 0, 1, 1}));
}

void dbscan_plane_refuses_points_outside_the_plane() {
    const std::vector<double> coordinates{0.0, 0.0, 0.0, 1.0, 1.0, 1.0};
    expect(clustering::dbscan_plane(coordinates, 2, 3, 1.0, 2).err() == ClusteringError::NotPlanar);
    expect(clustering::dbscan_plane(coordinates, 6, 1, 1.0, 2).err() == ClusteringError::NotPlanar);
    expect(clustering::dbscan_plane(coordinates, 2, 2, 1.0, 2).err() == ClusteringError::CoordinateCount);

    const std::vector<double> tiny{0.0, 1e-300};
    expect(clustering::dbscan_plane(tiny, 1, 2, 1.0, 2).err() == ClusteringError::CoordinateOutOfRange);
    expect(clustering::dbscan_plane(coordinates, 3, 2, -1.0, 2).err() == ClusteringError::InvalidEps);
}

void linkage_gives_the_merges_of_a_dendrogram() {
    const Fixture points = read_fixture("two-pairs");
    const auto dendrogram =
        value_of(clustering::linkage(squared_distances(points), points.point_count, LinkageMethod::Ward));
    expect(holds(dendrogram->firsts(), {0, 2, 4}));
    expect(holds(dendrogram->seconds(), {1, 3, 5}));
    expect(holds(dendrogram->heights(), {1.0, 1.0, 20.0}));
    expect(holds(dendrogram->sizes(), {2, 2, 4}));
}

void int64_matrices_keep_integer_costs() {
    // Objects at 0, 1, 10 and 12 on a line.
    const std::vector<int64_t> matrix{0, 1, 10, 12, 1, 0, 9, 11, 10, 9, 0, 2, 12, 11, 2, 0};

    const auto medoids = value_of(clustering::kmedoids(matrix, 4, 2, Initialisation::Build, 0, fasterpam_iterations));
    expect(medoids->cost() == 3);
    expect(value_of(clustering::kcenter(matrix, 4, 2, 0, true))->lower_bound() == 1);
    expect(holds(value_of(clustering::dbscan(matrix, 4, int64_t{2}, 2))->labels(), {0, 0, 1, 1}));

    const auto dendrogram = value_of(clustering::linkage(matrix, 4, LinkageMethod::Single));
    expect(holds(dendrogram->firsts(), {0, 2, 4}));
    expect(holds(dendrogram->seconds(), {1, 3, 5}));
    expect(holds(dendrogram->heights(), {1, 2, 9}));
    expect(holds(dendrogram->sizes(), {2, 2, 4}));
    expect(clustering::linkage(matrix, 4, LinkageMethod::Average).err() == ClusteringError::MethodNeedsFloat64);
}

void inputs_that_rust_refuses_are_errors() {
    const Fixture points = read_fixture("two-pairs");
    expect(clustering::lloyd(points.coordinates, points.point_count, 3, 2, Seeding::Uniform, 0, std::nullopt).err() ==
           ClusteringError::CoordinateCount);
    expect(clustering::lloyd(points.coordinates, points.point_count, points.dimension, 5, Seeding::Uniform, 0,
                             std::nullopt)
               .err() == ClusteringError::TooManyClusters);
    expect(
        clustering::lloyd(points.coordinates, points.point_count, points.dimension, 2, Seeding::Uniform, 0, 0).err() ==
        ClusteringError::ZeroIterations);

    const std::vector<double> asymmetric{0.0, 1.0, 2.0, 0.0};
    expect(clustering::kmedoids(asymmetric, 2, 1, Initialisation::Build, 0, std::nullopt).err() ==
           ClusteringError::Asymmetric);
    expect(clustering::kmedoids(asymmetric, 3, 1, Initialisation::Build, 0, std::nullopt).err() ==
           ClusteringError::EntryCount);

    const std::string not_points = "0 0\n1\n";
    const std::vector<uint8_t> bytes(not_points.begin(), not_points.end());
    expect(clustering::Points::read(bytes).err() == ReadError::RaggedRow);
}

void panic_is_returned_as_an_error() {
    const Fixture points = read_fixture("two-pairs");
    campion_test_panic_on_next_call();
    expect(clustering::brute_force(points.coordinates, points.point_count, points.dimension, 2).err() ==
           ClusteringError::Panic);
}

} // namespace

int main() try {
    lloyd_and_hamerly_cluster_the_two_pairs();
    lloyd_and_hamerly_start_from_initial_centres();
    minibatch_keeps_its_trained_centroids();
    kmeans_1d_proves_the_optimum_of_points_on_a_line();
    brute_force_finds_the_optimal_partition();
    kmedoids_clusters_by_euclidean_distance();
    kcenter_bounds_the_radius_of_a_metric();
    dbscan_labels_clusters_and_noise();
    dbscan_plane_gives_the_labels_of_the_matrix();
    dbscan_plane_refuses_points_outside_the_plane();
    linkage_gives_the_merges_of_a_dendrogram();
    int64_matrices_keep_integer_costs();
    inputs_that_rust_refuses_are_errors();
    panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
