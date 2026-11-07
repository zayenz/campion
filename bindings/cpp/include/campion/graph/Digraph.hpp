#ifndef CAMPION_graph_Digraph_HPP
#define CAMPION_graph_Digraph_HPP

#include "Digraph.d.hpp"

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

    typedef struct campion_graph_Digraph_create_result {union {campion::graph::capi::Digraph* ok; campion::graph::capi::GraphError err;}; bool is_ok;} campion_graph_Digraph_create_result;
    campion_graph_Digraph_create_result campion_graph_Digraph_create(uint32_t node_count, campion::diplomat::capi::DiplomatU32View sources, campion::diplomat::capi::DiplomatU32View targets);

    uint32_t campion_graph_Digraph_node_count(const campion::graph::capi::Digraph* self);

    uint32_t campion_graph_Digraph_edge_count(const campion::graph::capi::Digraph* self);

    void campion_graph_Digraph_destroy(Digraph* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::graph::Digraph>, campion::graph::GraphError> campion::graph::Digraph::create(uint32_t node_count, campion::diplomat::span<const uint32_t> sources, campion::diplomat::span<const uint32_t> targets) {
    auto result = campion::graph::capi::campion_graph_Digraph_create(node_count,
        {sources.data(), sources.size()},
        {targets.data(), targets.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Digraph>, campion::graph::GraphError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Digraph>>(std::unique_ptr<campion::graph::Digraph>(campion::graph::Digraph::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Digraph>, campion::graph::GraphError>(campion::diplomat::Err<campion::graph::GraphError>(campion::graph::GraphError::FromFFI(result.err)));
}

inline uint32_t campion::graph::Digraph::node_count() const {
    auto result = campion::graph::capi::campion_graph_Digraph_node_count(this->AsFFI());
    return result;
}

inline uint32_t campion::graph::Digraph::edge_count() const {
    auto result = campion::graph::capi::campion_graph_Digraph_edge_count(this->AsFFI());
    return result;
}

inline const campion::graph::capi::Digraph* campion::graph::Digraph::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Digraph*>(this);
}

inline campion::graph::capi::Digraph* campion::graph::Digraph::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Digraph*>(this);
}

inline const campion::graph::Digraph* campion::graph::Digraph::FromFFI(const campion::graph::capi::Digraph* ptr) {
    return reinterpret_cast<const campion::graph::Digraph*>(ptr);
}

inline campion::graph::Digraph* campion::graph::Digraph::FromFFI(campion::graph::capi::Digraph* ptr) {
    return reinterpret_cast<campion::graph::Digraph*>(ptr);
}

inline void campion::graph::Digraph::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Digraph_destroy(reinterpret_cast<campion::graph::capi::Digraph*>(ptr));
}


#endif // CAMPION_graph_Digraph_HPP
