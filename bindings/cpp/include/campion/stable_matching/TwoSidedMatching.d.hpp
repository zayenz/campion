#ifndef CAMPION_stable_matching_TwoSidedMatching_D_HPP
#define CAMPION_stable_matching_TwoSidedMatching_D_HPP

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
    struct TwoSidedMatching;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * A stable matching of a two-sided instance.
 */
class TwoSidedMatching {
public:

  /**
   * Each proposer's receiver, or -1 for an unmatched proposer.
   */
  inline campion::diplomat::span<const int64_t> receivers() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::stable_matching::capi::TwoSidedMatching* AsFFI() const;
    inline campion::stable_matching::capi::TwoSidedMatching* AsFFI();
    inline static const campion::stable_matching::TwoSidedMatching* FromFFI(const campion::stable_matching::capi::TwoSidedMatching* ptr);
    inline static campion::stable_matching::TwoSidedMatching* FromFFI(campion::stable_matching::capi::TwoSidedMatching* ptr);
    inline static void operator delete(void* ptr);
private:
    TwoSidedMatching() = delete;
    TwoSidedMatching(const campion::stable_matching::TwoSidedMatching&) = delete;
    TwoSidedMatching(campion::stable_matching::TwoSidedMatching&&) noexcept = delete;
    TwoSidedMatching operator=(const campion::stable_matching::TwoSidedMatching&) = delete;
    TwoSidedMatching operator=(campion::stable_matching::TwoSidedMatching&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_stable_matching_TwoSidedMatching_D_HPP
