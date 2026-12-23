#ifndef CAMPION_machine_scheduling_IntervalInstanceBuilder_D_HPP
#define CAMPION_machine_scheduling_IntervalInstanceBuilder_D_HPP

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
namespace capi { struct IntervalInstanceBuilder; }
class IntervalInstanceBuilder;
class IntervalError;
} // namespace machine_scheduling
} // namespace campion



namespace campion::machine_scheduling {
namespace capi {
    struct IntervalInstanceBuilder;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * Collects the half-open intervals [start, end) of a fixed-interval instance, with
 * their weights. Interval ids count up from zero in the order of addition. `build`
 * checks them.
 */
class IntervalInstanceBuilder {
public:

  inline static std::unique_ptr<campion::machine_scheduling::IntervalInstanceBuilder> create();

  /**
   * Adds the interval {@link start`, `end`) of `weight`, and returns its id.
   */
  inline size_t add_interval(int64_t start, int64_t end, int64_t weight);

  /**
   * Returns the instance and leaves this builder empty, even on failure.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalInstance>, campion::machine_scheduling::IntervalError> build();

    inline const campion::machine_scheduling::capi::IntervalInstanceBuilder* AsFFI() const;
    inline campion::machine_scheduling::capi::IntervalInstanceBuilder* AsFFI();
    inline static const campion::machine_scheduling::IntervalInstanceBuilder* FromFFI(const campion::machine_scheduling::capi::IntervalInstanceBuilder* ptr);
    inline static campion::machine_scheduling::IntervalInstanceBuilder* FromFFI(campion::machine_scheduling::capi::IntervalInstanceBuilder* ptr);
    inline static void operator delete(void* ptr);
private:
    IntervalInstanceBuilder() = delete;
    IntervalInstanceBuilder(const campion::machine_scheduling::IntervalInstanceBuilder&) = delete;
    IntervalInstanceBuilder(campion::machine_scheduling::IntervalInstanceBuilder&&) noexcept = delete;
    IntervalInstanceBuilder operator=(const campion::machine_scheduling::IntervalInstanceBuilder&) = delete;
    IntervalInstanceBuilder operator=(campion::machine_scheduling::IntervalInstanceBuilder&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_IntervalInstanceBuilder_D_HPP
