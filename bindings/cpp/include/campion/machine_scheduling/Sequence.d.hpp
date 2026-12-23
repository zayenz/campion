#ifndef CAMPION_machine_scheduling_Sequence_D_HPP
#define CAMPION_machine_scheduling_Sequence_D_HPP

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
    struct Sequence;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * A single-machine schedule that runs the jobs back to back from 0 in `order`, with
 * one piece per job in job order, and its objective value.
 */
class Sequence {
public:

  inline campion::diplomat::span<const size_t> order() const DIPLOMAT_LIFETIME_BOUND;

  inline const campion::machine_scheduling::Schedule& schedule() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t value() const;

    inline const campion::machine_scheduling::capi::Sequence* AsFFI() const;
    inline campion::machine_scheduling::capi::Sequence* AsFFI();
    inline static const campion::machine_scheduling::Sequence* FromFFI(const campion::machine_scheduling::capi::Sequence* ptr);
    inline static campion::machine_scheduling::Sequence* FromFFI(campion::machine_scheduling::capi::Sequence* ptr);
    inline static void operator delete(void* ptr);
private:
    Sequence() = delete;
    Sequence(const campion::machine_scheduling::Sequence&) = delete;
    Sequence(campion::machine_scheduling::Sequence&&) noexcept = delete;
    Sequence operator=(const campion::machine_scheduling::Sequence&) = delete;
    Sequence operator=(campion::machine_scheduling::Sequence&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_Sequence_D_HPP
