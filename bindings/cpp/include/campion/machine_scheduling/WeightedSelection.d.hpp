#ifndef CAMPION_machine_scheduling_WeightedSelection_D_HPP
#define CAMPION_machine_scheduling_WeightedSelection_D_HPP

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
    struct WeightedSelection;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * Pairwise disjoint intervals of the largest total weight, in increasing order of
 * end, that weight, and points of positive weight, in increasing order of time,
 * whose weights add up to it.
 */
class WeightedSelection {
public:

  inline campion::diplomat::span<const size_t> intervals() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t value() const;

  inline campion::diplomat::span<const int64_t> point_times() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const int64_t> point_weights() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::machine_scheduling::capi::WeightedSelection* AsFFI() const;
    inline campion::machine_scheduling::capi::WeightedSelection* AsFFI();
    inline static const campion::machine_scheduling::WeightedSelection* FromFFI(const campion::machine_scheduling::capi::WeightedSelection* ptr);
    inline static campion::machine_scheduling::WeightedSelection* FromFFI(campion::machine_scheduling::capi::WeightedSelection* ptr);
    inline static void operator delete(void* ptr);
private:
    WeightedSelection() = delete;
    WeightedSelection(const campion::machine_scheduling::WeightedSelection&) = delete;
    WeightedSelection(campion::machine_scheduling::WeightedSelection&&) noexcept = delete;
    WeightedSelection operator=(const campion::machine_scheduling::WeightedSelection&) = delete;
    WeightedSelection operator=(campion::machine_scheduling::WeightedSelection&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_WeightedSelection_D_HPP
