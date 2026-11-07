#ifndef CAMPION_graph_PerfectMatchingStatus_HPP
#define CAMPION_graph_PerfectMatchingStatus_HPP

#include "PerfectMatchingStatus.d.hpp"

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

inline campion::graph::capi::PerfectMatchingStatus campion::graph::PerfectMatchingStatus::AsFFI() const {
    return static_cast<campion::graph::capi::PerfectMatchingStatus>(value);
}

inline campion::graph::PerfectMatchingStatus campion::graph::PerfectMatchingStatus::FromFFI(campion::graph::capi::PerfectMatchingStatus c_enum) {
    switch (c_enum) {
        case campion::graph::capi::PerfectMatchingStatus_Optimal:
        case campion::graph::capi::PerfectMatchingStatus_Infeasible:
            return static_cast<campion::graph::PerfectMatchingStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_PerfectMatchingStatus_HPP
