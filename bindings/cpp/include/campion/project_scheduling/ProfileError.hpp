#ifndef CAMPION_project_scheduling_ProfileError_HPP
#define CAMPION_project_scheduling_ProfileError_HPP

#include "ProfileError.d.hpp"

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

inline campion::project_scheduling::capi::ProfileError campion::project_scheduling::ProfileError::AsFFI() const {
    return static_cast<campion::project_scheduling::capi::ProfileError>(value);
}

inline campion::project_scheduling::ProfileError campion::project_scheduling::ProfileError::FromFFI(campion::project_scheduling::capi::ProfileError c_enum) {
    switch (c_enum) {
        case campion::project_scheduling::capi::ProfileError_NegativeCapacity:
        case campion::project_scheduling::capi::ProfileError_NegativeDuration:
        case campion::project_scheduling::capi::ProfileError_NegativeDemand:
        case campion::project_scheduling::capi::ProfileError_TimeRange:
        case campion::project_scheduling::capi::ProfileError_DemandRange:
        case campion::project_scheduling::capi::ProfileError_Panic:
            return static_cast<campion::project_scheduling::ProfileError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_project_scheduling_ProfileError_HPP
