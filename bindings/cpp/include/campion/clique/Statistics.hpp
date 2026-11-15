#ifndef CAMPION_clique_Statistics_HPP
#define CAMPION_clique_Statistics_HPP

#include "Statistics.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clique {
namespace capi {

} // namespace capi
} // namespace


inline campion::clique::capi::Statistics campion::clique::Statistics::AsFFI() const {
    return campion::clique::capi::Statistics {
        /* .nodes = */ nodes,
        /* .elapsed = */ elapsed,
    };
}

inline campion::clique::Statistics campion::clique::Statistics::FromFFI(campion::clique::capi::Statistics c_struct) {
    return campion::clique::Statistics {
        /* .nodes = */ c_struct.nodes,
        /* .elapsed = */ c_struct.elapsed,
    };
}


#endif // CAMPION_clique_Statistics_HPP
