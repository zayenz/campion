#ifndef CAMPION_shop_scheduling_Statistics_HPP
#define CAMPION_shop_scheduling_Statistics_HPP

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


namespace campion::shop_scheduling {
namespace capi {

} // namespace capi
} // namespace


inline campion::shop_scheduling::capi::Statistics campion::shop_scheduling::Statistics::AsFFI() const {
    return campion::shop_scheduling::capi::Statistics {
        /* .nodes = */ nodes,
        /* .elapsed = */ elapsed,
    };
}

inline campion::shop_scheduling::Statistics campion::shop_scheduling::Statistics::FromFFI(campion::shop_scheduling::capi::Statistics c_struct) {
    return campion::shop_scheduling::Statistics {
        /* .nodes = */ c_struct.nodes,
        /* .elapsed = */ c_struct.elapsed,
    };
}


#endif // CAMPION_shop_scheduling_Statistics_HPP
