#ifndef CAMPION_path_search_PathError_D_HPP
#define CAMPION_path_search_PathError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::path_search {
namespace capi {
    enum PathError {
      PathError_WeightCount = 0,
      PathError_InvalidWeight = 1,
      PathError_UnknownSource = 2,
      PathError_NegativeWeight = 3,
      PathError_Overflow = 4,
      PathError_TooLarge = 5,
      PathError_Rounding = 6,
      PathError_TooManyArcs = 7,
      PathError_UnknownNode = 8,
      PathError_UnknownTarget = 9,
      PathError_HeuristicCount = 10,
      PathError_HeuristicOutOfRange = 11,
      PathError_InconsistentHeuristic = 12,
      PathError_TimeCount = 13,
      PathError_NegativeTime = 14,
      PathError_ZeroTimeCycle = 15,
      PathError_Panic = 16,
    };

    typedef struct PathError_option {union { PathError ok; }; bool is_ok; } PathError_option;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * Why a path solve, a hierarchy build or a query refused its input. A workspace
 * keeps its previous result, except after `Panic`.
 */
class PathError {
public:
    enum Value {
        /**
         * The weight span does not have one weight per edge.
         */
        WeightCount = 0,
        /**
         * A `double` weight is NaN or negative infinity.
         */
        InvalidWeight = 1,
        /**
         * The source is not below the node count.
         */
        UnknownSource = 2,
        /**
         * A weight is negative, which Dijkstra's algorithm, the contraction hierarchy, A*,
         * bidirectional Dijkstra and Yen's algorithm refuse. On `double`, -0.0 is not
         * negative.
         */
        NegativeWeight = 3,
        /**
         * With n the node count, k 4n rounded up to a power of two, and W the largest
         * magnitude of a finite weight, kW is not finite. So the largest `int64_t`
         * magnitude accepted is 2^61 - 1 on one node, 2^60 - 1 on two and 2^59 - 1 on
         * three or four, even when every distance would fit. The all-pairs solves also
         * ask k²W to be finite, so on three or four nodes they accept 2^55 - 1. The cycle
         * solves scale W further, as their pages say.
         */
        Overflow = 4,
        /**
         * The all-pairs matrices of n × n entries do not fit in memory.
         */
        TooLarge = 5,
        /**
         * Rounding on `double` gave Bellman-Ford or an all-pairs solve a result that fails
         * its check. That cannot happen on `int64_t`.
         */
        Rounding = 6,
        /**
         * The contraction hierarchy would need more than 2^32 - 1 arcs.
         */
        TooManyArcs = 7,
        /**
         * A query's source or target is not below the hierarchy's node count.
         */
        UnknownNode = 8,
        /**
         * The target of A*, bidirectional Dijkstra or Yen's algorithm is not below the
         * node count.
         */
        UnknownTarget = 9,
        /**
         * The A* heuristic does not have one value per node.
         */
        HeuristicCount = 10,
        /**
         * An A* heuristic value is negative or above 2^62 - 1.
         */
        HeuristicOutOfRange = 11,
        /**
         * The A* heuristic is not consistent: on some edge of finite weight w from u to
         * v, either way on a `Graph`, `h[u] > w + h[v]`.
         */
        InconsistentHeuristic = 12,
        /**
         * The time span of a ratio cycle solve does not have one time per edge.
         */
        TimeCount = 13,
        /**
         * A ratio cycle solve was given a negative time.
         */
        NegativeTime = 14,
        /**
         * A cycle of edges of finite weight takes zero total time, so it has no ratio.
         */
        ZeroTimeCycle = 15,
        /**
         * Campion panicked, which is a bug. A workspace's results have no meaning until
         * its next solve.
         */
        Panic = 16,
    };

    PathError(): value(Value::WeightCount) {}

    // Implicit conversions between enum and ::Value
    constexpr PathError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::path_search::capi::PathError AsFFI() const;
    inline static campion::path_search::PathError FromFFI(campion::path_search::capi::PathError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_path_search_PathError_D_HPP
