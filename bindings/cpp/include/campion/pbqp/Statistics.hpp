#ifndef CAMPION_pbqp_Statistics_HPP
#define CAMPION_pbqp_Statistics_HPP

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


namespace campion::pbqp {
namespace capi {

} // namespace capi
} // namespace


inline campion::pbqp::capi::Statistics campion::pbqp::Statistics::AsFFI() const {
    return campion::pbqp::capi::Statistics {
        /* .nodes = */ nodes,
        /* .elapsed = */ elapsed,
    };
}

inline campion::pbqp::Statistics campion::pbqp::Statistics::FromFFI(campion::pbqp::capi::Statistics c_struct) {
    return campion::pbqp::Statistics {
        /* .nodes = */ c_struct.nodes,
        /* .elapsed = */ c_struct.elapsed,
    };
}


#endif // CAMPION_pbqp_Statistics_HPP
