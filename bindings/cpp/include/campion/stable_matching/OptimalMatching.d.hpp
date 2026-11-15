#ifndef CAMPION_stable_matching_OptimalMatching_D_HPP
#define CAMPION_stable_matching_OptimalMatching_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::stable_matching {
namespace capi {
    struct OptimalMatching;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * A stable marriage of least cost under its objective.
 */
class OptimalMatching {
public:

  /**
   * Each proposer's receiver, or -1 for an unmatched proposer.
   */
  inline campion::diplomat::span<const int64_t> receivers() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The matching's cost under the objective.
   */
  inline int64_t cost() const;

    inline const campion::stable_matching::capi::OptimalMatching* AsFFI() const;
    inline campion::stable_matching::capi::OptimalMatching* AsFFI();
    inline static const campion::stable_matching::OptimalMatching* FromFFI(const campion::stable_matching::capi::OptimalMatching* ptr);
    inline static campion::stable_matching::OptimalMatching* FromFFI(campion::stable_matching::capi::OptimalMatching* ptr);
    inline static void operator delete(void* ptr);
private:
    OptimalMatching() = delete;
    OptimalMatching(const campion::stable_matching::OptimalMatching&) = delete;
    OptimalMatching(campion::stable_matching::OptimalMatching&&) noexcept = delete;
    OptimalMatching operator=(const campion::stable_matching::OptimalMatching&) = delete;
    OptimalMatching operator=(campion::stable_matching::OptimalMatching&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_stable_matching_OptimalMatching_D_HPP
