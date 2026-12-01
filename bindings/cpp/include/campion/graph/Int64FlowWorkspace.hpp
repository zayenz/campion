#ifndef CAMPION_graph_Int64FlowWorkspace_HPP
#define CAMPION_graph_Int64FlowWorkspace_HPP

#include "Int64FlowWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Digraph.hpp"
#include "FlowAlgorithm.hpp"
#include "FlowError.hpp"
#include "FlowStatus.hpp"
#include "Graph.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::Int64FlowWorkspace* campion_graph_Int64FlowWorkspace_create(void);

    typedef struct campion_graph_Int64FlowWorkspace_maximum_flow_directed_result {union {campion::graph::capi::FlowStatus ok; campion::graph::capi::FlowError err;}; bool is_ok;} campion_graph_Int64FlowWorkspace_maximum_flow_directed_result;
    campion_graph_Int64FlowWorkspace_maximum_flow_directed_result campion_graph_Int64FlowWorkspace_maximum_flow_directed(campion::graph::capi::Int64FlowWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View capacities, uint32_t source, uint32_t sink);

    typedef struct campion_graph_Int64FlowWorkspace_maximum_flow_undirected_result {union {campion::graph::capi::FlowStatus ok; campion::graph::capi::FlowError err;}; bool is_ok;} campion_graph_Int64FlowWorkspace_maximum_flow_undirected_result;
    campion_graph_Int64FlowWorkspace_maximum_flow_undirected_result campion_graph_Int64FlowWorkspace_maximum_flow_undirected(campion::graph::capi::Int64FlowWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View capacities, uint32_t source, uint32_t sink);

    typedef struct campion_graph_Int64FlowWorkspace_maximum_flow_directed_with_result {union {campion::graph::capi::FlowStatus ok; campion::graph::capi::FlowError err;}; bool is_ok;} campion_graph_Int64FlowWorkspace_maximum_flow_directed_with_result;
    campion_graph_Int64FlowWorkspace_maximum_flow_directed_with_result campion_graph_Int64FlowWorkspace_maximum_flow_directed_with(campion::graph::capi::Int64FlowWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View capacities, uint32_t source, uint32_t sink, campion::graph::capi::FlowAlgorithm algorithm);

    typedef struct campion_graph_Int64FlowWorkspace_maximum_flow_undirected_with_result {union {campion::graph::capi::FlowStatus ok; campion::graph::capi::FlowError err;}; bool is_ok;} campion_graph_Int64FlowWorkspace_maximum_flow_undirected_with_result;
    campion_graph_Int64FlowWorkspace_maximum_flow_undirected_with_result campion_graph_Int64FlowWorkspace_maximum_flow_undirected_with(campion::graph::capi::Int64FlowWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View capacities, uint32_t source, uint32_t sink, campion::graph::capi::FlowAlgorithm algorithm);

    campion::diplomat::capi::DiplomatI64View campion_graph_Int64FlowWorkspace_flows(const campion::graph::capi::Int64FlowWorkspace* self);

    int64_t campion_graph_Int64FlowWorkspace_value(const campion::graph::capi::Int64FlowWorkspace* self);

    campion::diplomat::capi::DiplomatBoolView campion_graph_Int64FlowWorkspace_closest_to_source(const campion::graph::capi::Int64FlowWorkspace* self);

    campion::diplomat::capi::DiplomatBoolView campion_graph_Int64FlowWorkspace_closest_to_sink(const campion::graph::capi::Int64FlowWorkspace* self);

    bool campion_graph_Int64FlowWorkspace_is_cut_unique(const campion::graph::capi::Int64FlowWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Int64FlowWorkspace_infinite_path(const campion::graph::capi::Int64FlowWorkspace* self);

    uint32_t campion_graph_Int64FlowWorkspace_phases(const campion::graph::capi::Int64FlowWorkspace* self);

    void campion_graph_Int64FlowWorkspace_destroy(Int64FlowWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::graph::Int64FlowWorkspace> campion::graph::Int64FlowWorkspace::create() {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_create();
    return std::unique_ptr<campion::graph::Int64FlowWorkspace>(campion::graph::Int64FlowWorkspace::FromFFI(result));
}

inline campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError> campion::graph::Int64FlowWorkspace::maximum_flow(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> capacities, uint32_t source, uint32_t sink) {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_maximum_flow_directed(this->AsFFI(),
        graph.AsFFI(),
        {capacities.data(), capacities.size()},
        source,
        sink);
    return result.is_ok ? campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError>(campion::diplomat::Ok<campion::graph::FlowStatus>(campion::graph::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError>(campion::diplomat::Err<campion::graph::FlowError>(campion::graph::FlowError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError> campion::graph::Int64FlowWorkspace::maximum_flow(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> capacities, uint32_t source, uint32_t sink) {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_maximum_flow_undirected(this->AsFFI(),
        graph.AsFFI(),
        {capacities.data(), capacities.size()},
        source,
        sink);
    return result.is_ok ? campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError>(campion::diplomat::Ok<campion::graph::FlowStatus>(campion::graph::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError>(campion::diplomat::Err<campion::graph::FlowError>(campion::graph::FlowError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError> campion::graph::Int64FlowWorkspace::maximum_flow(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> capacities, uint32_t source, uint32_t sink, campion::graph::FlowAlgorithm algorithm) {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_maximum_flow_directed_with(this->AsFFI(),
        graph.AsFFI(),
        {capacities.data(), capacities.size()},
        source,
        sink,
        algorithm.AsFFI());
    return result.is_ok ? campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError>(campion::diplomat::Ok<campion::graph::FlowStatus>(campion::graph::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError>(campion::diplomat::Err<campion::graph::FlowError>(campion::graph::FlowError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError> campion::graph::Int64FlowWorkspace::maximum_flow(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> capacities, uint32_t source, uint32_t sink, campion::graph::FlowAlgorithm algorithm) {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_maximum_flow_undirected_with(this->AsFFI(),
        graph.AsFFI(),
        {capacities.data(), capacities.size()},
        source,
        sink,
        algorithm.AsFFI());
    return result.is_ok ? campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError>(campion::diplomat::Ok<campion::graph::FlowStatus>(campion::graph::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError>(campion::diplomat::Err<campion::graph::FlowError>(campion::graph::FlowError::FromFFI(result.err)));
}

inline campion::diplomat::span<const int64_t> campion::graph::Int64FlowWorkspace::flows() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_flows(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::graph::Int64FlowWorkspace::value() const {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_value(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const bool> campion::graph::Int64FlowWorkspace::closest_to_source() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_closest_to_source(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline campion::diplomat::span<const bool> campion::graph::Int64FlowWorkspace::closest_to_sink() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_closest_to_sink(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline bool campion::graph::Int64FlowWorkspace::is_cut_unique() const {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_is_cut_unique(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Int64FlowWorkspace::infinite_path() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_infinite_path(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint32_t campion::graph::Int64FlowWorkspace::phases() const {
    auto result = campion::graph::capi::campion_graph_Int64FlowWorkspace_phases(this->AsFFI());
    return result;
}

inline const campion::graph::capi::Int64FlowWorkspace* campion::graph::Int64FlowWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Int64FlowWorkspace*>(this);
}

inline campion::graph::capi::Int64FlowWorkspace* campion::graph::Int64FlowWorkspace::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Int64FlowWorkspace*>(this);
}

inline const campion::graph::Int64FlowWorkspace* campion::graph::Int64FlowWorkspace::FromFFI(const campion::graph::capi::Int64FlowWorkspace* ptr) {
    return reinterpret_cast<const campion::graph::Int64FlowWorkspace*>(ptr);
}

inline campion::graph::Int64FlowWorkspace* campion::graph::Int64FlowWorkspace::FromFFI(campion::graph::capi::Int64FlowWorkspace* ptr) {
    return reinterpret_cast<campion::graph::Int64FlowWorkspace*>(ptr);
}

inline void campion::graph::Int64FlowWorkspace::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Int64FlowWorkspace_destroy(reinterpret_cast<campion::graph::capi::Int64FlowWorkspace*>(ptr));
}


#endif // CAMPION_graph_Int64FlowWorkspace_HPP
