#ifndef CAMPION_clustering_Int64KMedoidsClustering_HPP
#define CAMPION_clustering_Int64KMedoidsClustering_HPP

#include "Int64KMedoidsClustering.d.hpp"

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

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Int64KMedoidsClustering_medoids(const campion::clustering::capi::Int64KMedoidsClustering* self);

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Int64KMedoidsClustering_labels(const campion::clustering::capi::Int64KMedoidsClustering* self);

    int64_t campion_clustering_Int64KMedoidsClustering_cost(const campion::clustering::capi::Int64KMedoidsClustering* self);

    void campion_clustering_Int64KMedoidsClustering_destroy(Int64KMedoidsClustering* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::clustering::Int64KMedoidsClustering::medoids() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Int64KMedoidsClustering_medoids(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::clustering::Int64KMedoidsClustering::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Int64KMedoidsClustering_labels(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline int64_t campion::clustering::Int64KMedoidsClustering::cost() const {
    auto result = campion::clustering::capi::campion_clustering_Int64KMedoidsClustering_cost(this->AsFFI());
    return result;
}

inline const campion::clustering::capi::Int64KMedoidsClustering* campion::clustering::Int64KMedoidsClustering::AsFFI() const {
    return reinterpret_cast<const campion::clustering::capi::Int64KMedoidsClustering*>(this);
}

inline campion::clustering::capi::Int64KMedoidsClustering* campion::clustering::Int64KMedoidsClustering::AsFFI() {
    return reinterpret_cast<campion::clustering::capi::Int64KMedoidsClustering*>(this);
}

inline const campion::clustering::Int64KMedoidsClustering* campion::clustering::Int64KMedoidsClustering::FromFFI(const campion::clustering::capi::Int64KMedoidsClustering* ptr) {
    return reinterpret_cast<const campion::clustering::Int64KMedoidsClustering*>(ptr);
}

inline campion::clustering::Int64KMedoidsClustering* campion::clustering::Int64KMedoidsClustering::FromFFI(campion::clustering::capi::Int64KMedoidsClustering* ptr) {
    return reinterpret_cast<campion::clustering::Int64KMedoidsClustering*>(ptr);
}

inline void campion::clustering::Int64KMedoidsClustering::operator delete(void* ptr) {
    campion::clustering::capi::campion_clustering_Int64KMedoidsClustering_destroy(reinterpret_cast<campion::clustering::capi::Int64KMedoidsClustering*>(ptr));
}


#endif // CAMPION_clustering_Int64KMedoidsClustering_HPP
