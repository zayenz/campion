#ifndef CAMPION_machine_scheduling_Approximation_D_HPP
#define CAMPION_machine_scheduling_Approximation_D_HPP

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
    struct Approximation;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * A heuristic schedule on identical machines, with one piece per job in job order,
 * its objective value, and a lower bound on the optimum.
 */
class Approximation {
public:

  inline const campion::machine_scheduling::Schedule& schedule() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t value() const;

  /**
   * max(p_max, ⌈Σp / m⌉), at most `value`.
   */
  inline int64_t lower_bound() const;

    inline const campion::machine_scheduling::capi::Approximation* AsFFI() const;
    inline campion::machine_scheduling::capi::Approximation* AsFFI();
    inline static const campion::machine_scheduling::Approximation* FromFFI(const campion::machine_scheduling::capi::Approximation* ptr);
    inline static campion::machine_scheduling::Approximation* FromFFI(campion::machine_scheduling::capi::Approximation* ptr);
    inline static void operator delete(void* ptr);
private:
    Approximation() = delete;
    Approximation(const campion::machine_scheduling::Approximation&) = delete;
    Approximation(campion::machine_scheduling::Approximation&&) noexcept = delete;
    Approximation operator=(const campion::machine_scheduling::Approximation&) = delete;
    Approximation operator=(campion::machine_scheduling::Approximation&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_Approximation_D_HPP
