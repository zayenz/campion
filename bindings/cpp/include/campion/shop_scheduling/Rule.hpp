#ifndef CAMPION_shop_scheduling_Rule_HPP
#define CAMPION_shop_scheduling_Rule_HPP

#include "Rule.d.hpp"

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

inline campion::shop_scheduling::capi::Rule campion::shop_scheduling::Rule::AsFFI() const {
    return static_cast<campion::shop_scheduling::capi::Rule>(value);
}

inline campion::shop_scheduling::Rule campion::shop_scheduling::Rule::FromFFI(campion::shop_scheduling::capi::Rule c_enum) {
    switch (c_enum) {
        case campion::shop_scheduling::capi::Rule_Spt:
        case campion::shop_scheduling::capi::Rule_Lpt:
        case campion::shop_scheduling::capi::Rule_Mwkr:
        case campion::shop_scheduling::capi::Rule_Lwkr:
            return static_cast<campion::shop_scheduling::Rule::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_shop_scheduling_Rule_HPP
