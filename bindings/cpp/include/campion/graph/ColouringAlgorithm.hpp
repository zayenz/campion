#ifndef CAMPION_graph_ColouringAlgorithm_HPP
#define CAMPION_graph_ColouringAlgorithm_HPP

#include "ColouringAlgorithm.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {

} // namespace capi
} // namespace

inline campion::graph::capi::ColouringAlgorithm campion::graph::ColouringAlgorithm::AsFFI() const {
    return static_cast<campion::graph::capi::ColouringAlgorithm>(value);
}

inline campion::graph::ColouringAlgorithm campion::graph::ColouringAlgorithm::FromFFI(campion::graph::capi::ColouringAlgorithm c_enum) {
    switch (c_enum) {
        case campion::graph::capi::ColouringAlgorithm_Dsatur:
        case campion::graph::capi::ColouringAlgorithm_LargestFirst:
        case campion::graph::capi::ColouringAlgorithm_SmallestLast:
        case campion::graph::capi::ColouringAlgorithm_Rlf:
            return static_cast<campion::graph::ColouringAlgorithm::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_ColouringAlgorithm_HPP
