#ifndef CAMPION_pbqp_ReadError_HPP
#define CAMPION_pbqp_ReadError_HPP

#include "ReadError.d.hpp"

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

inline campion::pbqp::capi::ReadError campion::pbqp::ReadError::AsFFI() const {
    return static_cast<campion::pbqp::capi::ReadError>(value);
}

inline campion::pbqp::ReadError campion::pbqp::ReadError::FromFFI(campion::pbqp::capi::ReadError c_enum) {
    switch (c_enum) {
        case campion::pbqp::capi::ReadError_Layout:
        case campion::pbqp::capi::ReadError_NonPairwise:
        case campion::pbqp::capi::ReadError_UnsupportedFunctionType:
        case campion::pbqp::capi::ReadError_UnsupportedHdf5Feature:
        case campion::pbqp::capi::ReadError_InvalidCost:
        case campion::pbqp::capi::ReadError_CostOutOfRange:
        case campion::pbqp::capi::ReadError_Model:
        case campion::pbqp::capi::ReadError_Panic:
            return static_cast<campion::pbqp::ReadError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_pbqp_ReadError_HPP
