#ifndef CAMPION_project_scheduling_BuildError_HPP
#define CAMPION_project_scheduling_BuildError_HPP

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


namespace campion::project_scheduling {
namespace capi {

} // namespace capi
} // namespace

inline campion::project_scheduling::capi::BuildError campion::project_scheduling::BuildError::AsFFI() const {
    return static_cast<campion::project_scheduling::capi::BuildError>(value);
}

inline campion::project_scheduling::BuildError campion::project_scheduling::BuildError::FromFFI(campion::project_scheduling::capi::BuildError c_enum) {
    switch (c_enum) {
        case campion::project_scheduling::capi::BuildError_UnknownActivity:
        case campion::project_scheduling::capi::BuildError_UnknownResource:
        case campion::project_scheduling::capi::BuildError_NegativeDuration:
        case campion::project_scheduling::capi::BuildError_NegativeCapacity:
        case campion::project_scheduling::capi::BuildError_NegativeDemand:
        case campion::project_scheduling::capi::BuildError_DemandAboveCapacity:
        case campion::project_scheduling::capi::BuildError_SelfPrecedence:
        case campion::project_scheduling::capi::BuildError_NegativeDeadline:
        case campion::project_scheduling::capi::BuildError_TimeRange:
        case campion::project_scheduling::capi::BuildError_DemandRange:
        case campion::project_scheduling::capi::BuildError_Panic:
            return static_cast<campion::project_scheduling::BuildError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_project_scheduling_BuildError_HPP
