#ifndef CAMPION_clustering_Float64KCenterClustering_D_HPP
#define CAMPION_clustering_Float64KCenterClustering_D_HPP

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
    struct Float64KCenterClustering;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * A k-center clustering: the centres, each object's cluster as a position
 * among them, the radius, and the lower bound on the optimal radius that a
 * metric certifies.
 */
class Float64KCenterClustering {
public:

  inline campion::diplomat::span<const size_t> centres() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const size_t> labels() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The largest dissimilarity of an object to its centre.
   */
  inline double radius() const;

  /**
   * The lower bound on the optimal radius, or none if the matrix is not
   * declared a metric or every object is a centre.
   */
  inline std::optional<double> lower_bound() const;

    inline const campion::clustering::capi::Float64KCenterClustering* AsFFI() const;
    inline campion::clustering::capi::Float64KCenterClustering* AsFFI();
    inline static const campion::clustering::Float64KCenterClustering* FromFFI(const campion::clustering::capi::Float64KCenterClustering* ptr);
    inline static campion::clustering::Float64KCenterClustering* FromFFI(campion::clustering::capi::Float64KCenterClustering* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64KCenterClustering() = delete;
    Float64KCenterClustering(const campion::clustering::Float64KCenterClustering&) = delete;
    Float64KCenterClustering(campion::clustering::Float64KCenterClustering&&) noexcept = delete;
    Float64KCenterClustering operator=(const campion::clustering::Float64KCenterClustering&) = delete;
    Float64KCenterClustering operator=(campion::clustering::Float64KCenterClustering&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_Float64KCenterClustering_D_HPP
