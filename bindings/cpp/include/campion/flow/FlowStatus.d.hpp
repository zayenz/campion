#ifndef CAMPION_flow_FlowStatus_D_HPP
#define CAMPION_flow_FlowStatus_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::flow {
namespace capi {
    enum FlowStatus {
      FlowStatus_Optimal = 0,
      FlowStatus_Infeasible = 1,
      FlowStatus_Unbounded = 2,
    };

    typedef struct FlowStatus_option {union { FlowStatus ok; }; bool is_ok; } FlowStatus_option;
} // namespace capi
} // namespace

namespace campion::flow {
/**
 * How a flow solve, a builder or the Chinese postman ended.
 */
class FlowStatus {
public:
    enum Value {
        /**
         * The outcome holds an optimal result.
         */
        Optimal = 0,
        /**
         * No solution exists, and the outcome holds a set of nodes, `inside`, that
         * proves it.
         */
        Infeasible = 1,
        /**
         * The cost has no lower bound, and the outcome holds a feasible flow and a
         * negative cycle of infinite edges. Only `ssp` and `network_simplex` end so.
         */
        Unbounded = 2,
    };

    FlowStatus(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr FlowStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::flow::capi::FlowStatus AsFFI() const;
    inline static campion::flow::FlowStatus FromFFI(campion::flow::capi::FlowStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_flow_FlowStatus_D_HPP
