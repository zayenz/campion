#ifndef CAMPION_project_scheduling_ReadError_HPP
#define CAMPION_project_scheduling_ReadError_HPP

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


namespace campion::project_scheduling {
namespace capi {

} // namespace capi
} // namespace

inline campion::project_scheduling::capi::ReadError campion::project_scheduling::ReadError::AsFFI() const {
    return static_cast<campion::project_scheduling::capi::ReadError>(value);
}

inline campion::project_scheduling::ReadError campion::project_scheduling::ReadError::FromFFI(campion::project_scheduling::capi::ReadError c_enum) {
    switch (c_enum) {
        case campion::project_scheduling::capi::ReadError_Layout:
        case campion::project_scheduling::capi::ReadError_Model:
        case campion::project_scheduling::capi::ReadError_Panic:
            return static_cast<campion::project_scheduling::ReadError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_project_scheduling_ReadError_HPP
