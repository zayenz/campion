#ifndef CAMPION_machine_scheduling_BuildError_HPP
#define CAMPION_machine_scheduling_BuildError_HPP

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


namespace campion::machine_scheduling {
namespace capi {

} // namespace capi
} // namespace

inline campion::machine_scheduling::capi::BuildError campion::machine_scheduling::BuildError::AsFFI() const {
    return static_cast<campion::machine_scheduling::capi::BuildError>(value);
}

inline campion::machine_scheduling::BuildError campion::machine_scheduling::BuildError::FromFFI(campion::machine_scheduling::capi::BuildError c_enum) {
    switch (c_enum) {
        case campion::machine_scheduling::capi::BuildError_UnknownJob:
        case campion::machine_scheduling::capi::BuildError_WrongProcessingTimes:
        case campion::machine_scheduling::capi::BuildError_NegativeProcessingTime:
        case campion::machine_scheduling::capi::BuildError_NegativeReleaseDate:
        case campion::machine_scheduling::capi::BuildError_NegativeDueDate:
        case campion::machine_scheduling::capi::BuildError_NegativeWeight:
        case campion::machine_scheduling::capi::BuildError_EmptySteps:
        case campion::machine_scheduling::capi::BuildError_StepLengthMismatch:
        case campion::machine_scheduling::capi::BuildError_NegativeStepTime:
        case campion::machine_scheduling::capi::BuildError_StepTimesNotIncreasing:
        case campion::machine_scheduling::capi::BuildError_StepCostsDecrease:
        case campion::machine_scheduling::capi::BuildError_StepCostWithoutMaxCost:
        case campion::machine_scheduling::capi::BuildError_NoMachines:
        case campion::machine_scheduling::capi::BuildError_SpeedBelowOne:
        case campion::machine_scheduling::capi::BuildError_PreemptionOnUnequalMachines:
        case campion::machine_scheduling::capi::BuildError_MissingDueDate:
        case campion::machine_scheduling::capi::BuildError_PrecedenceCycle:
        case campion::machine_scheduling::capi::BuildError_TimeRange:
        case campion::machine_scheduling::capi::BuildError_ObjectiveRange:
        case campion::machine_scheduling::capi::BuildError_Panic:
            return static_cast<campion::machine_scheduling::BuildError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_machine_scheduling_BuildError_HPP
