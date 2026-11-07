#ifndef CAMPION_graph_FlowStatus_D_HPP
#define CAMPION_graph_FlowStatus_D_HPP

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
    enum FlowStatus {
      FlowStatus_Optimal = 0,
      FlowStatus_Infeasible = 1,
    };

    typedef struct FlowStatus_option {union { FlowStatus ok; }; bool is_ok; } FlowStatus_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * How a solve of a flow workspace ended.
 */
class FlowStatus {
public:
    enum Value {
        /**
         * The workspace holds a maximum flow and its two closest minimum cuts,
         * which on `double` round as the workspace says.
         */
        Optimal = 0,
        /**
         * Every s-t cut crosses an infinite edge, and the workspace holds a path
         * of infinite arcs.
         */
        Infeasible = 1,
    };

    FlowStatus(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr FlowStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::FlowStatus AsFFI() const;
    inline static campion::graph::FlowStatus FromFFI(campion::graph::capi::FlowStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_FlowStatus_D_HPP
