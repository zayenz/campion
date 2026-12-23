#ifndef CAMPION_machine_scheduling_Statistics_HPP
#define CAMPION_machine_scheduling_Statistics_HPP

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


namespace campion::machine_scheduling {
namespace capi {

} // namespace capi
} // namespace


inline campion::machine_scheduling::capi::Statistics campion::machine_scheduling::Statistics::AsFFI() const {
    return campion::machine_scheduling::capi::Statistics {
        /* .nodes = */ nodes,
        /* .elapsed = */ elapsed,
    };
}

inline campion::machine_scheduling::Statistics campion::machine_scheduling::Statistics::FromFFI(campion::machine_scheduling::capi::Statistics c_struct) {
    return campion::machine_scheduling::Statistics {
        /* .nodes = */ c_struct.nodes,
        /* .elapsed = */ c_struct.elapsed,
    };
}


#endif // CAMPION_machine_scheduling_Statistics_HPP
