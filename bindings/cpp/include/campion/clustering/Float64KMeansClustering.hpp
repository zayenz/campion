#ifndef CAMPION_clustering_Float64KMeansClustering_HPP
#define CAMPION_clustering_Float64KMeansClustering_HPP

#include "Float64KMeansClustering.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clustering {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Float64KMeansClustering_labels(const campion::clustering::capi::Float64KMeansClustering* self);

    campion::diplomat::capi::DiplomatF64View campion_clustering_Float64KMeansClustering_centroids(const campion::clustering::capi::Float64KMeansClustering* self);

    double campion_clustering_Float64KMeansClustering_cost(const campion::clustering::capi::Float64KMeansClustering* self);

    void campion_clustering_Float64KMeansClustering_destroy(Float64KMeansClustering* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::clustering::Float64KMeansClustering::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Float64KMeansClustering_labels(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::clustering::Float64KMeansClustering::centroids() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Float64KMeansClustering_centroids(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline double campion::clustering::Float64KMeansClustering::cost() const {
    auto result = campion::clustering::capi::campion_clustering_Float64KMeansClustering_cost(this->AsFFI());
    return result;
}

inline const campion::clustering::capi::Float64KMeansClustering* campion::clustering::Float64KMeansClustering::AsFFI() const {
    return reinterpret_cast<const campion::clustering::capi::Float64KMeansClustering*>(this);
}

inline campion::clustering::capi::Float64KMeansClustering* campion::clustering::Float64KMeansClustering::AsFFI() {
    return reinterpret_cast<campion::clustering::capi::Float64KMeansClustering*>(this);
}

inline const campion::clustering::Float64KMeansClustering* campion::clustering::Float64KMeansClustering::FromFFI(const campion::clustering::capi::Float64KMeansClustering* ptr) {
    return reinterpret_cast<const campion::clustering::Float64KMeansClustering*>(ptr);
}

inline campion::clustering::Float64KMeansClustering* campion::clustering::Float64KMeansClustering::FromFFI(campion::clustering::capi::Float64KMeansClustering* ptr) {
    return reinterpret_cast<campion::clustering::Float64KMeansClustering*>(ptr);
}

inline void campion::clustering::Float64KMeansClustering::operator delete(void* ptr) {
    campion::clustering::capi::campion_clustering_Float64KMeansClustering_destroy(reinterpret_cast<campion::clustering::capi::Float64KMeansClustering*>(ptr));
}


#endif // CAMPION_clustering_Float64KMeansClustering_HPP
