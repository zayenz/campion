#ifndef CAMPION_stable_matching_RoommatesOutcome_D_HPP
#define CAMPION_stable_matching_RoommatesOutcome_D_HPP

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
namespace stable_matching {
class RoommatesStatus;
} // namespace stable_matching
} // namespace campion



namespace campion::stable_matching {
namespace capi {
    struct RoommatesOutcome;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * A stable roommates matching, or a stable partition that proves that none exists.
 * After `Stable`, only `roommates` has meaning, and after `Infeasible`, only the
 * parties. Party `i` holds the agents `party_agents()[party_offsets()[i]]` up to,
 * but not including, `party_agents()[party_offsets()[i + 1]]`, in cyclic order. At
 * least one party is odd, and agents in no party are alone.
 */
class RoommatesOutcome {
public:

  inline campion::stable_matching::RoommatesStatus status() const;

  /**
   * Each agent's roommate, or -1 for an unmatched agent.
   */
  inline campion::diplomat::span<const int64_t> roommates() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> party_agents() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * One offset per party and one more, starting with 0.
   */
  inline campion::diplomat::span<const size_t> party_offsets() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::stable_matching::capi::RoommatesOutcome* AsFFI() const;
    inline campion::stable_matching::capi::RoommatesOutcome* AsFFI();
    inline static const campion::stable_matching::RoommatesOutcome* FromFFI(const campion::stable_matching::capi::RoommatesOutcome* ptr);
    inline static campion::stable_matching::RoommatesOutcome* FromFFI(campion::stable_matching::capi::RoommatesOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    RoommatesOutcome() = delete;
    RoommatesOutcome(const campion::stable_matching::RoommatesOutcome&) = delete;
    RoommatesOutcome(campion::stable_matching::RoommatesOutcome&&) noexcept = delete;
    RoommatesOutcome operator=(const campion::stable_matching::RoommatesOutcome&) = delete;
    RoommatesOutcome operator=(campion::stable_matching::RoommatesOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_stable_matching_RoommatesOutcome_D_HPP
