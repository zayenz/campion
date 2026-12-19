#ifndef CAMPION_network_NetworkError_HPP
#define CAMPION_network_NetworkError_HPP

#include "NetworkError.d.hpp"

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

inline campion::network::capi::NetworkError campion::network::NetworkError::AsFFI() const {
    return static_cast<campion::network::capi::NetworkError>(value);
}

inline campion::network::NetworkError campion::network::NetworkError::FromFFI(campion::network::capi::NetworkError c_enum) {
    switch (c_enum) {
        case campion::network::capi::NetworkError_WeightCount:
        case campion::network::capi::NetworkError_InvalidWeight:
        case campion::network::capi::NetworkError_Overflow:
        case campion::network::capi::NetworkError_NoNodes:
        case campion::network::capi::NetworkError_Disconnected:
        case campion::network::capi::NetworkError_InvalidOption:
        case campion::network::capi::NetworkError_PathCountOverflow:
        case campion::network::capi::NetworkError_NotFinite:
        case campion::network::capi::NetworkError_NotConverged:
        case campion::network::capi::NetworkError_NotUnique:
        case campion::network::capi::NetworkError_OutOfRange:
        case campion::network::capi::NetworkError_Panic:
            return static_cast<campion::network::NetworkError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_network_NetworkError_HPP
