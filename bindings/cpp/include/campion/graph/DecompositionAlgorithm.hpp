#ifndef CAMPION_graph_DecompositionAlgorithm_HPP
#define CAMPION_graph_DecompositionAlgorithm_HPP

#include "DecompositionAlgorithm.d.hpp"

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

inline campion::graph::capi::DecompositionAlgorithm campion::graph::DecompositionAlgorithm::AsFFI() const {
    return static_cast<campion::graph::capi::DecompositionAlgorithm>(value);
}

inline campion::graph::DecompositionAlgorithm campion::graph::DecompositionAlgorithm::FromFFI(campion::graph::capi::DecompositionAlgorithm c_enum) {
    switch (c_enum) {
        case campion::graph::capi::DecompositionAlgorithm_MinFill:
        case campion::graph::capi::DecompositionAlgorithm_MinDegree:
            return static_cast<campion::graph::DecompositionAlgorithm::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_DecompositionAlgorithm_HPP
