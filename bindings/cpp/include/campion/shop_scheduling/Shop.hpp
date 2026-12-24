#ifndef CAMPION_shop_scheduling_Shop_HPP
#define CAMPION_shop_scheduling_Shop_HPP

#include "Shop.d.hpp"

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

inline campion::shop_scheduling::capi::Shop campion::shop_scheduling::Shop::AsFFI() const {
    return static_cast<campion::shop_scheduling::capi::Shop>(value);
}

inline campion::shop_scheduling::Shop campion::shop_scheduling::Shop::FromFFI(campion::shop_scheduling::capi::Shop c_enum) {
    switch (c_enum) {
        case campion::shop_scheduling::capi::Shop_Flow:
        case campion::shop_scheduling::capi::Shop_Job:
        case campion::shop_scheduling::capi::Shop_Open:
            return static_cast<campion::shop_scheduling::Shop::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_shop_scheduling_Shop_HPP
