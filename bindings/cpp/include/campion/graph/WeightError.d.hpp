#ifndef CAMPION_graph_WeightError_D_HPP
#define CAMPION_graph_WeightError_D_HPP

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
    enum WeightError {
      WeightError_WeightCount = 0,
      WeightError_InvalidWeight = 1,
      WeightError_Overflow = 2,
      WeightError_TooManyNodes = 3,
      WeightError_Panic = 4,
    };

    typedef struct WeightError_option {union { WeightError ok; }; bool is_ok; } WeightError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why a weighted matching refused its input. A workspace keeps its previous
 * result, except after `Panic`.
 */
class WeightError {
public:
    enum Value {
        /**
         * The weight span does not have one weight per edge.
         */
        WeightCount = 0,
        /**
         * A weight is NaN or negative infinity, even on a self-loop.
         */
        InvalidWeight = 1,
        /**
         * With n the node count, k 16n rounded up to a power of two, and W the
         * largest magnitude of a finite weight on an edge that is not a self-loop, kW
         * is not finite. So the largest `int64_t` magnitude accepted is 2^58 - 1 on
         * two nodes and 2^57 - 1 on three or four, and `INT64_MIN` and `-INT64_MAX`
         * are refused. `minimum_weight_perfect_matching` applies this before it looks
         * for a perfect matching.
         */
        Overflow = 2,
        /**
         * The graph has 2^31 nodes or more, because a blossom needs an id that fits in
         * a `uint32_t`. Rust panics on such a graph, so the bridge refuses it first.
         */
        TooManyNodes = 3,
        /**
         * Campion panicked, which is a bug. A workspace's results have no meaning
         * until its next solve.
         */
        Panic = 4,
    };

    WeightError(): value(Value::WeightCount) {}

    // Implicit conversions between enum and ::Value
    constexpr WeightError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::WeightError AsFFI() const;
    inline static campion::graph::WeightError FromFFI(campion::graph::capi::WeightError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_WeightError_D_HPP
