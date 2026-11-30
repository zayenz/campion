#ifndef CAMPION_clustering_DbscanClustering_D_HPP
#define CAMPION_clustering_DbscanClustering_D_HPP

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
    struct DbscanClustering;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * Each object's DBSCAN cluster, or -1 for noise.
 */
class DbscanClustering {
public:

  inline campion::diplomat::span<const int64_t> labels() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::clustering::capi::DbscanClustering* AsFFI() const;
    inline campion::clustering::capi::DbscanClustering* AsFFI();
    inline static const campion::clustering::DbscanClustering* FromFFI(const campion::clustering::capi::DbscanClustering* ptr);
    inline static campion::clustering::DbscanClustering* FromFFI(campion::clustering::capi::DbscanClustering* ptr);
    inline static void operator delete(void* ptr);
private:
    DbscanClustering() = delete;
    DbscanClustering(const campion::clustering::DbscanClustering&) = delete;
    DbscanClustering(campion::clustering::DbscanClustering&&) noexcept = delete;
    DbscanClustering operator=(const campion::clustering::DbscanClustering&) = delete;
    DbscanClustering operator=(campion::clustering::DbscanClustering&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_DbscanClustering_D_HPP
