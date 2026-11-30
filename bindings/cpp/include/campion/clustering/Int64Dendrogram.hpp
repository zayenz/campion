#ifndef CAMPION_clustering_Int64Dendrogram_HPP
#define CAMPION_clustering_Int64Dendrogram_HPP

#include "Int64Dendrogram.d.hpp"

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

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Int64Dendrogram_firsts(const campion::clustering::capi::Int64Dendrogram* self);

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Int64Dendrogram_seconds(const campion::clustering::capi::Int64Dendrogram* self);

    campion::diplomat::capi::DiplomatI64View campion_clustering_Int64Dendrogram_heights(const campion::clustering::capi::Int64Dendrogram* self);

    campion::diplomat::capi::DiplomatUsizeView campion_clustering_Int64Dendrogram_sizes(const campion::clustering::capi::Int64Dendrogram* self);

    void campion_clustering_Int64Dendrogram_destroy(Int64Dendrogram* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::clustering::Int64Dendrogram::firsts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Int64Dendrogram_firsts(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::clustering::Int64Dendrogram::seconds() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Int64Dendrogram_seconds(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::clustering::Int64Dendrogram::heights() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Int64Dendrogram_heights(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::clustering::Int64Dendrogram::sizes() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_Int64Dendrogram_sizes(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::clustering::capi::Int64Dendrogram* campion::clustering::Int64Dendrogram::AsFFI() const {
    return reinterpret_cast<const campion::clustering::capi::Int64Dendrogram*>(this);
}

inline campion::clustering::capi::Int64Dendrogram* campion::clustering::Int64Dendrogram::AsFFI() {
    return reinterpret_cast<campion::clustering::capi::Int64Dendrogram*>(this);
}

inline const campion::clustering::Int64Dendrogram* campion::clustering::Int64Dendrogram::FromFFI(const campion::clustering::capi::Int64Dendrogram* ptr) {
    return reinterpret_cast<const campion::clustering::Int64Dendrogram*>(ptr);
}

inline campion::clustering::Int64Dendrogram* campion::clustering::Int64Dendrogram::FromFFI(campion::clustering::capi::Int64Dendrogram* ptr) {
    return reinterpret_cast<campion::clustering::Int64Dendrogram*>(ptr);
}

inline void campion::clustering::Int64Dendrogram::operator delete(void* ptr) {
    campion::clustering::capi::campion_clustering_Int64Dendrogram_destroy(reinterpret_cast<campion::clustering::capi::Int64Dendrogram*>(ptr));
}


#endif // CAMPION_clustering_Int64Dendrogram_HPP
