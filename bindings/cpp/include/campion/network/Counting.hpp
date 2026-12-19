#ifndef CAMPION_network_Counting_HPP
#define CAMPION_network_Counting_HPP

#include "Counting.d.hpp"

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

inline campion::network::capi::Counting campion::network::Counting::AsFFI() const {
    return static_cast<campion::network::capi::Counting>(value);
}

inline campion::network::Counting campion::network::Counting::FromFFI(campion::network::capi::Counting c_enum) {
    switch (c_enum) {
        case campion::network::capi::Counting_Exact:
        case campion::network::capi::Counting_Float:
            return static_cast<campion::network::Counting::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_network_Counting_HPP
