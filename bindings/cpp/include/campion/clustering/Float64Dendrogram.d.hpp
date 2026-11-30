#ifndef CAMPION_clustering_Float64Dendrogram_D_HPP
#define CAMPION_clustering_Float64Dendrogram_D_HPP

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
    struct Float64Dendrogram;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * A dendrogram, as `Int64Dendrogram` holds one, with `double` heights.
 */
class Float64Dendrogram {
public:

  inline campion::diplomat::span<const size_t> firsts() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const size_t> seconds() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const double> heights() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const size_t> sizes() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::clustering::capi::Float64Dendrogram* AsFFI() const;
    inline campion::clustering::capi::Float64Dendrogram* AsFFI();
    inline static const campion::clustering::Float64Dendrogram* FromFFI(const campion::clustering::capi::Float64Dendrogram* ptr);
    inline static campion::clustering::Float64Dendrogram* FromFFI(campion::clustering::capi::Float64Dendrogram* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64Dendrogram() = delete;
    Float64Dendrogram(const campion::clustering::Float64Dendrogram&) = delete;
    Float64Dendrogram(campion::clustering::Float64Dendrogram&&) noexcept = delete;
    Float64Dendrogram operator=(const campion::clustering::Float64Dendrogram&) = delete;
    Float64Dendrogram operator=(campion::clustering::Float64Dendrogram&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_Float64Dendrogram_D_HPP
