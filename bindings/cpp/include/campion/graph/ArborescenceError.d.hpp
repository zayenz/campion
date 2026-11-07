#ifndef CAMPION_graph_ArborescenceError_D_HPP
#define CAMPION_graph_ArborescenceError_D_HPP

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
    enum ArborescenceError {
      ArborescenceError_WeightCount = 0,
      ArborescenceError_InvalidWeight = 1,
      ArborescenceError_UnknownRoot = 2,
      ArborescenceError_Overflow = 3,
      ArborescenceError_Panic = 4,
    };

    typedef struct ArborescenceError_option {union { ArborescenceError ok; }; bool is_ok; } ArborescenceError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `minimum_arborescence` returned no outcome. The checks run in this order.
 */
class ArborescenceError {
public:
    enum Value {
        /**
         * The weight span does not have one weight per edge.
         */
        WeightCount = 0,
        /**
         * A weight is NaN or negative infinity, on any edge.
         */
        InvalidWeight = 1,
        /**
         * The root is not below the node count, which is every root of a digraph
         * with no nodes.
         */
        UnknownRoot = 2,
        /**
         * An arc is usable when its weight is finite, it is no self-loop and it does
         * not enter the root. With n the node count, k 16n rounded up to a power of
         * two, and W the largest magnitude of a usable arc's weight, kW is not
         * finite. So the largest `int64_t` magnitude accepted is 2^58 - 1 on two
         * nodes and 2^57 - 1 on three or four, and `INT64_MIN` and `-INT64_MAX` are
         * refused on a usable arc, even when the arborescence would fit. Unusable
         * arcs are exempt, so their weights need only be valid.
         */
        Overflow = 3,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 4,
    };

    ArborescenceError(): value(Value::WeightCount) {}

    // Implicit conversions between enum and ::Value
    constexpr ArborescenceError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::ArborescenceError AsFFI() const;
    inline static campion::graph::ArborescenceError FromFFI(campion::graph::capi::ArborescenceError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_ArborescenceError_D_HPP
