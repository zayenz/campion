#ifndef CAMPION_network_HitsOptions_HPP
#define CAMPION_network_HitsOptions_HPP

#include "HitsOptions.d.hpp"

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
    extern "C" {

    campion::network::capi::HitsOptions campion_network_HitsOptions_defaults(void);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::network::HitsOptions campion::network::HitsOptions::defaults() {
    auto result = campion::network::capi::campion_network_HitsOptions_defaults();
    return campion::network::HitsOptions::FromFFI(result);
}


inline campion::network::capi::HitsOptions campion::network::HitsOptions::AsFFI() const {
    return campion::network::capi::HitsOptions {
        /* .tolerance = */ tolerance,
        /* .max_iterations = */ max_iterations,
    };
}

inline campion::network::HitsOptions campion::network::HitsOptions::FromFFI(campion::network::capi::HitsOptions c_struct) {
    return campion::network::HitsOptions {
        /* .tolerance = */ c_struct.tolerance,
        /* .max_iterations = */ c_struct.max_iterations,
    };
}


#endif // CAMPION_network_HitsOptions_HPP
