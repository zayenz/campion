#ifndef CAMPION_network_BetweennessOptions_HPP
#define CAMPION_network_BetweennessOptions_HPP

#include "BetweennessOptions.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Counting.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::BetweennessOptions campion_network_BetweennessOptions_defaults(void);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::network::BetweennessOptions campion::network::BetweennessOptions::defaults() {
    auto result = campion::network::capi::campion_network_BetweennessOptions_defaults();
    return campion::network::BetweennessOptions::FromFFI(result);
}


inline campion::network::capi::BetweennessOptions campion::network::BetweennessOptions::AsFFI() const {
    return campion::network::capi::BetweennessOptions {
        /* .counting = */ counting.AsFFI(),
        /* .normalized = */ normalized,
        /* .endpoints = */ endpoints,
    };
}

inline campion::network::BetweennessOptions campion::network::BetweennessOptions::FromFFI(campion::network::capi::BetweennessOptions c_struct) {
    return campion::network::BetweennessOptions {
        /* .counting = */ campion::network::Counting::FromFFI(c_struct.counting),
        /* .normalized = */ c_struct.normalized,
        /* .endpoints = */ c_struct.endpoints,
    };
}


#endif // CAMPION_network_BetweennessOptions_HPP
