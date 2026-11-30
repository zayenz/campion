#ifndef CAMPION_clustering_Float32KMeansClustering_D_HPP
#define CAMPION_clustering_Float32KMeansClustering_D_HPP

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
    struct Float32KMeansClustering;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * A k-means clustering: each point's cluster, the trained centroids, k rows of
 * d coordinates in the points' type, and the partition SSE of the labels. The
 * centroids of mini-batch k-means are not the means of the clusters.
 */
class Float32KMeansClustering {
public:

  inline campion::diplomat::span<const size_t> labels() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const float> centroids() const DIPLOMAT_LIFETIME_BOUND;

  inline double cost() const;

    inline const campion::clustering::capi::Float32KMeansClustering* AsFFI() const;
    inline campion::clustering::capi::Float32KMeansClustering* AsFFI();
    inline static const campion::clustering::Float32KMeansClustering* FromFFI(const campion::clustering::capi::Float32KMeansClustering* ptr);
    inline static campion::clustering::Float32KMeansClustering* FromFFI(campion::clustering::capi::Float32KMeansClustering* ptr);
    inline static void operator delete(void* ptr);
private:
    Float32KMeansClustering() = delete;
    Float32KMeansClustering(const campion::clustering::Float32KMeansClustering&) = delete;
    Float32KMeansClustering(campion::clustering::Float32KMeansClustering&&) noexcept = delete;
    Float32KMeansClustering operator=(const campion::clustering::Float32KMeansClustering&) = delete;
    Float32KMeansClustering operator=(campion::clustering::Float32KMeansClustering&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_Float32KMeansClustering_D_HPP
