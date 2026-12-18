#ifndef CAMPION_graph_Float64AssignmentWorkspace_HPP
#define CAMPION_graph_Float64AssignmentWorkspace_HPP

#include "Float64AssignmentWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "AssignmentError.hpp"
#include "AssignmentStatus.hpp"
#include "Graph.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::Float64AssignmentWorkspace* campion_graph_Float64AssignmentWorkspace_create(void);

    typedef struct campion_graph_Float64AssignmentWorkspace_solve_result {union {campion::graph::capi::AssignmentStatus ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_Float64AssignmentWorkspace_solve_result;
    campion_graph_Float64AssignmentWorkspace_solve_result campion_graph_Float64AssignmentWorkspace_solve(campion::graph::capi::Float64AssignmentWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatF64View costs);

    typedef struct campion_graph_Float64AssignmentWorkspace_reoptimise_result {union {campion::graph::capi::AssignmentStatus ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_Float64AssignmentWorkspace_reoptimise_result;
    campion_graph_Float64AssignmentWorkspace_reoptimise_result campion_graph_Float64AssignmentWorkspace_reoptimise(campion::graph::capi::Float64AssignmentWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatF64View costs, campion::diplomat::capi::DiplomatU32View changed);

    typedef struct campion_graph_Float64AssignmentWorkspace_compute_forced_costs_result {union { campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_Float64AssignmentWorkspace_compute_forced_costs_result;
    campion_graph_Float64AssignmentWorkspace_compute_forced_costs_result campion_graph_Float64AssignmentWorkspace_compute_forced_costs(campion::graph::capi::Float64AssignmentWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right, campion::diplomat::capi::DiplomatF64View costs);

    campion::diplomat::capi::DiplomatF64View campion_graph_Float64AssignmentWorkspace_forced_costs(const campion::graph::capi::Float64AssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatBoolView campion_graph_Float64AssignmentWorkspace_completable(const campion::graph::capi::Float64AssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64AssignmentWorkspace_edges(const campion::graph::capi::Float64AssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatF64View campion_graph_Float64AssignmentWorkspace_potentials(const campion::graph::capi::Float64AssignmentWorkspace* self);

    double campion_graph_Float64AssignmentWorkspace_cost(const campion::graph::capi::Float64AssignmentWorkspace* self);

    uint64_t campion_graph_Float64AssignmentWorkspace_scans(const campion::graph::capi::Float64AssignmentWorkspace* self);

    uint64_t campion_graph_Float64AssignmentWorkspace_searches(const campion::graph::capi::Float64AssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64AssignmentWorkspace_violator(const campion::graph::capi::Float64AssignmentWorkspace* self);

    void campion_graph_Float64AssignmentWorkspace_destroy(Float64AssignmentWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::graph::Float64AssignmentWorkspace> campion::graph::Float64AssignmentWorkspace::create() {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_create();
    return std::unique_ptr<campion::graph::Float64AssignmentWorkspace>(campion::graph::Float64AssignmentWorkspace::FromFFI(result));
}

inline campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError> campion::graph::Float64AssignmentWorkspace::solve(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs) {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_solve(this->AsFFI(),
        graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError>(campion::diplomat::Ok<campion::graph::AssignmentStatus>(campion::graph::AssignmentStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError> campion::graph::Float64AssignmentWorkspace::reoptimise(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs, campion::diplomat::span<const uint32_t> changed) {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_reoptimise(this->AsFFI(),
        graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()},
        {changed.data(), changed.size()});
    return result.is_ok ? campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError>(campion::diplomat::Ok<campion::graph::AssignmentStatus>(campion::graph::AssignmentStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::graph::AssignmentError> campion::graph::Float64AssignmentWorkspace::compute_forced_costs(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right, campion::diplomat::span<const double> costs) {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_compute_forced_costs(this->AsFFI(),
        graph.AsFFI(),
        {is_right.data(), is_right.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::graph::AssignmentError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}

inline campion::diplomat::span<const double> campion::graph::Float64AssignmentWorkspace::forced_costs() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_forced_costs(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const bool> campion::graph::Float64AssignmentWorkspace::completable() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_completable(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64AssignmentWorkspace::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::graph::Float64AssignmentWorkspace::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_potentials(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline double campion::graph::Float64AssignmentWorkspace::cost() const {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_cost(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::Float64AssignmentWorkspace::scans() const {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_scans(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::Float64AssignmentWorkspace::searches() const {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_searches(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64AssignmentWorkspace::violator() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentWorkspace_violator(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Float64AssignmentWorkspace* campion::graph::Float64AssignmentWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64AssignmentWorkspace*>(this);
}

inline campion::graph::capi::Float64AssignmentWorkspace* campion::graph::Float64AssignmentWorkspace::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64AssignmentWorkspace*>(this);
}

inline const campion::graph::Float64AssignmentWorkspace* campion::graph::Float64AssignmentWorkspace::FromFFI(const campion::graph::capi::Float64AssignmentWorkspace* ptr) {
    return reinterpret_cast<const campion::graph::Float64AssignmentWorkspace*>(ptr);
}

inline campion::graph::Float64AssignmentWorkspace* campion::graph::Float64AssignmentWorkspace::FromFFI(campion::graph::capi::Float64AssignmentWorkspace* ptr) {
    return reinterpret_cast<campion::graph::Float64AssignmentWorkspace*>(ptr);
}

inline void campion::graph::Float64AssignmentWorkspace::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64AssignmentWorkspace_destroy(reinterpret_cast<campion::graph::capi::Float64AssignmentWorkspace*>(ptr));
}


#endif // CAMPION_graph_Float64AssignmentWorkspace_HPP
