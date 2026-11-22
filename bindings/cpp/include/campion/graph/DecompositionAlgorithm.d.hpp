#ifndef CAMPION_graph_DecompositionAlgorithm_D_HPP
#define CAMPION_graph_DecompositionAlgorithm_D_HPP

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
    enum DecompositionAlgorithm {
      DecompositionAlgorithm_MinFill = 0,
      DecompositionAlgorithm_MinDegree = 1,
    };

    typedef struct DecompositionAlgorithm_option {union { DecompositionAlgorithm ok; }; bool is_ok; } DecompositionAlgorithm_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A greedy elimination heuristic for a tree decomposition.
 */
class DecompositionAlgorithm {
public:
    enum Value {
        /**
         * Eliminates next the node that adds the fewest fill edges.
         */
        MinFill = 0,
        /**
         * Eliminates next the node with the fewest remaining neighbours.
         */
        MinDegree = 1,
    };

    DecompositionAlgorithm(): value(Value::MinFill) {}

    // Implicit conversions between enum and ::Value
    constexpr DecompositionAlgorithm(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::DecompositionAlgorithm AsFFI() const;
    inline static campion::graph::DecompositionAlgorithm FromFFI(campion::graph::capi::DecompositionAlgorithm c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_DecompositionAlgorithm_D_HPP
