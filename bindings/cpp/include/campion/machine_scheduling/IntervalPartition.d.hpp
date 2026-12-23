#ifndef CAMPION_machine_scheduling_IntervalPartition_D_HPP
#define CAMPION_machine_scheduling_IntervalPartition_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::machine_scheduling {
namespace capi {
    struct IntervalPartition;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * The machine of each interval, in interval id order, the number of machines, and a
 * time that lies in that many intervals.
 */
class IntervalPartition {
public:

  inline campion::diplomat::span<const size_t> machines() const DIPLOMAT_LIFETIME_BOUND;

  inline size_t machine_count() const;

  /**
   * A time in `machine_count` intervals, or none without intervals.
   */
  inline std::optional<int64_t> point() const;

    inline const campion::machine_scheduling::capi::IntervalPartition* AsFFI() const;
    inline campion::machine_scheduling::capi::IntervalPartition* AsFFI();
    inline static const campion::machine_scheduling::IntervalPartition* FromFFI(const campion::machine_scheduling::capi::IntervalPartition* ptr);
    inline static campion::machine_scheduling::IntervalPartition* FromFFI(campion::machine_scheduling::capi::IntervalPartition* ptr);
    inline static void operator delete(void* ptr);
private:
    IntervalPartition() = delete;
    IntervalPartition(const campion::machine_scheduling::IntervalPartition&) = delete;
    IntervalPartition(campion::machine_scheduling::IntervalPartition&&) noexcept = delete;
    IntervalPartition operator=(const campion::machine_scheduling::IntervalPartition&) = delete;
    IntervalPartition operator=(campion::machine_scheduling::IntervalPartition&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_IntervalPartition_D_HPP
