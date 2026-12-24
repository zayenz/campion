#ifndef CAMPION_shop_scheduling_BuildError_HPP
#define CAMPION_shop_scheduling_BuildError_HPP

#include "BuildError.d.hpp"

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

} // namespace capi
} // namespace

inline campion::shop_scheduling::capi::BuildError campion::shop_scheduling::BuildError::AsFFI() const {
    return static_cast<campion::shop_scheduling::capi::BuildError>(value);
}

inline campion::shop_scheduling::BuildError campion::shop_scheduling::BuildError::FromFFI(campion::shop_scheduling::capi::BuildError c_enum) {
    switch (c_enum) {
        case campion::shop_scheduling::capi::BuildError_LengthMismatch:
        case campion::shop_scheduling::capi::BuildError_UnknownMachine:
        case campion::shop_scheduling::capi::BuildError_NegativeProcessingTime:
        case campion::shop_scheduling::capi::BuildError_EmptyJob:
        case campion::shop_scheduling::capi::BuildError_RepeatedMachine:
        case campion::shop_scheduling::capi::BuildError_NotFlowRoute:
        case campion::shop_scheduling::capi::BuildError_NoMachines:
        case campion::shop_scheduling::capi::BuildError_TimeRange:
        case campion::shop_scheduling::capi::BuildError_Panic:
            return static_cast<campion::shop_scheduling::BuildError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_shop_scheduling_BuildError_HPP
