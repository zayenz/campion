#ifndef CAMPION_machine_scheduling_ReadError_HPP
#define CAMPION_machine_scheduling_ReadError_HPP

#include "ReadError.d.hpp"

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

inline campion::machine_scheduling::capi::ReadError campion::machine_scheduling::ReadError::AsFFI() const {
    return static_cast<campion::machine_scheduling::capi::ReadError>(value);
}

inline campion::machine_scheduling::ReadError campion::machine_scheduling::ReadError::FromFFI(campion::machine_scheduling::capi::ReadError c_enum) {
    switch (c_enum) {
        case campion::machine_scheduling::capi::ReadError_Layout:
        case campion::machine_scheduling::capi::ReadError_Model:
        case campion::machine_scheduling::capi::ReadError_Panic:
            return static_cast<campion::machine_scheduling::ReadError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_machine_scheduling_ReadError_HPP
