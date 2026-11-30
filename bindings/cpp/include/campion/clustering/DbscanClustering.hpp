#ifndef CAMPION_clustering_DbscanClustering_HPP
#define CAMPION_clustering_DbscanClustering_HPP

#include "DbscanClustering.d.hpp"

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

    campion::diplomat::capi::DiplomatI64View campion_clustering_DbscanClustering_labels(const campion::clustering::capi::DbscanClustering* self);

    void campion_clustering_DbscanClustering_destroy(DbscanClustering* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::clustering::DbscanClustering::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clustering::capi::campion_clustering_DbscanClustering_labels(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline const campion::clustering::capi::DbscanClustering* campion::clustering::DbscanClustering::AsFFI() const {
    return reinterpret_cast<const campion::clustering::capi::DbscanClustering*>(this);
}

inline campion::clustering::capi::DbscanClustering* campion::clustering::DbscanClustering::AsFFI() {
    return reinterpret_cast<campion::clustering::capi::DbscanClustering*>(this);
}

inline const campion::clustering::DbscanClustering* campion::clustering::DbscanClustering::FromFFI(const campion::clustering::capi::DbscanClustering* ptr) {
    return reinterpret_cast<const campion::clustering::DbscanClustering*>(ptr);
}

inline campion::clustering::DbscanClustering* campion::clustering::DbscanClustering::FromFFI(campion::clustering::capi::DbscanClustering* ptr) {
    return reinterpret_cast<campion::clustering::DbscanClustering*>(ptr);
}

inline void campion::clustering::DbscanClustering::operator delete(void* ptr) {
    campion::clustering::capi::campion_clustering_DbscanClustering_destroy(reinterpret_cast<campion::clustering::capi::DbscanClustering*>(ptr));
}


#endif // CAMPION_clustering_DbscanClustering_HPP
