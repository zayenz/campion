#ifndef CAMPION_clustering_ReadError_HPP
#define CAMPION_clustering_ReadError_HPP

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


namespace campion::clustering {
namespace capi {

} // namespace capi
} // namespace

inline campion::clustering::capi::ReadError campion::clustering::ReadError::AsFFI() const {
    return static_cast<campion::clustering::capi::ReadError>(value);
}

inline campion::clustering::ReadError campion::clustering::ReadError::FromFFI(campion::clustering::capi::ReadError c_enum) {
    switch (c_enum) {
        case campion::clustering::capi::ReadError_Layout:
        case campion::clustering::capi::ReadError_NoPoints:
        case campion::clustering::capi::ReadError_RaggedRow:
        case campion::clustering::capi::ReadError_Panic:
            return static_cast<campion::clustering::ReadError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_clustering_ReadError_HPP
