#ifndef CAMPION_network_EigenvectorOptions_HPP
#define CAMPION_network_EigenvectorOptions_HPP

#include "EigenvectorOptions.d.hpp"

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

    campion::network::capi::EigenvectorOptions campion_network_EigenvectorOptions_defaults(void);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::network::EigenvectorOptions campion::network::EigenvectorOptions::defaults() {
    auto result = campion::network::capi::campion_network_EigenvectorOptions_defaults();
    return campion::network::EigenvectorOptions::FromFFI(result);
}


inline campion::network::capi::EigenvectorOptions campion::network::EigenvectorOptions::AsFFI() const {
    return campion::network::capi::EigenvectorOptions {
        /* .tolerance = */ tolerance,
        /* .max_iterations = */ max_iterations,
    };
}

inline campion::network::EigenvectorOptions campion::network::EigenvectorOptions::FromFFI(campion::network::capi::EigenvectorOptions c_struct) {
    return campion::network::EigenvectorOptions {
        /* .tolerance = */ c_struct.tolerance,
        /* .max_iterations = */ c_struct.max_iterations,
    };
}


#endif // CAMPION_network_EigenvectorOptions_HPP
