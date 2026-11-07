#ifndef CAMPION_graph_ArborescenceStatus_D_HPP
#define CAMPION_graph_ArborescenceStatus_D_HPP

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
    enum ArborescenceStatus {
      ArborescenceStatus_Optimal = 0,
      ArborescenceStatus_Infeasible = 1,
    };

    typedef struct ArborescenceStatus_option {union { ArborescenceStatus ok; }; bool is_ok; } ArborescenceStatus_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * How a minimum arborescence ended.
 */
class ArborescenceStatus {
public:
    enum Value {
        /**
         * The outcome holds a minimum arborescence, up to rounding on `double`.
         */
        Optimal = 0,
        /**
         * The root cannot reach some nodes along usable arcs, and the outcome holds
         * every such node.
         */
        Infeasible = 1,
    };

    ArborescenceStatus(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr ArborescenceStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::ArborescenceStatus AsFFI() const;
    inline static campion::graph::ArborescenceStatus FromFFI(campion::graph::capi::ArborescenceStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_ArborescenceStatus_D_HPP
