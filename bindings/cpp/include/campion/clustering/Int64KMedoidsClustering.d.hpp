#ifndef CAMPION_clustering_Int64KMedoidsClustering_D_HPP
#define CAMPION_clustering_Int64KMedoidsClustering_D_HPP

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
    struct Int64KMedoidsClustering;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * A k-medoids clustering: the medoids, each object's cluster as a position
 * among them, and the sum of each object's dissimilarity to its medoid.
 */
class Int64KMedoidsClustering {
public:

  inline campion::diplomat::span<const size_t> medoids() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const size_t> labels() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t cost() const;

    inline const campion::clustering::capi::Int64KMedoidsClustering* AsFFI() const;
    inline campion::clustering::capi::Int64KMedoidsClustering* AsFFI();
    inline static const campion::clustering::Int64KMedoidsClustering* FromFFI(const campion::clustering::capi::Int64KMedoidsClustering* ptr);
    inline static campion::clustering::Int64KMedoidsClustering* FromFFI(campion::clustering::capi::Int64KMedoidsClustering* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64KMedoidsClustering() = delete;
    Int64KMedoidsClustering(const campion::clustering::Int64KMedoidsClustering&) = delete;
    Int64KMedoidsClustering(campion::clustering::Int64KMedoidsClustering&&) noexcept = delete;
    Int64KMedoidsClustering operator=(const campion::clustering::Int64KMedoidsClustering&) = delete;
    Int64KMedoidsClustering operator=(campion::clustering::Int64KMedoidsClustering&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_Int64KMedoidsClustering_D_HPP
