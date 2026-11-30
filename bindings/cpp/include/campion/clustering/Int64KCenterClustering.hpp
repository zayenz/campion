#ifndef CAMPION_clustering_Int64KCenterClustering_HPP
#define CAMPION_clustering_Int64KCenterClustering_HPP

#include "Int64KCenterClustering.d.hpp"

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

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Int64KCenterClustering_centres(const campion::clustering::capi::Int64KCenterClustering* self);

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Int64KCenterClustering_labels(const campion::clustering::capi::Int64KCenterClustering* self);

    int64_t campion_clustering_Int64KCenterClustering_radius(const campion::clustering::capi::Int64KCenterClustering* self);

    typedef struct campion_clustering_Int64KCenterClustering_lower_bound_result {union {int64_t ok; }; bool is_ok;} campion_clustering_Int64KCenterClustering_lower_bound_result;
    campion_clustering_Int64KCenterClustering_lower_bound_result campion_clustering_Int64KCenterClustering_lower_bound(const campion::clustering::capi::Int64KCenterClustering* self);

    void campion_clustering_Int64KCenterClustering_destroy(Int64KCenterClustering* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::clustering::Int64KCenterClustering::centres() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Int64KCenterClustering_centres(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::clustering::Int64KCenterClustering::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Int64KCenterClustering_labels(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline int64_t campion::clustering::Int64KCenterClustering::radius() const {
    auto result = campion::clustering::capi::campion_clustering_Int64KCenterClustering_radius(this->AsFFI());
    return result;
}

inline std::optional<int64_t> campion::clustering::Int64KCenterClustering::lower_bound() const {
    auto result = campion::clustering::capi::campion_clustering_Int64KCenterClustering_lower_bound(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline const campion::clustering::capi::Int64KCenterClustering* campion::clustering::Int64KCenterClustering::AsFFI() const {
    return reinterpret_cast<const campion::clustering::capi::Int64KCenterClustering*>(this);
}

inline campion::clustering::capi::Int64KCenterClustering* campion::clustering::Int64KCenterClustering::AsFFI() {
    return reinterpret_cast<campion::clustering::capi::Int64KCenterClustering*>(this);
}

inline const campion::clustering::Int64KCenterClustering* campion::clustering::Int64KCenterClustering::FromFFI(const campion::clustering::capi::Int64KCenterClustering* ptr) {
    return reinterpret_cast<const campion::clustering::Int64KCenterClustering*>(ptr);
}

inline campion::clustering::Int64KCenterClustering* campion::clustering::Int64KCenterClustering::FromFFI(campion::clustering::capi::Int64KCenterClustering* ptr) {
    return reinterpret_cast<campion::clustering::Int64KCenterClustering*>(ptr);
}

inline void campion::clustering::Int64KCenterClustering::operator delete(void* ptr) {
    campion::clustering::capi::campion_clustering_Int64KCenterClustering_destroy(reinterpret_cast<campion::clustering::capi::Int64KCenterClustering*>(ptr));
}


#endif // CAMPION_clustering_Int64KCenterClustering_HPP
