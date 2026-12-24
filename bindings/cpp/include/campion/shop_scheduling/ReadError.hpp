#ifndef CAMPION_shop_scheduling_ReadError_HPP
#define CAMPION_shop_scheduling_ReadError_HPP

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


namespace campion::shop_scheduling {
namespace capi {

} // namespace capi
} // namespace

inline campion::shop_scheduling::capi::ReadError campion::shop_scheduling::ReadError::AsFFI() const {
    return static_cast<campion::shop_scheduling::capi::ReadError>(value);
}

inline campion::shop_scheduling::ReadError campion::shop_scheduling::ReadError::FromFFI(campion::shop_scheduling::capi::ReadError c_enum) {
    switch (c_enum) {
        case campion::shop_scheduling::capi::ReadError_Layout:
        case campion::shop_scheduling::capi::ReadError_Model:
        case campion::shop_scheduling::capi::ReadError_SeveralInstances:
        case campion::shop_scheduling::capi::ReadError_Panic:
            return static_cast<campion::shop_scheduling::ReadError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_shop_scheduling_ReadError_HPP
