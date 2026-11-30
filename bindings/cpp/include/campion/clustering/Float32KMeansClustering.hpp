#ifndef CAMPION_clustering_Float32KMeansClustering_HPP
#define CAMPION_clustering_Float32KMeansClustering_HPP

#include "Float32KMeansClustering.d.hpp"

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

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Float32KMeansClustering_labels(const campion::clustering::capi::Float32KMeansClustering* self);

    campion::diplomat::capi::DiplomatF32View campion_clustering_Float32KMeansClustering_centroids(const campion::clustering::capi::Float32KMeansClustering* self);

    double campion_clustering_Float32KMeansClustering_cost(const campion::clustering::capi::Float32KMeansClustering* self);

    void campion_clustering_Float32KMeansClustering_destroy(Float32KMeansClustering* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::clustering::Float32KMeansClustering::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Float32KMeansClustering_labels(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const float> campion::clustering::Float32KMeansClustering::centroids() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Float32KMeansClustering_centroids(this->AsFFI());
    return campion::diplomat::span<const float>(result.data, result.len);
}

inline double campion::clustering::Float32KMeansClustering::cost() const {
    auto result = campion::clustering::capi::campion_clustering_Float32KMeansClustering_cost(this->AsFFI());
    return result;
}

inline const campion::clustering::capi::Float32KMeansClustering* campion::clustering::Float32KMeansClustering::AsFFI() const {
    return reinterpret_cast<const campion::clustering::capi::Float32KMeansClustering*>(this);
}

inline campion::clustering::capi::Float32KMeansClustering* campion::clustering::Float32KMeansClustering::AsFFI() {
    return reinterpret_cast<campion::clustering::capi::Float32KMeansClustering*>(this);
}

inline const campion::clustering::Float32KMeansClustering* campion::clustering::Float32KMeansClustering::FromFFI(const campion::clustering::capi::Float32KMeansClustering* ptr) {
    return reinterpret_cast<const campion::clustering::Float32KMeansClustering*>(ptr);
}

inline campion::clustering::Float32KMeansClustering* campion::clustering::Float32KMeansClustering::FromFFI(campion::clustering::capi::Float32KMeansClustering* ptr) {
    return reinterpret_cast<campion::clustering::Float32KMeansClustering*>(ptr);
}

inline void campion::clustering::Float32KMeansClustering::operator delete(void* ptr) {
    campion::clustering::capi::campion_clustering_Float32KMeansClustering_destroy(reinterpret_cast<campion::clustering::capi::Float32KMeansClustering*>(ptr));
}


#endif // CAMPION_clustering_Float32KMeansClustering_HPP
