#ifndef CAMPION_pbqp_BuildError_HPP
#define CAMPION_pbqp_BuildError_HPP

#include "BuildError.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::pbqp {
namespace capi {

} // namespace capi
} // namespace

inline campion::pbqp::capi::BuildError campion::pbqp::BuildError::AsFFI() const {
    return static_cast<campion::pbqp::capi::BuildError>(value);
}

inline campion::pbqp::BuildError campion::pbqp::BuildError::FromFFI(campion::pbqp::capi::BuildError c_enum) {
    switch (c_enum) {
        case campion::pbqp::capi::BuildError_EmptyDomain:
        case campion::pbqp::capi::BuildError_InvalidCost:
        case campion::pbqp::capi::BuildError_MatrixSize:
        case campion::pbqp::capi::BuildError_UnknownNode:
        case campion::pbqp::capi::BuildError_UnknownMatrix:
        case campion::pbqp::capi::BuildError_SelfEdge:
        case campion::pbqp::capi::BuildError_MatrixShape:
        case campion::pbqp::capi::BuildError_OptionLabelCount:
        case campion::pbqp::capi::BuildError_CostRange:
        case campion::pbqp::capi::BuildError_Digits:
        case campion::pbqp::capi::BuildError_InvalidLabel:
        case campion::pbqp::capi::BuildError_Panic:
            return static_cast<campion::pbqp::BuildError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_pbqp_BuildError_HPP
