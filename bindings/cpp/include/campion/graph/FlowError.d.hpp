#ifndef CAMPION_graph_FlowError_D_HPP
#define CAMPION_graph_FlowError_D_HPP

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
    enum FlowError {
      FlowError_CapacityCount = 0,
      FlowError_InvalidCapacity = 1,
      FlowError_UnknownNode = 2,
      FlowError_SameTerminals = 3,
      FlowError_Overflow = 4,
      FlowError_Panic = 5,
    };

    typedef struct FlowError_option {union { FlowError ok; }; bool is_ok; } FlowError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `maximum_flow` refused its network. The workspace keeps its previous
 * result, except after `Panic`.
 */
class FlowError {
public:
    enum Value {
        /**
         * The capacity span does not have one capacity per edge.
         */
        CapacityCount = 0,
        /**
         * A capacity is NaN, negative infinity or negative, even on a self-loop.
         */
        InvalidCapacity = 1,
        /**
         * A terminal is not below the node count.
         */
        UnknownNode = 2,
        /**
         * The source and the sink are one node.
         */
        SameTerminals = 3,
        /**
         * With T the total of the finite capacities of edges that are not
         * self-loops, 4T is not finite. So the largest `int64_t` total accepted is
         * 2^61 - 1, even when the flow would be smaller.
         */
        Overflow = 4,
        /**
         * Campion panicked, which is a bug. The workspace's results have no
         * meaning until its next solve.
         */
        Panic = 5,
    };

    FlowError(): value(Value::CapacityCount) {}

    // Implicit conversions between enum and ::Value
    constexpr FlowError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::FlowError AsFFI() const;
    inline static campion::graph::FlowError FromFFI(campion::graph::capi::FlowError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_FlowError_D_HPP
