#ifndef CAMPION_machine_scheduling_SolveError_HPP
#define CAMPION_machine_scheduling_SolveError_HPP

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


namespace campion::machine_scheduling {
namespace capi {

} // namespace capi
} // namespace

inline campion::machine_scheduling::capi::SolveError campion::machine_scheduling::SolveError::AsFFI() const {
    return static_cast<campion::machine_scheduling::capi::SolveError>(value);
}

inline campion::machine_scheduling::SolveError campion::machine_scheduling::SolveError::FromFFI(campion::machine_scheduling::capi::SolveError c_enum) {
    switch (c_enum) {
        case campion::machine_scheduling::capi::SolveError_MachineEnvironment:
        case campion::machine_scheduling::capi::SolveError_NonIdenticalMachines:
        case campion::machine_scheduling::capi::SolveError_ReleaseDates:
        case campion::machine_scheduling::capi::SolveError_Precedences:
        case campion::machine_scheduling::capi::SolveError_NonPreemptive:
        case campion::machine_scheduling::capi::SolveError_Preemption:
        case campion::machine_scheduling::capi::SolveError_UnequalWeights:
        case campion::machine_scheduling::capi::SolveError_WrongObjective:
        case campion::machine_scheduling::capi::SolveError_TableTooLarge:
        case campion::machine_scheduling::capi::SolveError_MatrixTooLarge:
        case campion::machine_scheduling::capi::SolveError_CostRange:
        case campion::machine_scheduling::capi::SolveError_NonUnitWeight:
        case campion::machine_scheduling::capi::SolveError_LengthMismatch:
        case campion::machine_scheduling::capi::SolveError_NegativeProcessingTime:
        case campion::machine_scheduling::capi::SolveError_TimeRange:
        case campion::machine_scheduling::capi::SolveError_LatenessRange:
        case campion::machine_scheduling::capi::SolveError_InvalidTimeLimit:
        case campion::machine_scheduling::capi::SolveError_Panic:
            return static_cast<campion::machine_scheduling::SolveError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_machine_scheduling_SolveError_HPP
