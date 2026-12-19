#ifndef CAMPION_network_LouvainOptions_HPP
#define CAMPION_network_LouvainOptions_HPP

#include "LouvainOptions.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "../graph/Ratio.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::LouvainOptions campion_network_LouvainOptions_defaults(void);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::network::LouvainOptions campion::network::LouvainOptions::defaults() {
    auto result = campion::network::capi::campion_network_LouvainOptions_defaults();
    return campion::network::LouvainOptions::FromFFI(result);
}


inline campion::network::capi::LouvainOptions campion::network::LouvainOptions::AsFFI() const {
    return campion::network::capi::LouvainOptions {
        /* .resolution = */ resolution.AsFFI(),
        /* .seed = */ seed,
    };
}

inline campion::network::LouvainOptions campion::network::LouvainOptions::FromFFI(campion::network::capi::LouvainOptions c_struct) {
    return campion::network::LouvainOptions {
        /* .resolution = */ campion::graph::Ratio::FromFFI(c_struct.resolution),
        /* .seed = */ c_struct.seed,
    };
}


#endif // CAMPION_network_LouvainOptions_HPP
