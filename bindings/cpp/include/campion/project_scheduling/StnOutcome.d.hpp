#ifndef CAMPION_project_scheduling_StnOutcome_D_HPP
#define CAMPION_project_scheduling_StnOutcome_D_HPP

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
namespace project_scheduling {
class StnStatus;
} // namespace project_scheduling
} // namespace campion



namespace campion::project_scheduling {
namespace capi {
    struct StnOutcome;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * Whether a project's lags admit a schedule, with the witness either way. After
 * `Consistent`, `cycle` is empty. After `Inconsistent`, only `cycle` has meaning.
 */
class StnOutcome {
public:

  inline campion::project_scheduling::StnStatus status() const;

  /**
   * Each activity's earliest start, in id order.
   */
  inline campion::diplomat::span<const int64_t> earliest_starts() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The sum of the earliest starts.
   */
  inline int64_t start_sum() const;

  /**
   * The minimal network, if it was asked for, and empty otherwise: the implied lag
   * from activity i to activity j at i · n + j, for n activities, or
   * `-campion::graph::INF` where no path of lags joins them.
   */
  inline campion::diplomat::span<const int64_t> minimal_network() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Precedences in cycle order whose lags have a positive total: the first leaves
   * the activity where the last ends, and each later one leaves the activity where
   * the one before it ends.
   */
  inline campion::diplomat::span<const size_t> cycle() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::project_scheduling::capi::StnOutcome* AsFFI() const;
    inline campion::project_scheduling::capi::StnOutcome* AsFFI();
    inline static const campion::project_scheduling::StnOutcome* FromFFI(const campion::project_scheduling::capi::StnOutcome* ptr);
    inline static campion::project_scheduling::StnOutcome* FromFFI(campion::project_scheduling::capi::StnOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    StnOutcome() = delete;
    StnOutcome(const campion::project_scheduling::StnOutcome&) = delete;
    StnOutcome(campion::project_scheduling::StnOutcome&&) noexcept = delete;
    StnOutcome operator=(const campion::project_scheduling::StnOutcome&) = delete;
    StnOutcome operator=(campion::project_scheduling::StnOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_project_scheduling_StnOutcome_D_HPP
