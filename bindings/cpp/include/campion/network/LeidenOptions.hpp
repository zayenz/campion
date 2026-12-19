#ifndef CAMPION_network_LeidenOptions_HPP
#define CAMPION_network_LeidenOptions_HPP

#include "LeidenOptions.d.hpp"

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
#include "Objective.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::LeidenOptions campion_network_LeidenOptions_defaults(void);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::network::LeidenOptions campion::network::LeidenOptions::defaults() {
    auto result = campion::network::capi::campion_network_LeidenOptions_defaults();
    return campion::network::LeidenOptions::FromFFI(result);
}


inline campion::network::capi::LeidenOptions campion::network::LeidenOptions::AsFFI() const {
    return campion::network::capi::LeidenOptions {
        /* .objective = */ objective.AsFFI(),
        /* .resolution = */ resolution.AsFFI(),
        /* .seed = */ seed,
    };
}

inline campion::network::LeidenOptions campion::network::LeidenOptions::FromFFI(campion::network::capi::LeidenOptions c_struct) {
    return campion::network::LeidenOptions {
        /* .objective = */ campion::network::Objective::FromFFI(c_struct.objective),
        /* .resolution = */ campion::graph::Ratio::FromFFI(c_struct.resolution),
        /* .seed = */ c_struct.seed,
    };
}


#endif // CAMPION_network_LeidenOptions_HPP
