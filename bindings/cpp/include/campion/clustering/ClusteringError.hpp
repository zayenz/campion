#ifndef CAMPION_clustering_ClusteringError_HPP
#define CAMPION_clustering_ClusteringError_HPP

#include "ClusteringError.d.hpp"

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

inline campion::clustering::capi::ClusteringError campion::clustering::ClusteringError::AsFFI() const {
    return static_cast<campion::clustering::capi::ClusteringError>(value);
}

inline campion::clustering::ClusteringError campion::clustering::ClusteringError::FromFFI(campion::clustering::capi::ClusteringError c_enum) {
    switch (c_enum) {
        case campion::clustering::capi::ClusteringError_NoPoints:
        case campion::clustering::capi::ClusteringError_NoDimensions:
        case campion::clustering::capi::ClusteringError_CoordinateCount:
        case campion::clustering::capi::ClusteringError_NonFiniteCoordinate:
        case campion::clustering::capi::ClusteringError_NoClusters:
        case campion::clustering::capi::ClusteringError_TooManyClusters:
        case campion::clustering::capi::ClusteringError_CentreCount:
        case campion::clustering::capi::ClusteringError_CentreOutOfRange:
        case campion::clustering::capi::ClusteringError_RepeatedCentre:
        case campion::clustering::capi::ClusteringError_ZeroBatchSize:
        case campion::clustering::capi::ClusteringError_ZeroIterations:
        case campion::clustering::capi::ClusteringError_NumericRange:
        case campion::clustering::capi::ClusteringError_NotOneDimensional:
        case campion::clustering::capi::ClusteringError_TooManyPoints:
        case campion::clustering::capi::ClusteringError_NoObjects:
        case campion::clustering::capi::ClusteringError_EntryCount:
        case campion::clustering::capi::ClusteringError_NonFiniteEntry:
        case campion::clustering::capi::ClusteringError_NonZeroDiagonal:
        case campion::clustering::capi::ClusteringError_NegativeEntry:
        case campion::clustering::capi::ClusteringError_Asymmetric:
        case campion::clustering::capi::ClusteringError_CostOutOfRange:
        case campion::clustering::capi::ClusteringError_StartOutOfRange:
        case campion::clustering::capi::ClusteringError_InvalidEps:
        case campion::clustering::capi::ClusteringError_NoMinPoints:
        case campion::clustering::capi::ClusteringError_MethodNeedsFloat64:
        case campion::clustering::capi::ClusteringError_NotPlanar:
        case campion::clustering::capi::ClusteringError_CoordinateOutOfRange:
        case campion::clustering::capi::ClusteringError_Panic:
            return static_cast<campion::clustering::ClusteringError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_clustering_ClusteringError_HPP
