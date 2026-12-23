#ifndef CAMPION_machine_scheduling_PreemptiveSchedule_D_HPP
#define CAMPION_machine_scheduling_PreemptiveSchedule_D_HPP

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
} // namespace machine_scheduling
} // namespace campion



namespace campion::machine_scheduling {
namespace capi {
    struct PreemptiveSchedule;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * Jackson's preemptive schedule, with its pieces in time order on machine 0, its
 * maximum lateness, and the witness Ω, whose bound min r(Ω) + p(Ω) − max d(Ω) equals
 * that lateness.
 */
class PreemptiveSchedule {
public:

  inline const campion::machine_scheduling::Schedule& schedule() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The maximum lateness, or 0 without jobs.
   */
  inline int64_t value() const;

  /**
   * The jobs of Ω in increasing order of id, or none without jobs.
   */
  inline campion::diplomat::span<const size_t> witness() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::machine_scheduling::capi::PreemptiveSchedule* AsFFI() const;
    inline campion::machine_scheduling::capi::PreemptiveSchedule* AsFFI();
    inline static const campion::machine_scheduling::PreemptiveSchedule* FromFFI(const campion::machine_scheduling::capi::PreemptiveSchedule* ptr);
    inline static campion::machine_scheduling::PreemptiveSchedule* FromFFI(campion::machine_scheduling::capi::PreemptiveSchedule* ptr);
    inline static void operator delete(void* ptr);
private:
    PreemptiveSchedule() = delete;
    PreemptiveSchedule(const campion::machine_scheduling::PreemptiveSchedule&) = delete;
    PreemptiveSchedule(campion::machine_scheduling::PreemptiveSchedule&&) noexcept = delete;
    PreemptiveSchedule operator=(const campion::machine_scheduling::PreemptiveSchedule&) = delete;
    PreemptiveSchedule operator=(campion::machine_scheduling::PreemptiveSchedule&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_PreemptiveSchedule_D_HPP
