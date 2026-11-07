#ifndef CAMPION_graph_Graph_HPP
#define CAMPION_graph_Graph_HPP

#include "Graph.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "GraphError.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    typedef struct campion_graph_Graph_create_result {union {campion::graph::capi::Graph* ok; campion::graph::capi::GraphError err;}; bool is_ok;} campion_graph_Graph_create_result;
    campion_graph_Graph_create_result campion_graph_Graph_create(uint32_t node_count, campion::diplomat::capi::DiplomatU32View sources, campion::diplomat::capi::DiplomatU32View targets);

    uint32_t campion_graph_Graph_node_count(const campion::graph::capi::Graph* self);

    uint32_t campion_graph_Graph_edge_count(const campion::graph::capi::Graph* self);

    void campion_graph_Graph_destroy(Graph* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::graph::Graph>, campion::graph::GraphError> campion::graph::Graph::create(uint32_t node_count, campion::diplomat::span<const uint32_t> sources, campion::diplomat::span<const uint32_t> targets) {
    auto result = campion::graph::capi::campion_graph_Graph_create(node_count,
        {sources.data(), sources.size()},
        {targets.data(), targets.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Graph>, campion::graph::GraphError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Graph>>(std::unique_ptr<campion::graph::Graph>(campion::graph::Graph::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Graph>, campion::graph::GraphError>(campion::diplomat::Err<campion::graph::GraphError>(campion::graph::GraphError::FromFFI(result.err)));
}

inline uint32_t campion::graph::Graph::node_count() const {
    auto result = campion::graph::capi::campion_graph_Graph_node_count(this->AsFFI());
    return result;
}

inline uint32_t campion::graph::Graph::edge_count() const {
    auto result = campion::graph::capi::campion_graph_Graph_edge_count(this->AsFFI());
    return result;
}

inline const campion::graph::capi::Graph* campion::graph::Graph::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Graph*>(this);
}

inline campion::graph::capi::Graph* campion::graph::Graph::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Graph*>(this);
}

inline const campion::graph::Graph* campion::graph::Graph::FromFFI(const campion::graph::capi::Graph* ptr) {
    return reinterpret_cast<const campion::graph::Graph*>(ptr);
}

inline campion::graph::Graph* campion::graph::Graph::FromFFI(campion::graph::capi::Graph* ptr) {
    return reinterpret_cast<campion::graph::Graph*>(ptr);
}

inline void campion::graph::Graph::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Graph_destroy(reinterpret_cast<campion::graph::capi::Graph*>(ptr));
}


#endif // CAMPION_graph_Graph_HPP
