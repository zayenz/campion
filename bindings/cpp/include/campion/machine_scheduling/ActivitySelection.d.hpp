#ifndef CAMPION_machine_scheduling_ActivitySelection_D_HPP
#define CAMPION_machine_scheduling_ActivitySelection_D_HPP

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
    struct ActivitySelection;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * The most pairwise disjoint intervals, in increasing order of end, and one stabbing
 * point per selected interval, which every interval of the instance holds one of.
 */
class ActivitySelection {
public:

  inline campion::diplomat::span<const size_t> intervals() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const int64_t> points() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::machine_scheduling::capi::ActivitySelection* AsFFI() const;
    inline campion::machine_scheduling::capi::ActivitySelection* AsFFI();
    inline static const campion::machine_scheduling::ActivitySelection* FromFFI(const campion::machine_scheduling::capi::ActivitySelection* ptr);
    inline static campion::machine_scheduling::ActivitySelection* FromFFI(campion::machine_scheduling::capi::ActivitySelection* ptr);
    inline static void operator delete(void* ptr);
private:
    ActivitySelection() = delete;
    ActivitySelection(const campion::machine_scheduling::ActivitySelection&) = delete;
    ActivitySelection(campion::machine_scheduling::ActivitySelection&&) noexcept = delete;
    ActivitySelection operator=(const campion::machine_scheduling::ActivitySelection&) = delete;
    ActivitySelection operator=(campion::machine_scheduling::ActivitySelection&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_ActivitySelection_D_HPP
