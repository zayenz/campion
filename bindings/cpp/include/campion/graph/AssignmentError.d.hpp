#ifndef CAMPION_graph_AssignmentError_D_HPP
#define CAMPION_graph_AssignmentError_D_HPP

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
    enum AssignmentError {
      AssignmentError_CostCount = 0,
      AssignmentError_InvalidCost = 1,
      AssignmentError_FlagCount = 2,
      AssignmentError_EdgeInsideSide = 3,
      AssignmentError_Overflow = 4,
      AssignmentError_Panic = 5,
    };

    typedef struct AssignmentError_option {union { AssignmentError ok; }; bool is_ok; } AssignmentError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `minimum_assignment` returned no outcome. The sides are checked before the
 * costs.
 */
class AssignmentError {
public:
    enum Value {
        /**
         * The cost span does not have one cost per edge.
         */
        CostCount = 0,
        /**
         * A cost is NaN or negative infinity, even on a self-loop.
         */
        InvalidCost = 1,
        /**
         * `is_right` does not have one flag per node.
         */
        FlagCount = 2,
        /**
         * An edge other than a self-loop has both ends on one side, even if its cost
         * is infinite.
         */
        EdgeInsideSide = 3,
        /**
         * With r the node count of the smaller side, k 16r rounded up to a power of
         * two, and M the largest magnitude of a finite cost on an edge that is not a
         * self-loop, kM is not finite. So the largest `int64_t` magnitude accepted is
         * 2^59 - 1 when r is 0 or 1, 2^58 - 1 when it is 2 and 2^57 - 1 when it is 3
         * or 4, and `INT64_MIN` and `-INT64_MAX` are refused, even when the optimum
         * would fit.
         */
        Overflow = 4,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 5,
    };

    AssignmentError(): value(Value::CostCount) {}

    // Implicit conversions between enum and ::Value
    constexpr AssignmentError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::AssignmentError AsFFI() const;
    inline static campion::graph::AssignmentError FromFFI(campion::graph::capi::AssignmentError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_AssignmentError_D_HPP
