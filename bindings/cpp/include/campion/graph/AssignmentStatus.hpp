#ifndef CAMPION_graph_AssignmentStatus_HPP
#define CAMPION_graph_AssignmentStatus_HPP

#include "AssignmentStatus.d.hpp"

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

inline campion::graph::capi::AssignmentStatus campion::graph::AssignmentStatus::AsFFI() const {
    return static_cast<campion::graph::capi::AssignmentStatus>(value);
}

inline campion::graph::AssignmentStatus campion::graph::AssignmentStatus::FromFFI(campion::graph::capi::AssignmentStatus c_enum) {
    switch (c_enum) {
        case campion::graph::capi::AssignmentStatus_Optimal:
        case campion::graph::capi::AssignmentStatus_Infeasible:
            return static_cast<campion::graph::AssignmentStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_AssignmentStatus_HPP
