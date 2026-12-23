#ifndef CAMPION_machine_scheduling_IntervalInstance_D_HPP
#define CAMPION_machine_scheduling_IntervalInstance_D_HPP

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
namespace capi { struct IntervalInstance; }
class IntervalInstance;
class ReadError;
} // namespace machine_scheduling
} // namespace campion



namespace campion::machine_scheduling {
namespace capi {
    struct IntervalInstance;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * A checked fixed-interval instance. It never changes once it is built.
 */
class IntervalInstance {
public:

  /**
   * Reads an instance in Campion's native fixed-interval format from the file's
   * bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalInstance>, campion::machine_scheduling::ReadError> read(campion::diplomat::span<const uint8_t> input);

  inline size_t interval_count() const;

  /**
   * Whether both instances have the same intervals, with the same ids.
   */
  inline bool equals(const campion::machine_scheduling::IntervalInstance& other) const;

    inline const campion::machine_scheduling::capi::IntervalInstance* AsFFI() const;
    inline campion::machine_scheduling::capi::IntervalInstance* AsFFI();
    inline static const campion::machine_scheduling::IntervalInstance* FromFFI(const campion::machine_scheduling::capi::IntervalInstance* ptr);
    inline static campion::machine_scheduling::IntervalInstance* FromFFI(campion::machine_scheduling::capi::IntervalInstance* ptr);
    inline static void operator delete(void* ptr);
private:
    IntervalInstance() = delete;
    IntervalInstance(const campion::machine_scheduling::IntervalInstance&) = delete;
    IntervalInstance(campion::machine_scheduling::IntervalInstance&&) noexcept = delete;
    IntervalInstance operator=(const campion::machine_scheduling::IntervalInstance&) = delete;
    IntervalInstance operator=(campion::machine_scheduling::IntervalInstance&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_IntervalInstance_D_HPP
