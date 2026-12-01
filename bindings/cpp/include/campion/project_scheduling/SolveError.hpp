#ifndef CAMPION_project_scheduling_SolveError_HPP
#define CAMPION_project_scheduling_SolveError_HPP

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


namespace campion::project_scheduling {
namespace capi {

} // namespace capi
} // namespace

inline campion::project_scheduling::capi::SolveError campion::project_scheduling::SolveError::AsFFI() const {
    return static_cast<campion::project_scheduling::capi::SolveError>(value);
}

inline campion::project_scheduling::SolveError campion::project_scheduling::SolveError::FromFFI(campion::project_scheduling::capi::SolveError c_enum) {
    switch (c_enum) {
        case campion::project_scheduling::capi::SolveError_Cyclic:
        case campion::project_scheduling::capi::SolveError_DeadlineBelowDuration:
        case campion::project_scheduling::capi::SolveError_TimeRange:
        case campion::project_scheduling::capi::SolveError_StartSumOverflow:
        case campion::project_scheduling::capi::SolveError_TooLarge:
        case campion::project_scheduling::capi::SolveError_NotClassical:
        case campion::project_scheduling::capi::SolveError_Panic:
            return static_cast<campion::project_scheduling::SolveError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_project_scheduling_SolveError_HPP
