#ifndef CAMPION_clustering_Float64KMedoidsClustering_HPP
#define CAMPION_clustering_Float64KMedoidsClustering_HPP

#include "Float64KMedoidsClustering.d.hpp"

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

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Float64KMedoidsClustering_medoids(const campion::clustering::capi::Float64KMedoidsClustering* self);

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Float64KMedoidsClustering_labels(const campion::clustering::capi::Float64KMedoidsClustering* self);

    double campion_clustering_Float64KMedoidsClustering_cost(const campion::clustering::capi::Float64KMedoidsClustering* self);

    void campion_clustering_Float64KMedoidsClustering_destroy(Float64KMedoidsClustering* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::clustering::Float64KMedoidsClustering::medoids() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Float64KMedoidsClustering_medoids(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::clustering::Float64KMedoidsClustering::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Float64KMedoidsClustering_labels(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline double campion::clustering::Float64KMedoidsClustering::cost() const {
    auto result = campion::clustering::capi::campion_clustering_Float64KMedoidsClustering_cost(this->AsFFI());
    return result;
}

inline const campion::clustering::capi::Float64KMedoidsClustering* campion::clustering::Float64KMedoidsClustering::AsFFI() const {
    return reinterpret_cast<const campion::clustering::capi::Float64KMedoidsClustering*>(this);
}

inline campion::clustering::capi::Float64KMedoidsClustering* campion::clustering::Float64KMedoidsClustering::AsFFI() {
    return reinterpret_cast<campion::clustering::capi::Float64KMedoidsClustering*>(this);
}

inline const campion::clustering::Float64KMedoidsClustering* campion::clustering::Float64KMedoidsClustering::FromFFI(const campion::clustering::capi::Float64KMedoidsClustering* ptr) {
    return reinterpret_cast<const campion::clustering::Float64KMedoidsClustering*>(ptr);
}

inline campion::clustering::Float64KMedoidsClustering* campion::clustering::Float64KMedoidsClustering::FromFFI(campion::clustering::capi::Float64KMedoidsClustering* ptr) {
    return reinterpret_cast<campion::clustering::Float64KMedoidsClustering*>(ptr);
}

inline void campion::clustering::Float64KMedoidsClustering::operator delete(void* ptr) {
    campion::clustering::capi::campion_clustering_Float64KMedoidsClustering_destroy(reinterpret_cast<campion::clustering::capi::Float64KMedoidsClustering*>(ptr));
}


#endif // CAMPION_clustering_Float64KMedoidsClustering_HPP
