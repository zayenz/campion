#ifndef CAMPION_project_scheduling_SgsSchedule_D_HPP
#define CAMPION_project_scheduling_SgsSchedule_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::project_scheduling {
namespace capi {
    struct SgsSchedule;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * A heuristic's schedule of a classical RCPSP project: each activity's start in id
 * order, the makespan, and max(LB0, LB1), a lower bound on every schedule's makespan.
 */
class SgsSchedule {
public:

  inline campion::diplomat::span<const int64_t> starts() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t makespan() const;

  inline int64_t lower_bound() const;

    inline const campion::project_scheduling::capi::SgsSchedule* AsFFI() const;
    inline campion::project_scheduling::capi::SgsSchedule* AsFFI();
    inline static const campion::project_scheduling::SgsSchedule* FromFFI(const campion::project_scheduling::capi::SgsSchedule* ptr);
    inline static campion::project_scheduling::SgsSchedule* FromFFI(campion::project_scheduling::capi::SgsSchedule* ptr);
    inline static void operator delete(void* ptr);
private:
    SgsSchedule() = delete;
    SgsSchedule(const campion::project_scheduling::SgsSchedule&) = delete;
    SgsSchedule(campion::project_scheduling::SgsSchedule&&) noexcept = delete;
    SgsSchedule operator=(const campion::project_scheduling::SgsSchedule&) = delete;
    SgsSchedule operator=(campion::project_scheduling::SgsSchedule&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_project_scheduling_SgsSchedule_D_HPP
