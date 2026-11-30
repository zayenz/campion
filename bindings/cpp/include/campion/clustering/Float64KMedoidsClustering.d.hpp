#ifndef CAMPION_clustering_Float64KMedoidsClustering_D_HPP
#define CAMPION_clustering_Float64KMedoidsClustering_D_HPP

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
    struct Float64KMedoidsClustering;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * A k-medoids clustering: the medoids, each object's cluster as a position
 * among them, and the sum of each object's dissimilarity to its medoid.
 */
class Float64KMedoidsClustering {
public:

  inline campion::diplomat::span<const size_t> medoids() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const size_t> labels() const DIPLOMAT_LIFETIME_BOUND;

  inline double cost() const;

    inline const campion::clustering::capi::Float64KMedoidsClustering* AsFFI() const;
    inline campion::clustering::capi::Float64KMedoidsClustering* AsFFI();
    inline static const campion::clustering::Float64KMedoidsClustering* FromFFI(const campion::clustering::capi::Float64KMedoidsClustering* ptr);
    inline static campion::clustering::Float64KMedoidsClustering* FromFFI(campion::clustering::capi::Float64KMedoidsClustering* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64KMedoidsClustering() = delete;
    Float64KMedoidsClustering(const campion::clustering::Float64KMedoidsClustering&) = delete;
    Float64KMedoidsClustering(campion::clustering::Float64KMedoidsClustering&&) noexcept = delete;
    Float64KMedoidsClustering operator=(const campion::clustering::Float64KMedoidsClustering&) = delete;
    Float64KMedoidsClustering operator=(campion::clustering::Float64KMedoidsClustering&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_Float64KMedoidsClustering_D_HPP
