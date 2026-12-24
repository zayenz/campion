#ifndef CAMPION_shop_scheduling_Status_HPP
#define CAMPION_shop_scheduling_Status_HPP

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


namespace campion::shop_scheduling {
namespace capi {

} // namespace capi
} // namespace

inline campion::shop_scheduling::capi::Status campion::shop_scheduling::Status::AsFFI() const {
    return static_cast<campion::shop_scheduling::capi::Status>(value);
}

inline campion::shop_scheduling::Status campion::shop_scheduling::Status::FromFFI(campion::shop_scheduling::capi::Status c_enum) {
    switch (c_enum) {
        case campion::shop_scheduling::capi::Status_Optimal:
        case campion::shop_scheduling::capi::Status_Feasible:
            return static_cast<campion::shop_scheduling::Status::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_shop_scheduling_Status_HPP
