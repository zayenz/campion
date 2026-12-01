#ifndef CAMPION_graph_CirculationError_D_HPP
#define CAMPION_graph_CirculationError_D_HPP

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
    enum CirculationError {
      CirculationError_SupplyCount = 0,
      CirculationError_BoundCount = 1,
      CirculationError_TooLarge = 2,
      CirculationError_InvalidBounds = 3,
      CirculationError_Overflow = 4,
      CirculationError_Unbalanced = 5,
      CirculationError_Panic = 6,
    };

    typedef struct CirculationError_option {union { CirculationError ok; }; bool is_ok; } CirculationError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `feasible_circulation` returned no outcome. The checks run in this order.
 */
class CirculationError {
public:
    enum Value {
        /**
         * The supply span does not have one supply per node.
         */
        SupplyCount = 0,
        /**
         * The capacity span or the lower bound span does not have one value per edge.
         */
        BoundCount = 1,
        /**
         * The graph has 2^32 - 2 nodes or more, or its edges and nodes together number
         * more than 2^31 - 1, so the super source, the super sink and an arc per node
         * do not fit.
         */
        TooLarge = 2,
        /**
         * A lower bound is negative, `INF` or above its capacity.
         */
        InvalidBounds = 3,
        /**
         * With T the magnitudes of the supplies, plus twice the lower bounds, plus the
         * finite capacities, 4T is not below `INF`.
         */
        Overflow = 4,
        /**
         * The supplies do not sum to zero.
         */
        Unbalanced = 5,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 6,
    };

    CirculationError(): value(Value::SupplyCount) {}

    // Implicit conversions between enum and ::Value
    constexpr CirculationError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::CirculationError AsFFI() const;
    inline static campion::graph::CirculationError FromFFI(campion::graph::capi::CirculationError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_CirculationError_D_HPP
