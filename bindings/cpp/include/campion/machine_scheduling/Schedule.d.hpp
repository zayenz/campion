#ifndef CAMPION_machine_scheduling_Schedule_D_HPP
#define CAMPION_machine_scheduling_Schedule_D_HPP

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
    struct Schedule;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * The pieces of a schedule, one per entry of the four spans: `machines` works on
 * `jobs` over {@link starts`, `ends`).
 */
class Schedule {
public:

  inline campion::diplomat::span<const size_t> jobs() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const size_t> machines() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const int64_t> starts() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const int64_t> ends() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::machine_scheduling::capi::Schedule* AsFFI() const;
    inline campion::machine_scheduling::capi::Schedule* AsFFI();
    inline static const campion::machine_scheduling::Schedule* FromFFI(const campion::machine_scheduling::capi::Schedule* ptr);
    inline static campion::machine_scheduling::Schedule* FromFFI(campion::machine_scheduling::capi::Schedule* ptr);
    inline static void operator delete(void* ptr);
private:
    Schedule() = delete;
    Schedule(const campion::machine_scheduling::Schedule&) = delete;
    Schedule(campion::machine_scheduling::Schedule&&) noexcept = delete;
    Schedule operator=(const campion::machine_scheduling::Schedule&) = delete;
    Schedule operator=(campion::machine_scheduling::Schedule&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_Schedule_D_HPP
