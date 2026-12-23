#ifndef CAMPION_machine_scheduling_IntervalError_HPP
#define CAMPION_machine_scheduling_IntervalError_HPP

#include "IntervalError.d.hpp"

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

} // namespace capi
} // namespace

inline campion::machine_scheduling::capi::IntervalError campion::machine_scheduling::IntervalError::AsFFI() const {
    return static_cast<campion::machine_scheduling::capi::IntervalError>(value);
}

inline campion::machine_scheduling::IntervalError campion::machine_scheduling::IntervalError::FromFFI(campion::machine_scheduling::capi::IntervalError c_enum) {
    switch (c_enum) {
        case campion::machine_scheduling::capi::IntervalError_NegativeStart:
        case campion::machine_scheduling::capi::IntervalError_Empty:
        case campion::machine_scheduling::capi::IntervalError_NegativeWeight:
        case campion::machine_scheduling::capi::IntervalError_WeightRange:
        case campion::machine_scheduling::capi::IntervalError_Panic:
            return static_cast<campion::machine_scheduling::IntervalError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_machine_scheduling_IntervalError_HPP
