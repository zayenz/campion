#ifndef CAMPION_graph_GraphError_D_HPP
#define CAMPION_graph_GraphError_D_HPP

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
    enum GraphError {
      GraphError_UnknownNode = 0,
      GraphError_EndpointCounts = 1,
      GraphError_TooManyEdges = 2,
      GraphError_Panic = 3,
    };

    typedef struct GraphError_option {union { GraphError ok; }; bool is_ok; } GraphError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `Graph::create` or `Digraph::create` refused its input.
 */
class GraphError {
public:
    enum Value {
        /**
         * An end of an edge is not below the node count.
         */
        UnknownNode = 0,
        /**
         * `sources` and `targets` have different lengths.
         */
        EndpointCounts = 1,
        /**
         * There are more than 2^31 - 1 edges.
         */
        TooManyEdges = 2,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 3,
    };

    GraphError(): value(Value::UnknownNode) {}

    // Implicit conversions between enum and ::Value
    constexpr GraphError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::GraphError AsFFI() const;
    inline static campion::graph::GraphError FromFFI(campion::graph::capi::GraphError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_GraphError_D_HPP
