#ifndef CAMPION_machine_scheduling_ParallelSchedule_D_HPP
#define CAMPION_machine_scheduling_ParallelSchedule_D_HPP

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
    struct ParallelSchedule;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * A schedule on parallel machines that its algorithm proves optimal, and its
 * objective value.
 */
class ParallelSchedule {
public:

  inline const campion::machine_scheduling::Schedule& schedule() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t value() const;

    inline const campion::machine_scheduling::capi::ParallelSchedule* AsFFI() const;
    inline campion::machine_scheduling::capi::ParallelSchedule* AsFFI();
    inline static const campion::machine_scheduling::ParallelSchedule* FromFFI(const campion::machine_scheduling::capi::ParallelSchedule* ptr);
    inline static campion::machine_scheduling::ParallelSchedule* FromFFI(campion::machine_scheduling::capi::ParallelSchedule* ptr);
    inline static void operator delete(void* ptr);
private:
    ParallelSchedule() = delete;
    ParallelSchedule(const campion::machine_scheduling::ParallelSchedule&) = delete;
    ParallelSchedule(campion::machine_scheduling::ParallelSchedule&&) noexcept = delete;
    ParallelSchedule operator=(const campion::machine_scheduling::ParallelSchedule&) = delete;
    ParallelSchedule operator=(campion::machine_scheduling::ParallelSchedule&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_ParallelSchedule_D_HPP
