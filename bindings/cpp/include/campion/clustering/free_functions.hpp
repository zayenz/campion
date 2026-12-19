#ifndef CAMPION_clustering_free_functions_HPP
#define CAMPION_clustering_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "ClusteringError.hpp"
#include "DbscanClustering.hpp"
#include "Float32KMeansClustering.hpp"
#include "Float64Dendrogram.hpp"
#include "Float64KCenterClustering.hpp"
#include "Float64KMeansClustering.hpp"
#include "Float64KMedoidsClustering.hpp"
#include "Initialisation.hpp"
#include "Int64Dendrogram.hpp"
#include "Int64KCenterClustering.hpp"
#include "Int64KMedoidsClustering.hpp"
#include "LinkageMethod.hpp"
#include "MiniBatchOptions.hpp"
#include "Seeding.hpp"
#include "../diplomat_runtime.hpp"


namespace campion::clustering {
namespace capi {
    extern "C" {

    typedef struct campion_clustering_brute_force_float32_result {union {campion::clustering::capi::Float32KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_brute_force_float32_result;
    campion_clustering_brute_force_float32_result campion_clustering_brute_force_float32(campion::diplomat::capi::DiplomatF32View coordinates, size_t point_count, size_t dimension, size_t clusters);

    typedef struct campion_clustering_brute_force_float64_result {union {campion::clustering::capi::Float64KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_brute_force_float64_result;
    campion_clustering_brute_force_float64_result campion_clustering_brute_force_float64(campion::diplomat::capi::DiplomatF64View coordinates, size_t point_count, size_t dimension, size_t clusters);

    typedef struct campion_clustering_dbscan_float64_result {union {campion::clustering::capi::DbscanClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_dbscan_float64_result;
    campion_clustering_dbscan_float64_result campion_clustering_dbscan_float64(campion::diplomat::capi::DiplomatF64View entries, size_t objects, double eps, size_t min_points);

    typedef struct campion_clustering_dbscan_int64_result {union {campion::clustering::capi::DbscanClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_dbscan_int64_result;
    campion_clustering_dbscan_int64_result campion_clustering_dbscan_int64(campion::diplomat::capi::DiplomatI64View entries, size_t objects, int64_t eps, size_t min_points);

    typedef struct campion_clustering_dbscan_plane_float32_result {union {campion::clustering::capi::DbscanClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_dbscan_plane_float32_result;
    campion_clustering_dbscan_plane_float32_result campion_clustering_dbscan_plane_float32(campion::diplomat::capi::DiplomatF32View coordinates, size_t point_count, size_t dimension, double eps, size_t min_points);

    typedef struct campion_clustering_dbscan_plane_float64_result {union {campion::clustering::capi::DbscanClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_dbscan_plane_float64_result;
    campion_clustering_dbscan_plane_float64_result campion_clustering_dbscan_plane_float64(campion::diplomat::capi::DiplomatF64View coordinates, size_t point_count, size_t dimension, double eps, size_t min_points);

    typedef struct campion_clustering_hamerly_float32_result {union {campion::clustering::capi::Float32KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_hamerly_float32_result;
    campion_clustering_hamerly_float32_result campion_clustering_hamerly_float32(campion::diplomat::capi::DiplomatF32View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::capi::Seeding seeding, uint64_t seed, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_hamerly_float64_result {union {campion::clustering::capi::Float64KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_hamerly_float64_result;
    campion_clustering_hamerly_float64_result campion_clustering_hamerly_float64(campion::diplomat::capi::DiplomatF64View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::capi::Seeding seeding, uint64_t seed, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_hamerly_from_float32_result {union {campion::clustering::capi::Float32KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_hamerly_from_float32_result;
    campion_clustering_hamerly_from_float32_result campion_clustering_hamerly_from_float32(campion::diplomat::capi::DiplomatF32View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::diplomat::capi::DiplomatUsizeView initial_centres, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_hamerly_from_float64_result {union {campion::clustering::capi::Float64KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_hamerly_from_float64_result;
    campion_clustering_hamerly_from_float64_result campion_clustering_hamerly_from_float64(campion::diplomat::capi::DiplomatF64View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::diplomat::capi::DiplomatUsizeView initial_centres, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_kcenter_float64_result {union {campion::clustering::capi::Float64KCenterClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_kcenter_float64_result;
    campion_clustering_kcenter_float64_result campion_clustering_kcenter_float64(campion::diplomat::capi::DiplomatF64View entries, size_t objects, size_t clusters, size_t start, bool is_metric);

    typedef struct campion_clustering_kcenter_int64_result {union {campion::clustering::capi::Int64KCenterClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_kcenter_int64_result;
    campion_clustering_kcenter_int64_result campion_clustering_kcenter_int64(campion::diplomat::capi::DiplomatI64View entries, size_t objects, size_t clusters, size_t start, bool is_metric);

    typedef struct campion_clustering_kcenter_random_float64_result {union {campion::clustering::capi::Float64KCenterClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_kcenter_random_float64_result;
    campion_clustering_kcenter_random_float64_result campion_clustering_kcenter_random_float64(campion::diplomat::capi::DiplomatF64View entries, size_t objects, size_t clusters, uint64_t seed, bool is_metric);

    typedef struct campion_clustering_kcenter_random_int64_result {union {campion::clustering::capi::Int64KCenterClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_kcenter_random_int64_result;
    campion_clustering_kcenter_random_int64_result campion_clustering_kcenter_random_int64(campion::diplomat::capi::DiplomatI64View entries, size_t objects, size_t clusters, uint64_t seed, bool is_metric);

    typedef struct campion_clustering_kmeans_1d_float32_result {union {campion::clustering::capi::Float32KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_kmeans_1d_float32_result;
    campion_clustering_kmeans_1d_float32_result campion_clustering_kmeans_1d_float32(campion::diplomat::capi::DiplomatF32View coordinates, size_t point_count, size_t dimension, size_t clusters);

    typedef struct campion_clustering_kmeans_1d_float64_result {union {campion::clustering::capi::Float64KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_kmeans_1d_float64_result;
    campion_clustering_kmeans_1d_float64_result campion_clustering_kmeans_1d_float64(campion::diplomat::capi::DiplomatF64View coordinates, size_t point_count, size_t dimension, size_t clusters);

    typedef struct campion_clustering_kmedoids_float64_result {union {campion::clustering::capi::Float64KMedoidsClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_kmedoids_float64_result;
    campion_clustering_kmedoids_float64_result campion_clustering_kmedoids_float64(campion::diplomat::capi::DiplomatF64View entries, size_t objects, size_t clusters, campion::clustering::capi::Initialisation initialisation, uint64_t seed, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_kmedoids_int64_result {union {campion::clustering::capi::Int64KMedoidsClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_kmedoids_int64_result;
    campion_clustering_kmedoids_int64_result campion_clustering_kmedoids_int64(campion::diplomat::capi::DiplomatI64View entries, size_t objects, size_t clusters, campion::clustering::capi::Initialisation initialisation, uint64_t seed, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_linkage_float64_result {union {campion::clustering::capi::Float64Dendrogram* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_linkage_float64_result;
    campion_clustering_linkage_float64_result campion_clustering_linkage_float64(campion::diplomat::capi::DiplomatF64View entries, size_t objects, campion::clustering::capi::LinkageMethod method);

    typedef struct campion_clustering_linkage_int64_result {union {campion::clustering::capi::Int64Dendrogram* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_linkage_int64_result;
    campion_clustering_linkage_int64_result campion_clustering_linkage_int64(campion::diplomat::capi::DiplomatI64View entries, size_t objects, campion::clustering::capi::LinkageMethod method);

    typedef struct campion_clustering_lloyd_float32_result {union {campion::clustering::capi::Float32KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_lloyd_float32_result;
    campion_clustering_lloyd_float32_result campion_clustering_lloyd_float32(campion::diplomat::capi::DiplomatF32View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::capi::Seeding seeding, uint64_t seed, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_lloyd_float64_result {union {campion::clustering::capi::Float64KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_lloyd_float64_result;
    campion_clustering_lloyd_float64_result campion_clustering_lloyd_float64(campion::diplomat::capi::DiplomatF64View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::capi::Seeding seeding, uint64_t seed, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_lloyd_from_float32_result {union {campion::clustering::capi::Float32KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_lloyd_from_float32_result;
    campion_clustering_lloyd_from_float32_result campion_clustering_lloyd_from_float32(campion::diplomat::capi::DiplomatF32View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::diplomat::capi::DiplomatUsizeView initial_centres, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_lloyd_from_float64_result {union {campion::clustering::capi::Float64KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_lloyd_from_float64_result;
    campion_clustering_lloyd_from_float64_result campion_clustering_lloyd_from_float64(campion::diplomat::capi::DiplomatF64View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::diplomat::capi::DiplomatUsizeView initial_centres, campion::diplomat::capi::OptionU32 max_iterations);

    typedef struct campion_clustering_minibatch_float32_result {union {campion::clustering::capi::Float32KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_minibatch_float32_result;
    campion_clustering_minibatch_float32_result campion_clustering_minibatch_float32(campion::diplomat::capi::DiplomatF32View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::capi::MiniBatchOptions options);

    typedef struct campion_clustering_minibatch_float64_result {union {campion::clustering::capi::Float64KMeansClustering* ok; campion::clustering::capi::ClusteringError err;}; bool is_ok;} campion_clustering_minibatch_float64_result;
    campion_clustering_minibatch_float64_result campion_clustering_minibatch_float64(campion::diplomat::capi::DiplomatF64View coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::capi::MiniBatchOptions options);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::clustering {

inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError> brute_force(campion::diplomat::span<const float> coordinates, size_t point_count, size_t dimension, size_t clusters) {
    auto result = campion::clustering::capi::campion_clustering_brute_force_float32({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float32KMeansClustering>>(std::unique_ptr<campion::clustering::Float32KMeansClustering>(campion::clustering::Float32KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError> brute_force(campion::diplomat::span<const double> coordinates, size_t point_count, size_t dimension, size_t clusters) {
    auto result = campion::clustering::capi::campion_clustering_brute_force_float64({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KMeansClustering>>(std::unique_ptr<campion::clustering::Float64KMeansClustering>(campion::clustering::Float64KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError> dbscan(campion::diplomat::span<const double> entries, size_t objects, double eps, size_t min_points) {
    auto result = campion::clustering::capi::campion_clustering_dbscan_float64({entries.data(), entries.size()},
        objects,
        eps,
        min_points);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::DbscanClustering>>(std::unique_ptr<campion::clustering::DbscanClustering>(campion::clustering::DbscanClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError> dbscan(campion::diplomat::span<const int64_t> entries, size_t objects, int64_t eps, size_t min_points) {
    auto result = campion::clustering::capi::campion_clustering_dbscan_int64({entries.data(), entries.size()},
        objects,
        eps,
        min_points);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::DbscanClustering>>(std::unique_ptr<campion::clustering::DbscanClustering>(campion::clustering::DbscanClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError> dbscan_plane(campion::diplomat::span<const float> coordinates, size_t point_count, size_t dimension, double eps, size_t min_points) {
    auto result = campion::clustering::capi::campion_clustering_dbscan_plane_float32({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        eps,
        min_points);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::DbscanClustering>>(std::unique_ptr<campion::clustering::DbscanClustering>(campion::clustering::DbscanClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError> dbscan_plane(campion::diplomat::span<const double> coordinates, size_t point_count, size_t dimension, double eps, size_t min_points) {
    auto result = campion::clustering::capi::campion_clustering_dbscan_plane_float64({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        eps,
        min_points);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::DbscanClustering>>(std::unique_ptr<campion::clustering::DbscanClustering>(campion::clustering::DbscanClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::DbscanClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError> hamerly(campion::diplomat::span<const float> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::Seeding seeding, uint64_t seed, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_hamerly_float32({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        seeding.AsFFI(),
        seed,
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float32KMeansClustering>>(std::unique_ptr<campion::clustering::Float32KMeansClustering>(campion::clustering::Float32KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError> hamerly(campion::diplomat::span<const double> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::Seeding seeding, uint64_t seed, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_hamerly_float64({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        seeding.AsFFI(),
        seed,
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KMeansClustering>>(std::unique_ptr<campion::clustering::Float64KMeansClustering>(campion::clustering::Float64KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError> hamerly_from(campion::diplomat::span<const float> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::diplomat::span<const size_t> initial_centres, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_hamerly_from_float32({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        {initial_centres.data(), initial_centres.size()},
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float32KMeansClustering>>(std::unique_ptr<campion::clustering::Float32KMeansClustering>(campion::clustering::Float32KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError> hamerly_from(campion::diplomat::span<const double> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::diplomat::span<const size_t> initial_centres, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_hamerly_from_float64({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        {initial_centres.data(), initial_centres.size()},
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KMeansClustering>>(std::unique_ptr<campion::clustering::Float64KMeansClustering>(campion::clustering::Float64KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KCenterClustering>, campion::clustering::ClusteringError> kcenter(campion::diplomat::span<const double> entries, size_t objects, size_t clusters, size_t start, bool is_metric) {
    auto result = campion::clustering::capi::campion_clustering_kcenter_float64({entries.data(), entries.size()},
        objects,
        clusters,
        start,
        is_metric);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KCenterClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KCenterClustering>>(std::unique_ptr<campion::clustering::Float64KCenterClustering>(campion::clustering::Float64KCenterClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KCenterClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KCenterClustering>, campion::clustering::ClusteringError> kcenter(campion::diplomat::span<const int64_t> entries, size_t objects, size_t clusters, size_t start, bool is_metric) {
    auto result = campion::clustering::capi::campion_clustering_kcenter_int64({entries.data(), entries.size()},
        objects,
        clusters,
        start,
        is_metric);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KCenterClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Int64KCenterClustering>>(std::unique_ptr<campion::clustering::Int64KCenterClustering>(campion::clustering::Int64KCenterClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KCenterClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KCenterClustering>, campion::clustering::ClusteringError> kcenter_random(campion::diplomat::span<const double> entries, size_t objects, size_t clusters, uint64_t seed, bool is_metric) {
    auto result = campion::clustering::capi::campion_clustering_kcenter_random_float64({entries.data(), entries.size()},
        objects,
        clusters,
        seed,
        is_metric);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KCenterClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KCenterClustering>>(std::unique_ptr<campion::clustering::Float64KCenterClustering>(campion::clustering::Float64KCenterClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KCenterClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KCenterClustering>, campion::clustering::ClusteringError> kcenter_random(campion::diplomat::span<const int64_t> entries, size_t objects, size_t clusters, uint64_t seed, bool is_metric) {
    auto result = campion::clustering::capi::campion_clustering_kcenter_random_int64({entries.data(), entries.size()},
        objects,
        clusters,
        seed,
        is_metric);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KCenterClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Int64KCenterClustering>>(std::unique_ptr<campion::clustering::Int64KCenterClustering>(campion::clustering::Int64KCenterClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KCenterClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError> kmeans_1d(campion::diplomat::span<const float> coordinates, size_t point_count, size_t dimension, size_t clusters) {
    auto result = campion::clustering::capi::campion_clustering_kmeans_1d_float32({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float32KMeansClustering>>(std::unique_ptr<campion::clustering::Float32KMeansClustering>(campion::clustering::Float32KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError> kmeans_1d(campion::diplomat::span<const double> coordinates, size_t point_count, size_t dimension, size_t clusters) {
    auto result = campion::clustering::capi::campion_clustering_kmeans_1d_float64({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KMeansClustering>>(std::unique_ptr<campion::clustering::Float64KMeansClustering>(campion::clustering::Float64KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMedoidsClustering>, campion::clustering::ClusteringError> kmedoids(campion::diplomat::span<const double> entries, size_t objects, size_t clusters, campion::clustering::Initialisation initialisation, uint64_t seed, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_kmedoids_float64({entries.data(), entries.size()},
        objects,
        clusters,
        initialisation.AsFFI(),
        seed,
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMedoidsClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KMedoidsClustering>>(std::unique_ptr<campion::clustering::Float64KMedoidsClustering>(campion::clustering::Float64KMedoidsClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMedoidsClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KMedoidsClustering>, campion::clustering::ClusteringError> kmedoids(campion::diplomat::span<const int64_t> entries, size_t objects, size_t clusters, campion::clustering::Initialisation initialisation, uint64_t seed, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_kmedoids_int64({entries.data(), entries.size()},
        objects,
        clusters,
        initialisation.AsFFI(),
        seed,
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KMedoidsClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Int64KMedoidsClustering>>(std::unique_ptr<campion::clustering::Int64KMedoidsClustering>(campion::clustering::Int64KMedoidsClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Int64KMedoidsClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64Dendrogram>, campion::clustering::ClusteringError> linkage(campion::diplomat::span<const double> entries, size_t objects, campion::clustering::LinkageMethod method) {
    auto result = campion::clustering::capi::campion_clustering_linkage_float64({entries.data(), entries.size()},
        objects,
        method.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64Dendrogram>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64Dendrogram>>(std::unique_ptr<campion::clustering::Float64Dendrogram>(campion::clustering::Float64Dendrogram::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64Dendrogram>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Int64Dendrogram>, campion::clustering::ClusteringError> linkage(campion::diplomat::span<const int64_t> entries, size_t objects, campion::clustering::LinkageMethod method) {
    auto result = campion::clustering::capi::campion_clustering_linkage_int64({entries.data(), entries.size()},
        objects,
        method.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Int64Dendrogram>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Int64Dendrogram>>(std::unique_ptr<campion::clustering::Int64Dendrogram>(campion::clustering::Int64Dendrogram::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Int64Dendrogram>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError> lloyd(campion::diplomat::span<const float> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::Seeding seeding, uint64_t seed, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_lloyd_float32({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        seeding.AsFFI(),
        seed,
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float32KMeansClustering>>(std::unique_ptr<campion::clustering::Float32KMeansClustering>(campion::clustering::Float32KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError> lloyd(campion::diplomat::span<const double> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::Seeding seeding, uint64_t seed, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_lloyd_float64({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        seeding.AsFFI(),
        seed,
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KMeansClustering>>(std::unique_ptr<campion::clustering::Float64KMeansClustering>(campion::clustering::Float64KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError> lloyd_from(campion::diplomat::span<const float> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::diplomat::span<const size_t> initial_centres, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_lloyd_from_float32({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        {initial_centres.data(), initial_centres.size()},
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float32KMeansClustering>>(std::unique_ptr<campion::clustering::Float32KMeansClustering>(campion::clustering::Float32KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError> lloyd_from(campion::diplomat::span<const double> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::diplomat::span<const size_t> initial_centres, std::optional<uint32_t> max_iterations) {
    auto result = campion::clustering::capi::campion_clustering_lloyd_from_float64({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        {initial_centres.data(), initial_centres.size()},
        max_iterations.has_value() ? (campion::diplomat::capi::OptionU32{ { max_iterations.value() }, true }) : (campion::diplomat::capi::OptionU32{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KMeansClustering>>(std::unique_ptr<campion::clustering::Float64KMeansClustering>(campion::clustering::Float64KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError> minibatch(campion::diplomat::span<const float> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::MiniBatchOptions options) {
    auto result = campion::clustering::capi::campion_clustering_minibatch_float32({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float32KMeansClustering>>(std::unique_ptr<campion::clustering::Float32KMeansClustering>(campion::clustering::Float32KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float32KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError> minibatch(campion::diplomat::span<const double> coordinates, size_t point_count, size_t dimension, size_t clusters, campion::clustering::MiniBatchOptions options) {
    auto result = campion::clustering::capi::campion_clustering_minibatch_float64({coordinates.data(), coordinates.size()},
        point_count,
        dimension,
        clusters,
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Ok<std::unique_ptr<campion::clustering::Float64KMeansClustering>>(std::unique_ptr<campion::clustering::Float64KMeansClustering>(campion::clustering::Float64KMeansClustering::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clustering::Float64KMeansClustering>, campion::clustering::ClusteringError>(campion::diplomat::Err<campion::clustering::ClusteringError>(campion::clustering::ClusteringError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_clustering_free_functions_HPP
