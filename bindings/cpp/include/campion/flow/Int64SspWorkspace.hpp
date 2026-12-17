#ifndef CAMPION_flow_Int64SspWorkspace_HPP
#define CAMPION_flow_Int64SspWorkspace_HPP

#include "Int64SspWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "FlowError.hpp"
#include "FlowStatus.hpp"
#include "../graph/Digraph.hpp"


namespace campion::flow {
namespace capi {
    extern "C" {

    campion::flow::capi::Int64SspWorkspace* campion_flow_Int64SspWorkspace_create(void);

    typedef struct campion_flow_Int64SspWorkspace_solve_result {union {campion::flow::capi::FlowStatus ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_Int64SspWorkspace_solve_result;
    campion_flow_Int64SspWorkspace_solve_result campion_flow_Int64SspWorkspace_solve(campion::flow::capi::Int64SspWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatI64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    typedef struct campion_flow_Int64SspWorkspace_solve_warm_result {union {campion::flow::capi::FlowStatus ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_Int64SspWorkspace_solve_warm_result;
    campion_flow_Int64SspWorkspace_solve_warm_result campion_flow_Int64SspWorkspace_solve_warm(campion::flow::capi::Int64SspWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatI64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    typedef struct campion_flow_Int64SspWorkspace_reoptimise_result {union {campion::flow::capi::FlowStatus ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_Int64SspWorkspace_reoptimise_result;
    campion_flow_Int64SspWorkspace_reoptimise_result campion_flow_Int64SspWorkspace_reoptimise(campion::flow::capi::Int64SspWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatI64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    void campion_flow_Int64SspWorkspace_set_potentials(campion::flow::capi::Int64SspWorkspace* self, campion::diplomat::capi::DiplomatI64View potentials);

    campion::diplomat::capi::DiplomatI64View campion_flow_Int64SspWorkspace_flows(const campion::flow::capi::Int64SspWorkspace* self);

    campion::diplomat::capi::DiplomatI64View campion_flow_Int64SspWorkspace_potentials(const campion::flow::capi::Int64SspWorkspace* self);

    int64_t campion_flow_Int64SspWorkspace_cost(const campion::flow::capi::Int64SspWorkspace* self);

    campion::diplomat::capi::DiplomatBoolView campion_flow_Int64SspWorkspace_inside(const campion::flow::capi::Int64SspWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_flow_Int64SspWorkspace_cycle(const campion::flow::capi::Int64SspWorkspace* self);

    void campion_flow_Int64SspWorkspace_destroy(Int64SspWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::flow::Int64SspWorkspace> campion::flow::Int64SspWorkspace::create() {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_create();
    return std::unique_ptr<campion::flow::Int64SspWorkspace>(campion::flow::Int64SspWorkspace::FromFFI(result));
}

inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> campion::flow::Int64SspWorkspace::solve(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const int64_t> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_solve(this->AsFFI(),
        graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Ok<campion::flow::FlowStatus>(campion::flow::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> campion::flow::Int64SspWorkspace::solve_warm(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const int64_t> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_solve_warm(this->AsFFI(),
        graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Ok<campion::flow::FlowStatus>(campion::flow::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> campion::flow::Int64SspWorkspace::reoptimise(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const int64_t> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_reoptimise(this->AsFFI(),
        graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Ok<campion::flow::FlowStatus>(campion::flow::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}

inline void campion::flow::Int64SspWorkspace::set_potentials(campion::diplomat::span<const int64_t> potentials) {
    campion::flow::capi::campion_flow_Int64SspWorkspace_set_potentials(this->AsFFI(),
        {potentials.data(), potentials.size()});
}

inline campion::diplomat::span<const int64_t> campion::flow::Int64SspWorkspace::flows() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_flows(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::flow::Int64SspWorkspace::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_potentials(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::flow::Int64SspWorkspace::cost() const {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_cost(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const bool> campion::flow::Int64SspWorkspace::inside() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_inside(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::flow::Int64SspWorkspace::cycle() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64SspWorkspace_cycle(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::flow::capi::Int64SspWorkspace* campion::flow::Int64SspWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::flow::capi::Int64SspWorkspace*>(this);
}

inline campion::flow::capi::Int64SspWorkspace* campion::flow::Int64SspWorkspace::AsFFI() {
    return reinterpret_cast<campion::flow::capi::Int64SspWorkspace*>(this);
}

inline const campion::flow::Int64SspWorkspace* campion::flow::Int64SspWorkspace::FromFFI(const campion::flow::capi::Int64SspWorkspace* ptr) {
    return reinterpret_cast<const campion::flow::Int64SspWorkspace*>(ptr);
}

inline campion::flow::Int64SspWorkspace* campion::flow::Int64SspWorkspace::FromFFI(campion::flow::capi::Int64SspWorkspace* ptr) {
    return reinterpret_cast<campion::flow::Int64SspWorkspace*>(ptr);
}

inline void campion::flow::Int64SspWorkspace::operator delete(void* ptr) {
    campion::flow::capi::campion_flow_Int64SspWorkspace_destroy(reinterpret_cast<campion::flow::capi::Int64SspWorkspace*>(ptr));
}


#endif // CAMPION_flow_Int64SspWorkspace_HPP
