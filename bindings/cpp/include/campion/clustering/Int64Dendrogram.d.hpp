#ifndef CAMPION_clustering_Int64Dendrogram_D_HPP
#define CAMPION_clustering_Int64Dendrogram_D_HPP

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
    struct Int64Dendrogram;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * A dendrogram of n objects: n - 1 merges in order of height, in SciPy's
 * linkage-matrix convention. Merge i joins the clusters `firsts()[i]` and
 * `seconds()[i]`, at the linkage `heights()[i]`, into cluster n + i of `sizes()[i]`
 * objects. Clusters below n are the objects themselves.
 */
class Int64Dendrogram {
public:

  inline campion::diplomat::span<const size_t> firsts() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const size_t> seconds() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const int64_t> heights() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const size_t> sizes() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::clustering::capi::Int64Dendrogram* AsFFI() const;
    inline campion::clustering::capi::Int64Dendrogram* AsFFI();
    inline static const campion::clustering::Int64Dendrogram* FromFFI(const campion::clustering::capi::Int64Dendrogram* ptr);
    inline static campion::clustering::Int64Dendrogram* FromFFI(campion::clustering::capi::Int64Dendrogram* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64Dendrogram() = delete;
    Int64Dendrogram(const campion::clustering::Int64Dendrogram&) = delete;
    Int64Dendrogram(campion::clustering::Int64Dendrogram&&) noexcept = delete;
    Int64Dendrogram operator=(const campion::clustering::Int64Dendrogram&) = delete;
    Int64Dendrogram operator=(campion::clustering::Int64Dendrogram&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_Int64Dendrogram_D_HPP
