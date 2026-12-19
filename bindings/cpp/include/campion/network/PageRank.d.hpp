#ifndef CAMPION_network_PageRank_D_HPP
#define CAMPION_network_PageRank_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::network {
namespace capi {
    struct PageRank;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The PageRank scores, with the steps taken, the residual, its error bound and
 * whether the residual met the tolerance before the iteration limit.
 */
class PageRank {
public:

  inline campion::diplomat::span<const double> scores() const DIPLOMAT_LIFETIME_BOUND;

  inline uint64_t iterations() const;

  /**
   * The 1-norm residual of the scores.
   */
  inline double residual() const;

  /**
   * The residual over 1 - alpha, which bounds the 1-norm distance of the scores
   * from the exact ones, whether or not the solve converged.
   */
  inline double error_bound() const;

  /**
   * Whether the residual met the tolerance; false when the iteration limit
   * stopped the solve first.
   */
  inline bool converged() const;

    inline const campion::network::capi::PageRank* AsFFI() const;
    inline campion::network::capi::PageRank* AsFFI();
    inline static const campion::network::PageRank* FromFFI(const campion::network::capi::PageRank* ptr);
    inline static campion::network::PageRank* FromFFI(campion::network::capi::PageRank* ptr);
    inline static void operator delete(void* ptr);
private:
    PageRank() = delete;
    PageRank(const campion::network::PageRank&) = delete;
    PageRank(campion::network::PageRank&&) noexcept = delete;
    PageRank operator=(const campion::network::PageRank&) = delete;
    PageRank operator=(campion::network::PageRank&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_PageRank_D_HPP
