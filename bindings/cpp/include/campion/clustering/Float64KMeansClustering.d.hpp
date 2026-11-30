#ifndef CAMPION_clustering_Float64KMeansClustering_D_HPP
#define CAMPION_clustering_Float64KMeansClustering_D_HPP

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
    struct Float64KMeansClustering;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * A k-means clustering: each point's cluster, the trained centroids, k rows of
 * d coordinates in the points' type, and the partition SSE of the labels. The
 * centroids of mini-batch k-means are not the means of the clusters.
 */
class Float64KMeansClustering {
public:

  inline campion::diplomat::span<const size_t> labels() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const double> centroids() const DIPLOMAT_LIFETIME_BOUND;

  inline double cost() const;

    inline const campion::clustering::capi::Float64KMeansClustering* AsFFI() const;
    inline campion::clustering::capi::Float64KMeansClustering* AsFFI();
    inline static const campion::clustering::Float64KMeansClustering* FromFFI(const campion::clustering::capi::Float64KMeansClustering* ptr);
    inline static campion::clustering::Float64KMeansClustering* FromFFI(campion::clustering::capi::Float64KMeansClustering* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64KMeansClustering() = delete;
    Float64KMeansClustering(const campion::clustering::Float64KMeansClustering&) = delete;
    Float64KMeansClustering(campion::clustering::Float64KMeansClustering&&) noexcept = delete;
    Float64KMeansClustering operator=(const campion::clustering::Float64KMeansClustering&) = delete;
    Float64KMeansClustering operator=(campion::clustering::Float64KMeansClustering&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_Float64KMeansClustering_D_HPP
