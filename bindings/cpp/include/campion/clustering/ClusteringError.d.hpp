#ifndef CAMPION_clustering_ClusteringError_D_HPP
#define CAMPION_clustering_ClusteringError_D_HPP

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
    enum ClusteringError {
      ClusteringError_NoPoints = 0,
      ClusteringError_NoDimensions = 1,
      ClusteringError_CoordinateCount = 2,
      ClusteringError_NonFiniteCoordinate = 3,
      ClusteringError_NoClusters = 4,
      ClusteringError_TooManyClusters = 5,
      ClusteringError_CentreCount = 6,
      ClusteringError_CentreOutOfRange = 7,
      ClusteringError_RepeatedCentre = 8,
      ClusteringError_ZeroBatchSize = 9,
      ClusteringError_ZeroIterations = 10,
      ClusteringError_NumericRange = 11,
      ClusteringError_NotOneDimensional = 12,
      ClusteringError_TooManyPoints = 13,
      ClusteringError_NoObjects = 14,
      ClusteringError_EntryCount = 15,
      ClusteringError_NonFiniteEntry = 16,
      ClusteringError_NonZeroDiagonal = 17,
      ClusteringError_NegativeEntry = 18,
      ClusteringError_Asymmetric = 19,
      ClusteringError_CostOutOfRange = 20,
      ClusteringError_StartOutOfRange = 21,
      ClusteringError_InvalidEps = 22,
      ClusteringError_NoMinPoints = 23,
      ClusteringError_MethodNeedsFloat64 = 24,
      ClusteringError_NotPlanar = 25,
      ClusteringError_CoordinateOutOfRange = 26,
      ClusteringError_Panic = 27,
    };

    typedef struct ClusteringError_option {union { ClusteringError ok; }; bool is_ok; } ClusteringError_option;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * Why a clustering solve refused its input.
 */
class ClusteringError {
public:
    enum Value {
        /**
         * The point count is zero.
         */
        NoPoints = 0,
        /**
         * The dimension is zero.
         */
        NoDimensions = 1,
        /**
         * The coordinate span does not hold point count × dimension coordinates.
         */
        CoordinateCount = 2,
        /**
         * A coordinate is NaN or infinite.
         */
        NonFiniteCoordinate = 3,
        /**
         * The number of clusters is zero.
         */
        NoClusters = 4,
        /**
         * The number of clusters is above the number of points or objects.
         */
        TooManyClusters = 5,
        /**
         * The number of initial centres differs from the number of clusters.
         */
        CentreCount = 6,
        /**
         * An initial centre is not below the point count.
         */
        CentreOutOfRange = 7,
        /**
         * An initial centre appears twice.
         */
        RepeatedCentre = 8,
        /**
         * A mini-batch size is zero.
         */
        ZeroBatchSize = 9,
        /**
         * A cap on iterations or batches is zero.
         */
        ZeroIterations = 10,
        /**
         * The points are too far apart for the arithmetic to stay finite.
         */
        NumericRange = 11,
        /**
         * Exact k-means takes points in one dimension only.
         */
        NotOneDimensional = 12,
        /**
         * Brute force takes at most 12 points.
         */
        TooManyPoints = 13,
        /**
         * The object count of a matrix is zero.
         */
        NoObjects = 14,
        /**
         * The entry span does not hold n × n entries.
         */
        EntryCount = 15,
        /**
         * A `double` entry is NaN or infinite.
         */
        NonFiniteEntry = 16,
        /**
         * An entry on the diagonal is not zero.
         */
        NonZeroDiagonal = 17,
        /**
         * An entry is negative.
         */
        NegativeEntry = 18,
        /**
         * An entry below the diagonal differs from its mirror above it.
         */
        Asymmetric = 19,
        /**
         * The entries are too large for the cost type to hold every clustering's cost,
         * or the sums of a linkage.
         */
        CostOutOfRange = 20,
        /**
         * The start object of k-center is not below the object count.
         */
        StartOutOfRange = 21,
        /**
         * DBSCAN's `eps` is NaN or negative.
         */
        InvalidEps = 22,
        /**
         * DBSCAN's `min_points` is zero.
         */
        NoMinPoints = 23,
        /**
         * Average and Ward linkage divide, so they take `double` entries only.
         */
        MethodNeedsFloat64 = 24,
        /**
         * DBSCAN in the plane takes points in two dimensions only.
         */
        NotPlanar = 25,
        /**
         * A coordinate of a point in the plane is nonzero and of a magnitude below
         * 2^−480 or above 2^480, outside the range that the R-tree answers exactly.
         */
        CoordinateOutOfRange = 26,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 27,
    };

    ClusteringError(): value(Value::NoPoints) {}

    // Implicit conversions between enum and ::Value
    constexpr ClusteringError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::clustering::capi::ClusteringError AsFFI() const;
    inline static campion::clustering::ClusteringError FromFFI(campion::clustering::capi::ClusteringError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_clustering_ClusteringError_D_HPP
