#ifndef CAMPION_graph_EdgeColouringError_D_HPP
#define CAMPION_graph_EdgeColouringError_D_HPP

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
    enum EdgeColouringError {
      EdgeColouringError_ParallelEdges = 0,
      EdgeColouringError_Panic = 1,
    };

    typedef struct EdgeColouringError_option {union { EdgeColouringError ok; }; bool is_ok; } EdgeColouringError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `colour_edges` returned no colouring.
 */
class EdgeColouringError {
public:
    enum Value {
        /**
         * The graph has two edges that join the same nodes, and it is not bipartite. Such
         * a graph can need more than its maximum degree plus one colours.
         */
        ParallelEdges = 0,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 1,
    };

    EdgeColouringError(): value(Value::ParallelEdges) {}

    // Implicit conversions between enum and ::Value
    constexpr EdgeColouringError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::EdgeColouringError AsFFI() const;
    inline static campion::graph::EdgeColouringError FromFFI(campion::graph::capi::EdgeColouringError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_EdgeColouringError_D_HPP
