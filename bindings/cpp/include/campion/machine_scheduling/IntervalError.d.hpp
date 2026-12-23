#ifndef CAMPION_machine_scheduling_IntervalError_D_HPP
#define CAMPION_machine_scheduling_IntervalError_D_HPP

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
    enum IntervalError {
      IntervalError_NegativeStart = 0,
      IntervalError_Empty = 1,
      IntervalError_NegativeWeight = 2,
      IntervalError_WeightRange = 3,
      IntervalError_Panic = 4,
    };

    typedef struct IntervalError_option {union { IntervalError ok; }; bool is_ok; } IntervalError_option;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * Why `IntervalInstanceBuilder::build` refused the intervals.
 */
class IntervalError {
public:
    enum Value {
        /**
         * An interval starts before time 0.
         */
        NegativeStart = 0,
        /**
         * An interval ends no later than it starts, so it holds no time.
         */
        Empty = 1,
        /**
         * An interval has a negative weight.
         */
        NegativeWeight = 2,
        /**
         * The weights add up to more than `INT64_MAX`.
         */
        WeightRange = 3,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 4,
    };

    IntervalError(): value(Value::NegativeStart) {}

    // Implicit conversions between enum and ::Value
    constexpr IntervalError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::machine_scheduling::capi::IntervalError AsFFI() const;
    inline static campion::machine_scheduling::IntervalError FromFFI(campion::machine_scheduling::capi::IntervalError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_machine_scheduling_IntervalError_D_HPP
