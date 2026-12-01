#ifndef CAMPION_project_scheduling_StnStatus_HPP
#define CAMPION_project_scheduling_StnStatus_HPP

#include "StnStatus.d.hpp"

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

inline campion::project_scheduling::capi::StnStatus campion::project_scheduling::StnStatus::AsFFI() const {
    return static_cast<campion::project_scheduling::capi::StnStatus>(value);
}

inline campion::project_scheduling::StnStatus campion::project_scheduling::StnStatus::FromFFI(campion::project_scheduling::capi::StnStatus c_enum) {
    switch (c_enum) {
        case campion::project_scheduling::capi::StnStatus_Consistent:
        case campion::project_scheduling::capi::StnStatus_Inconsistent:
            return static_cast<campion::project_scheduling::StnStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_project_scheduling_StnStatus_HPP
