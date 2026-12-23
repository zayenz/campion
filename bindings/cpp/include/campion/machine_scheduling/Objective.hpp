#ifndef CAMPION_machine_scheduling_Objective_HPP
#define CAMPION_machine_scheduling_Objective_HPP

#include "Objective.d.hpp"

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

inline campion::machine_scheduling::capi::Objective campion::machine_scheduling::Objective::AsFFI() const {
    return static_cast<campion::machine_scheduling::capi::Objective>(value);
}

inline campion::machine_scheduling::Objective campion::machine_scheduling::Objective::FromFFI(campion::machine_scheduling::capi::Objective c_enum) {
    switch (c_enum) {
        case campion::machine_scheduling::capi::Objective_Makespan:
        case campion::machine_scheduling::capi::Objective_MaxLateness:
        case campion::machine_scheduling::capi::Objective_WeightedCompletion:
        case campion::machine_scheduling::capi::Objective_LateJobs:
        case campion::machine_scheduling::capi::Objective_WeightedLateJobs:
        case campion::machine_scheduling::capi::Objective_WeightedTardiness:
        case campion::machine_scheduling::capi::Objective_MaxCost:
            return static_cast<campion::machine_scheduling::Objective::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_machine_scheduling_Objective_HPP
