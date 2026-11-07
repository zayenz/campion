#ifndef CAMPION_graph_Float64WeightedMatchingWorkspace_HPP
#define CAMPION_graph_Float64WeightedMatchingWorkspace_HPP

#include "Float64WeightedMatchingWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Float64Duals.hpp"
#include "Graph.hpp"
#include "WeightError.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::Float64WeightedMatchingWorkspace* campion_graph_Float64WeightedMatchingWorkspace_create(void);

    typedef struct campion_graph_Float64WeightedMatchingWorkspace_maximum_weight_matching_result {union { campion::graph::capi::WeightError err;}; bool is_ok;} campion_graph_Float64WeightedMatchingWorkspace_maximum_weight_matching_result;
    campion_graph_Float64WeightedMatchingWorkspace_maximum_weight_matching_result campion_graph_Float64WeightedMatchingWorkspace_maximum_weight_matching(campion::graph::capi::Float64WeightedMatchingWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_Float64WeightedMatchingWorkspace_maximum_cardinality_matching_result {union { campion::graph::capi::WeightError err;}; bool is_ok;} campion_graph_Float64WeightedMatchingWorkspace_maximum_cardinality_matching_result;
    campion_graph_Float64WeightedMatchingWorkspace_maximum_cardinality_matching_result campion_graph_Float64WeightedMatchingWorkspace_maximum_cardinality_matching(campion::graph::capi::Float64WeightedMatchingWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    campion::diplomat::capi::DiplomatI64View campion_graph_Float64WeightedMatchingWorkspace_mates(const campion::graph::capi::Float64WeightedMatchingWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64WeightedMatchingWorkspace_edges(const campion::graph::capi::Float64WeightedMatchingWorkspace* self);

    double campion_graph_Float64WeightedMatchingWorkspace_weight(const campion::graph::capi::Float64WeightedMatchingWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64WeightedMatchingWorkspace_barrier(const campion::graph::capi::Float64WeightedMatchingWorkspace* self);

    campion::graph::capi::Float64Duals* campion_graph_Float64WeightedMatchingWorkspace_duals(const campion::graph::capi::Float64WeightedMatchingWorkspace* self);

    uint64_t campion_graph_Float64WeightedMatchingWorkspace_stages(const campion::graph::capi::Float64WeightedMatchingWorkspace* self);

    uint64_t campion_graph_Float64WeightedMatchingWorkspace_blossoms(const campion::graph::capi::Float64WeightedMatchingWorkspace* self);

    void campion_graph_Float64WeightedMatchingWorkspace_destroy(Float64WeightedMatchingWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::graph::Float64WeightedMatchingWorkspace> campion::graph::Float64WeightedMatchingWorkspace::create() {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_create();
    return std::unique_ptr<campion::graph::Float64WeightedMatchingWorkspace>(campion::graph::Float64WeightedMatchingWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::monostate, campion::graph::WeightError> campion::graph::Float64WeightedMatchingWorkspace::maximum_weight_matching(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_maximum_weight_matching(this->AsFFI(),
        graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::graph::WeightError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::graph::WeightError>(campion::diplomat::Err<campion::graph::WeightError>(campion::graph::WeightError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::graph::WeightError> campion::graph::Float64WeightedMatchingWorkspace::maximum_cardinality_matching(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_maximum_cardinality_matching(this->AsFFI(),
        graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::graph::WeightError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::graph::WeightError>(campion::diplomat::Err<campion::graph::WeightError>(campion::graph::WeightError::FromFFI(result.err)));
}

inline campion::diplomat::span<const int64_t> campion::graph::Float64WeightedMatchingWorkspace::mates() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_mates(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64WeightedMatchingWorkspace::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline double campion::graph::Float64WeightedMatchingWorkspace::weight() const {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_weight(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64WeightedMatchingWorkspace::barrier() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_barrier(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline std::unique_ptr<campion::graph::Float64Duals> campion::graph::Float64WeightedMatchingWorkspace::duals() const {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_duals(this->AsFFI());
    return std::unique_ptr<campion::graph::Float64Duals>(campion::graph::Float64Duals::FromFFI(result));
}

inline uint64_t campion::graph::Float64WeightedMatchingWorkspace::stages() const {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_stages(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::Float64WeightedMatchingWorkspace::blossoms() const {
    auto result = campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_blossoms(this->AsFFI());
    return result;
}

inline const campion::graph::capi::Float64WeightedMatchingWorkspace* campion::graph::Float64WeightedMatchingWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64WeightedMatchingWorkspace*>(this);
}

inline campion::graph::capi::Float64WeightedMatchingWorkspace* campion::graph::Float64WeightedMatchingWorkspace::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64WeightedMatchingWorkspace*>(this);
}

inline const campion::graph::Float64WeightedMatchingWorkspace* campion::graph::Float64WeightedMatchingWorkspace::FromFFI(const campion::graph::capi::Float64WeightedMatchingWorkspace* ptr) {
    return reinterpret_cast<const campion::graph::Float64WeightedMatchingWorkspace*>(ptr);
}

inline campion::graph::Float64WeightedMatchingWorkspace* campion::graph::Float64WeightedMatchingWorkspace::FromFFI(campion::graph::capi::Float64WeightedMatchingWorkspace* ptr) {
    return reinterpret_cast<campion::graph::Float64WeightedMatchingWorkspace*>(ptr);
}

inline void campion::graph::Float64WeightedMatchingWorkspace::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64WeightedMatchingWorkspace_destroy(reinterpret_cast<campion::graph::capi::Float64WeightedMatchingWorkspace*>(ptr));
}


#endif // CAMPION_graph_Float64WeightedMatchingWorkspace_HPP
