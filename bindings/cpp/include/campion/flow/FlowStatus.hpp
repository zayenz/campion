#ifndef CAMPION_flow_FlowStatus_HPP
#define CAMPION_flow_FlowStatus_HPP

#include "FlowStatus.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::flow {
namespace capi {

} // namespace capi
} // namespace

inline campion::flow::capi::FlowStatus campion::flow::FlowStatus::AsFFI() const {
    return static_cast<campion::flow::capi::FlowStatus>(value);
}

inline campion::flow::FlowStatus campion::flow::FlowStatus::FromFFI(campion::flow::capi::FlowStatus c_enum) {
    switch (c_enum) {
        case campion::flow::capi::FlowStatus_Optimal:
        case campion::flow::capi::FlowStatus_Infeasible:
        case campion::flow::capi::FlowStatus_Unbounded:
            return static_cast<campion::flow::FlowStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_flow_FlowStatus_HPP
