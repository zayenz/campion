#ifndef CAMPION_shop_scheduling_SolveError_HPP
#define CAMPION_shop_scheduling_SolveError_HPP

#include "SolveError.d.hpp"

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

inline campion::shop_scheduling::capi::SolveError campion::shop_scheduling::SolveError::AsFFI() const {
    return static_cast<campion::shop_scheduling::capi::SolveError>(value);
}

inline campion::shop_scheduling::SolveError campion::shop_scheduling::SolveError::FromFFI(campion::shop_scheduling::capi::SolveError c_enum) {
    switch (c_enum) {
        case campion::shop_scheduling::capi::SolveError_WrongShop:
        case campion::shop_scheduling::capi::SolveError_WrongMachineCount:
        case campion::shop_scheduling::capi::SolveError_TimeRange:
        case campion::shop_scheduling::capi::SolveError_InvalidTimeLimit:
        case campion::shop_scheduling::capi::SolveError_Panic:
            return static_cast<campion::shop_scheduling::SolveError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_shop_scheduling_SolveError_HPP
