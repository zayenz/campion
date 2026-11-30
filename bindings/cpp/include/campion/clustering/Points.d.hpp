#ifndef CAMPION_clustering_Points_D_HPP
#define CAMPION_clustering_Points_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
namespace campion {
namespace clustering {
namespace capi { struct Points; }
class Points;
class ReadError;
} // namespace clustering
} // namespace campion



namespace campion::clustering {
namespace capi {
    struct Points;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * The points of a points file: one point per line, its coordinates separated by
 * spaces or tabs, as Fränti's clustering benchmark files hold them.
 */
class Points {
public:

  /**
   * Reads a points file from its bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::clustering::Points>, campion::clustering::ReadError> read(campion::diplomat::span<const uint8_t> input);

  /**
   * The coordinates, point by point, `dimension` per point.
   */
  inline campion::diplomat::span<const double> coordinates() const DIPLOMAT_LIFETIME_BOUND;

  inline size_t point_count() const;

  inline size_t dimension() const;

    inline const campion::clustering::capi::Points* AsFFI() const;
    inline campion::clustering::capi::Points* AsFFI();
    inline static const campion::clustering::Points* FromFFI(const campion::clustering::capi::Points* ptr);
    inline static campion::clustering::Points* FromFFI(campion::clustering::capi::Points* ptr);
    inline static void operator delete(void* ptr);
private:
    Points() = delete;
    Points(const campion::clustering::Points&) = delete;
    Points(campion::clustering::Points&&) noexcept = delete;
    Points operator=(const campion::clustering::Points&) = delete;
    Points operator=(campion::clustering::Points&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clustering_Points_D_HPP
