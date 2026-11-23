#ifndef CAMPION_graph_EulerStatus_HPP
#define CAMPION_graph_EulerStatus_HPP

#include "EulerStatus.d.hpp"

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

inline campion::graph::capi::EulerStatus campion::graph::EulerStatus::AsFFI() const {
    return static_cast<campion::graph::capi::EulerStatus>(value);
}

inline campion::graph::EulerStatus campion::graph::EulerStatus::FromFFI(campion::graph::capi::EulerStatus c_enum) {
    switch (c_enum) {
        case campion::graph::capi::EulerStatus_Circuit:
        case campion::graph::capi::EulerStatus_Trail:
        case campion::graph::capi::EulerStatus_Unbalanced:
        case campion::graph::capi::EulerStatus_Disconnected:
            return static_cast<campion::graph::EulerStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_EulerStatus_HPP
