#ifndef CAMPION_network_PageRankOptions_HPP
#define CAMPION_network_PageRankOptions_HPP

#include "PageRankOptions.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Dangling.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::PageRankOptions campion_network_PageRankOptions_defaults(void);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::network::PageRankOptions campion::network::PageRankOptions::defaults() {
    auto result = campion::network::capi::campion_network_PageRankOptions_defaults();
    return campion::network::PageRankOptions::FromFFI(result);
}


inline campion::network::capi::PageRankOptions campion::network::PageRankOptions::AsFFI() const {
    return campion::network::capi::PageRankOptions {
        /* .alpha = */ alpha,
        /* .dangling = */ dangling.AsFFI(),
        /* .tolerance = */ tolerance,
        /* .max_iterations = */ max_iterations,
    };
}

inline campion::network::PageRankOptions campion::network::PageRankOptions::FromFFI(campion::network::capi::PageRankOptions c_struct) {
    return campion::network::PageRankOptions {
        /* .alpha = */ c_struct.alpha,
        /* .dangling = */ campion::network::Dangling::FromFFI(c_struct.dangling),
        /* .tolerance = */ c_struct.tolerance,
        /* .max_iterations = */ c_struct.max_iterations,
    };
}


#endif // CAMPION_network_PageRankOptions_HPP
