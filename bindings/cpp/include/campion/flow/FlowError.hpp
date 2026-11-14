#ifndef CAMPION_flow_FlowError_HPP
#define CAMPION_flow_FlowError_HPP

#include "FlowError.d.hpp"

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

inline campion::flow::capi::FlowError campion::flow::FlowError::AsFFI() const {
    return static_cast<campion::flow::capi::FlowError>(value);
}

inline campion::flow::FlowError campion::flow::FlowError::FromFFI(campion::flow::capi::FlowError c_enum) {
    switch (c_enum) {
        case campion::flow::capi::FlowError_SupplyCount:
        case campion::flow::capi::FlowError_ArcCount:
        case campion::flow::capi::FlowError_NegativeLowerBound:
        case campion::flow::capi::FlowError_LowerAboveCapacity:
        case campion::flow::capi::FlowError_InvalidCost:
        case campion::flow::capi::FlowError_UnbalancedSupplies:
        case campion::flow::capi::FlowError_AmountRange:
        case campion::flow::capi::FlowError_CostRange:
        case campion::flow::capi::FlowError_CostOverflow:
        case campion::flow::capi::FlowError_Rounding:
        case campion::flow::capi::FlowError_NegativeAmount:
        case campion::flow::capi::FlowError_InvalidQuota:
        case campion::flow::capi::FlowError_UnknownEnd:
        case campion::flow::capi::FlowError_LinkCount:
        case campion::flow::capi::FlowError_QuotaCount:
        case campion::flow::capi::FlowError_TooManyNodes:
        case campion::flow::capi::FlowError_TooManyEdges:
        case campion::flow::capi::FlowError_WeightCount:
        case campion::flow::capi::FlowError_NegativeWeight:
        case campion::flow::capi::FlowError_Overflow:
        case campion::flow::capi::FlowError_Panic:
            return static_cast<campion::flow::FlowError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_flow_FlowError_HPP
