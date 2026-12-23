#ifndef CAMPION_machine_scheduling_Status_HPP
#define CAMPION_machine_scheduling_Status_HPP

#include "Status.d.hpp"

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

inline campion::machine_scheduling::capi::Status campion::machine_scheduling::Status::AsFFI() const {
    return static_cast<campion::machine_scheduling::capi::Status>(value);
}

inline campion::machine_scheduling::Status campion::machine_scheduling::Status::FromFFI(campion::machine_scheduling::capi::Status c_enum) {
    switch (c_enum) {
        case campion::machine_scheduling::capi::Status_Optimal:
        case campion::machine_scheduling::capi::Status_Feasible:
            return static_cast<campion::machine_scheduling::Status::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_machine_scheduling_Status_HPP
