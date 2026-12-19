#ifndef CAMPION_network_NodePair_HPP
#define CAMPION_network_NodePair_HPP

#include "NodePair.d.hpp"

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


inline campion::network::capi::NodePair campion::network::NodePair::AsFFI() const {
    return campion::network::capi::NodePair {
        /* .from = */ from,
        /* .to = */ to,
    };
}

inline campion::network::NodePair campion::network::NodePair::FromFFI(campion::network::capi::NodePair c_struct) {
    return campion::network::NodePair {
        /* .from = */ c_struct.from,
        /* .to = */ c_struct.to,
    };
}


#endif // CAMPION_network_NodePair_HPP
