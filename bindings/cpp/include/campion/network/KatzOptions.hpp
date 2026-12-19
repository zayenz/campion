#ifndef CAMPION_network_KatzOptions_HPP
#define CAMPION_network_KatzOptions_HPP

#include "KatzOptions.d.hpp"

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

    campion::network::capi::KatzOptions campion_network_KatzOptions_defaults(void);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::network::KatzOptions campion::network::KatzOptions::defaults() {
    auto result = campion::network::capi::campion_network_KatzOptions_defaults();
    return campion::network::KatzOptions::FromFFI(result);
}


inline campion::network::capi::KatzOptions campion::network::KatzOptions::AsFFI() const {
    return campion::network::capi::KatzOptions {
        /* .alpha = */ alpha,
        /* .beta = */ beta,
        /* .tolerance = */ tolerance,
        /* .max_iterations = */ max_iterations,
    };
}

inline campion::network::KatzOptions campion::network::KatzOptions::FromFFI(campion::network::capi::KatzOptions c_struct) {
    return campion::network::KatzOptions {
        /* .alpha = */ c_struct.alpha,
        /* .beta = */ c_struct.beta,
        /* .tolerance = */ c_struct.tolerance,
        /* .max_iterations = */ c_struct.max_iterations,
    };
}


#endif // CAMPION_network_KatzOptions_HPP
