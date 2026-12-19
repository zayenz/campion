#ifndef CAMPION_network_Dangling_HPP
#define CAMPION_network_Dangling_HPP

#include "Dangling.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::network {
namespace capi {

} // namespace capi
} // namespace

inline campion::network::capi::Dangling campion::network::Dangling::AsFFI() const {
    return static_cast<campion::network::capi::Dangling>(value);
}

inline campion::network::Dangling campion::network::Dangling::FromFFI(campion::network::capi::Dangling c_enum) {
    switch (c_enum) {
        case campion::network::capi::Dangling_Personalisation:
        case campion::network::capi::Dangling_Uniform:
            return static_cast<campion::network::Dangling::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_network_Dangling_HPP
