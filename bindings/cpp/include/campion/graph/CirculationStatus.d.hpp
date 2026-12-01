#ifndef CAMPION_graph_CirculationStatus_D_HPP
#define CAMPION_graph_CirculationStatus_D_HPP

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
    enum CirculationStatus {
      CirculationStatus_Feasible = 0,
      CirculationStatus_Infeasible = 1,
    };

    typedef struct CirculationStatus_option {union { CirculationStatus ok; }; bool is_ok; } CirculationStatus_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * What `feasible_circulation` found.
 */
class CirculationStatus {
public:
    enum Value {
        /**
         * A flow that meets every bound and every supply.
         */
        Feasible = 0,
        /**
         * A barrier, a set of nodes that proves that no such flow exists.
         */
        Infeasible = 1,
    };

    CirculationStatus(): value(Value::Feasible) {}

    // Implicit conversions between enum and ::Value
    constexpr CirculationStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::CirculationStatus AsFFI() const;
    inline static campion::graph::CirculationStatus FromFFI(campion::graph::capi::CirculationStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_CirculationStatus_D_HPP
