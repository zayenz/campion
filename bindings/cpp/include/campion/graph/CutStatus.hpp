#ifndef CAMPION_graph_CutStatus_HPP
#define CAMPION_graph_CutStatus_HPP

#include "CutStatus.d.hpp"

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

inline campion::graph::capi::CutStatus campion::graph::CutStatus::AsFFI() const {
    return static_cast<campion::graph::capi::CutStatus>(value);
}

inline campion::graph::CutStatus campion::graph::CutStatus::FromFFI(campion::graph::capi::CutStatus c_enum) {
    switch (c_enum) {
        case campion::graph::capi::CutStatus_Optimal:
        case campion::graph::capi::CutStatus_Infeasible:
            return static_cast<campion::graph::CutStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_CutStatus_HPP
