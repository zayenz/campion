#ifndef CAMPION_graph_FlowAlgorithm_D_HPP
#define CAMPION_graph_FlowAlgorithm_D_HPP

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
    enum FlowAlgorithm {
      FlowAlgorithm_Dinic = 0,
      FlowAlgorithm_PushRelabel = 1,
      FlowAlgorithm_PushRelabelFifo = 2,
    };

    typedef struct FlowAlgorithm_option {union { FlowAlgorithm ok; }; bool is_ok; } FlowAlgorithm_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The algorithm that a flow workspace's `maximum_flow` runs. All three find the
 * same value, cuts and `is_cut_unique` on `int64_t`, though the flows may differ.
 */
class FlowAlgorithm {
public:
    enum Value {
        /**
         * Dinic's blocking flows, which the overloads without an algorithm run.
         */
        Dinic = 0,
        /**
         * Push-relabel that takes the node with the highest label first.
         */
        PushRelabel = 1,
        /**
         * Push-relabel that takes nodes first in, first out.
         */
        PushRelabelFifo = 2,
    };

    FlowAlgorithm(): value(Value::Dinic) {}

    // Implicit conversions between enum and ::Value
    constexpr FlowAlgorithm(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::FlowAlgorithm AsFFI() const;
    inline static campion::graph::FlowAlgorithm FromFFI(campion::graph::capi::FlowAlgorithm c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_FlowAlgorithm_D_HPP
