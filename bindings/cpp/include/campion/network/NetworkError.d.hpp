#ifndef CAMPION_network_NetworkError_D_HPP
#define CAMPION_network_NetworkError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::network {
namespace capi {
    enum NetworkError {
      NetworkError_WeightCount = 0,
      NetworkError_InvalidWeight = 1,
      NetworkError_Overflow = 2,
      NetworkError_NoNodes = 3,
      NetworkError_Disconnected = 4,
      NetworkError_InvalidOption = 5,
      NetworkError_PathCountOverflow = 6,
      NetworkError_NotFinite = 7,
      NetworkError_NotConverged = 8,
      NetworkError_NotUnique = 9,
      NetworkError_OutOfRange = 10,
      NetworkError_Panic = 11,
    };

    typedef struct NetworkError_option {union { NetworkError ok; }; bool is_ok; } NetworkError_option;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * Why a network solve returned no result.
 */
class NetworkError {
public:
    enum Value {
        /**
         * The weight span does not hold one weight per edge.
         */
        WeightCount = 0,
        /**
         * A distance weight is zero, negative or `campion::graph::INF`, or a modularity
         * weight is negative.
         */
        InvalidWeight = 1,
        /**
         * The distance weights are so large that a distance could overflow, or the
         * modularity weights and the resolution so large that a scaled gain could
         * overflow 128 bits.
         */
        Overflow = 2,
        /**
         * The graph has no node, and the measure needs one.
         */
        NoNodes = 3,
        /**
         * A `Graph` is not connected, or a `Digraph` not strongly connected.
         */
        Disconnected = 4,
        /**
         * An option is outside its range: a PageRank alpha not strictly between 0 and
         * 1, a negative Katz alpha, an infinite Katz alpha or beta, a negative or NaN
         * tolerance, a personalisation without one non-negative finite weight per node
         * summing to one within 1e-9, or a resolution that is negative or has
         * denominator 0.
         */
        InvalidOption = 5,
        /**
         * Exact betweenness counted more than 2^128 - 1 shortest paths.
         */
        PathCountOverflow = 6,
        /**
         * Float betweenness reached a path count or a value that is not finite.
         */
        NotFinite = 7,
        /**
         * Katz or HITS still had a residual above the tolerance at the iteration limit.
         */
        NotConverged = 8,
        /**
         * The HITS scores are not unique: the graph has nodes but no edge, or the
         * largest eigenvalue of AᵀA is not simple, as on a connected bipartite graph.
         */
        NotUnique = 9,
        /**
         * A part of an exact ratio does not fit an `int64_t`.
         */
        OutOfRange = 10,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 11,
    };

    NetworkError(): value(Value::WeightCount) {}

    // Implicit conversions between enum and ::Value
    constexpr NetworkError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::network::capi::NetworkError AsFFI() const;
    inline static campion::network::NetworkError FromFFI(campion::network::capi::NetworkError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_network_NetworkError_D_HPP
