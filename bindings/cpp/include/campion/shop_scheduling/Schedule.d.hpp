#ifndef CAMPION_shop_scheduling_Schedule_D_HPP
#define CAMPION_shop_scheduling_Schedule_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::shop_scheduling {
namespace capi {
    struct Schedule;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * A semi-active schedule: the order in which each machine runs its operations, each
 * operation's start, and the makespan, the largest completion.
 */
class Schedule {
public:

  /**
   * The machine orders one after the other, in machine id order. Machine i runs
   * the operations at positions `machine_offsets()[i]` up to, but not including,
   * `machine_offsets()[i + 1]`.
   */
  inline campion::diplomat::span<const size_t> machine_orders() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Where each machine's order starts in `machine_orders`, then the number of
   * operations: one entry more than there are machines.
   */
  inline campion::diplomat::span<const size_t> machine_offsets() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Each operation's start, in operation id order.
   */
  inline campion::diplomat::span<const int64_t> starts() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t makespan() const;

    inline const campion::shop_scheduling::capi::Schedule* AsFFI() const;
    inline campion::shop_scheduling::capi::Schedule* AsFFI();
    inline static const campion::shop_scheduling::Schedule* FromFFI(const campion::shop_scheduling::capi::Schedule* ptr);
    inline static campion::shop_scheduling::Schedule* FromFFI(campion::shop_scheduling::capi::Schedule* ptr);
    inline static void operator delete(void* ptr);
private:
    Schedule() = delete;
    Schedule(const campion::shop_scheduling::Schedule&) = delete;
    Schedule(campion::shop_scheduling::Schedule&&) noexcept = delete;
    Schedule operator=(const campion::shop_scheduling::Schedule&) = delete;
    Schedule operator=(campion::shop_scheduling::Schedule&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_shop_scheduling_Schedule_D_HPP
