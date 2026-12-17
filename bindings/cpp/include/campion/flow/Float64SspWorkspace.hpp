#ifndef CAMPION_flow_Float64SspWorkspace_HPP
#define CAMPION_flow_Float64SspWorkspace_HPP

#include "Float64SspWorkspace.d.hpp"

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

    campion::flow::capi::Float64SspWorkspace* campion_flow_Float64SspWorkspace_create(void);

    typedef struct campion_flow_Float64SspWorkspace_solve_result {union {campion::flow::capi::FlowStatus ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_Float64SspWorkspace_solve_result;
    campion_flow_Float64SspWorkspace_solve_result campion_flow_Float64SspWorkspace_solve(campion::flow::capi::Float64SspWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatF64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    typedef struct campion_flow_Float64SspWorkspace_solve_warm_result {union {campion::flow::capi::FlowStatus ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_Float64SspWorkspace_solve_warm_result;
    campion_flow_Float64SspWorkspace_solve_warm_result campion_flow_Float64SspWorkspace_solve_warm(campion::flow::capi::Float64SspWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatF64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    typedef struct campion_flow_Float64SspWorkspace_reoptimise_result {union {campion::flow::capi::FlowStatus ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_Float64SspWorkspace_reoptimise_result;
    campion_flow_Float64SspWorkspace_reoptimise_result campion_flow_Float64SspWorkspace_reoptimise(campion::flow::capi::Float64SspWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatF64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    void campion_flow_Float64SspWorkspace_set_potentials(campion::flow::capi::Float64SspWorkspace* self, campion::diplomat::capi::DiplomatF64View potentials);

    campion::diplomat::capi::DiplomatI64View campion_flow_Float64SspWorkspace_flows(const campion::flow::capi::Float64SspWorkspace* self);

    campion::diplomat::capi::DiplomatF64View campion_flow_Float64SspWorkspace_potentials(const campion::flow::capi::Float64SspWorkspace* self);

    double campion_flow_Float64SspWorkspace_cost(const campion::flow::capi::Float64SspWorkspace* self);

    campion::diplomat::capi::DiplomatBoolView campion_flow_Float64SspWorkspace_inside(const campion::flow::capi::Float64SspWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_flow_Float64SspWorkspace_cycle(const campion::flow::capi::Float64SspWorkspace* self);

    void campion_flow_Float64SspWorkspace_destroy(Float64SspWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::flow::Float64SspWorkspace> campion::flow::Float64SspWorkspace::create() {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_create();
    return std::unique_ptr<campion::flow::Float64SspWorkspace>(campion::flow::Float64SspWorkspace::FromFFI(result));
}

inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> campion::flow::Float64SspWorkspace::solve(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const double> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_solve(this->AsFFI(),
        graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Ok<campion::flow::FlowStatus>(campion::flow::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> campion::flow::Float64SspWorkspace::solve_warm(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const double> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_solve_warm(this->AsFFI(),
        graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Ok<campion::flow::FlowStatus>(campion::flow::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> campion::flow::Float64SspWorkspace::reoptimise(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const double> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_reoptimise(this->AsFFI(),
        graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Ok<campion::flow::FlowStatus>(campion::flow::FlowStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}

inline void campion::flow::Float64SspWorkspace::set_potentials(campion::diplomat::span<const double> potentials) {
    campion::flow::capi::campion_flow_Float64SspWorkspace_set_potentials(this->AsFFI(),
        {potentials.data(), potentials.size()});
}

inline campion::diplomat::span<const int64_t> campion::flow::Float64SspWorkspace::flows() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_flows(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::flow::Float64SspWorkspace::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_potentials(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline double campion::flow::Float64SspWorkspace::cost() const {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_cost(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const bool> campion::flow::Float64SspWorkspace::inside() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_inside(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::flow::Float64SspWorkspace::cycle() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Float64SspWorkspace_cycle(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::flow::capi::Float64SspWorkspace* campion::flow::Float64SspWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::flow::capi::Float64SspWorkspace*>(this);
}

inline campion::flow::capi::Float64SspWorkspace* campion::flow::Float64SspWorkspace::AsFFI() {
    return reinterpret_cast<campion::flow::capi::Float64SspWorkspace*>(this);
}

inline const campion::flow::Float64SspWorkspace* campion::flow::Float64SspWorkspace::FromFFI(const campion::flow::capi::Float64SspWorkspace* ptr) {
    return reinterpret_cast<const campion::flow::Float64SspWorkspace*>(ptr);
}

inline campion::flow::Float64SspWorkspace* campion::flow::Float64SspWorkspace::FromFFI(campion::flow::capi::Float64SspWorkspace* ptr) {
    return reinterpret_cast<campion::flow::Float64SspWorkspace*>(ptr);
}

inline void campion::flow::Float64SspWorkspace::operator delete(void* ptr) {
    campion::flow::capi::campion_flow_Float64SspWorkspace_destroy(reinterpret_cast<campion::flow::capi::Float64SspWorkspace*>(ptr));
}


#endif // CAMPION_flow_Float64SspWorkspace_HPP
