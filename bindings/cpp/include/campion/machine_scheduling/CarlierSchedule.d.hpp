#ifndef CAMPION_machine_scheduling_CarlierSchedule_D_HPP
#define CAMPION_machine_scheduling_CarlierSchedule_D_HPP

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
namespace machine_scheduling {
namespace capi { struct Schedule; }
class Schedule;
struct Statistics;
class Status;
} // namespace machine_scheduling
} // namespace campion



namespace campion::machine_scheduling {
namespace capi {
    struct CarlierSchedule;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * The best schedule of Carlier's branch and bound, with one piece per job in job
 * order, its maximum lateness, a lower bound on the least maximum lateness, whether
 * the search proved the schedule optimal, and the search's effort.
 */
class CarlierSchedule {
public:

  inline campion::machine_scheduling::Status status() const;

  inline const campion::machine_scheduling::Schedule& schedule() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The maximum lateness, or 0 without jobs.
   */
  inline int64_t value() const;

  /**
   * The least bound of the nodes still open, which equals `value` after
   * `Optimal` and is below it after `Feasible`.
   */
  inline int64_t lower_bound() const;

  /**
   * The nodes evaluated and the seconds elapsed.
   */
  inline campion::machine_scheduling::Statistics statistics() const;

    inline const campion::machine_scheduling::capi::CarlierSchedule* AsFFI() const;
    inline campion::machine_scheduling::capi::CarlierSchedule* AsFFI();
    inline static const campion::machine_scheduling::CarlierSchedule* FromFFI(const campion::machine_scheduling::capi::CarlierSchedule* ptr);
    inline static campion::machine_scheduling::CarlierSchedule* FromFFI(campion::machine_scheduling::capi::CarlierSchedule* ptr);
    inline static void operator delete(void* ptr);
private:
    CarlierSchedule() = delete;
    CarlierSchedule(const campion::machine_scheduling::CarlierSchedule&) = delete;
    CarlierSchedule(campion::machine_scheduling::CarlierSchedule&&) noexcept = delete;
    CarlierSchedule operator=(const campion::machine_scheduling::CarlierSchedule&) = delete;
    CarlierSchedule operator=(campion::machine_scheduling::CarlierSchedule&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_CarlierSchedule_D_HPP
