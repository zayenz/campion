#ifndef CAMPION_flow_Int64BipartiteOutcome_HPP
#define CAMPION_flow_Int64BipartiteOutcome_HPP

#include "Int64BipartiteOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "FlowStatus.hpp"


namespace campion::flow {
namespace capi {
    extern "C" {

    campion::flow::capi::FlowStatus campion_flow_Int64BipartiteOutcome_status(const campion::flow::capi::Int64BipartiteOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_flow_Int64BipartiteOutcome_solution(const campion::flow::capi::Int64BipartiteOutcome* self);

    int64_t campion_flow_Int64BipartiteOutcome_cost(const campion::flow::capi::Int64BipartiteOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_flow_Int64BipartiteOutcome_flows(const campion::flow::capi::Int64BipartiteOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_flow_Int64BipartiteOutcome_potentials(const campion::flow::capi::Int64BipartiteOutcome* self);

    campion::diplomat::capi::DiplomatBoolView campion_flow_Int64BipartiteOutcome_inside(const campion::flow::capi::Int64BipartiteOutcome* self);

    void campion_flow_Int64BipartiteOutcome_destroy(Int64BipartiteOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::flow::FlowStatus campion::flow::Int64BipartiteOutcome::status() const {
    auto result = campion::flow::capi::campion_flow_Int64BipartiteOutcome_status(this->AsFFI());
    return campion::flow::FlowStatus::FromFFI(result);
}

inline campion::diplomat::span<const int64_t> campion::flow::Int64BipartiteOutcome::solution() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64BipartiteOutcome_solution(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::flow::Int64BipartiteOutcome::cost() const {
    auto result = campion::flow::capi::campion_flow_Int64BipartiteOutcome_cost(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const int64_t> campion::flow::Int64BipartiteOutcome::flows() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64BipartiteOutcome_flows(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::flow::Int64BipartiteOutcome::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64BipartiteOutcome_potentials(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const bool> campion::flow::Int64BipartiteOutcome::inside() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64BipartiteOutcome_inside(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline const campion::flow::capi::Int64BipartiteOutcome* campion::flow::Int64BipartiteOutcome::AsFFI() const {
    return reinterpret_cast<const campion::flow::capi::Int64BipartiteOutcome*>(this);
}

inline campion::flow::capi::Int64BipartiteOutcome* campion::flow::Int64BipartiteOutcome::AsFFI() {
    return reinterpret_cast<campion::flow::capi::Int64BipartiteOutcome*>(this);
}

inline const campion::flow::Int64BipartiteOutcome* campion::flow::Int64BipartiteOutcome::FromFFI(const campion::flow::capi::Int64BipartiteOutcome* ptr) {
    return reinterpret_cast<const campion::flow::Int64BipartiteOutcome*>(ptr);
}

inline campion::flow::Int64BipartiteOutcome* campion::flow::Int64BipartiteOutcome::FromFFI(campion::flow::capi::Int64BipartiteOutcome* ptr) {
    return reinterpret_cast<campion::flow::Int64BipartiteOutcome*>(ptr);
}

inline void campion::flow::Int64BipartiteOutcome::operator delete(void* ptr) {
    campion::flow::capi::campion_flow_Int64BipartiteOutcome_destroy(reinterpret_cast<campion::flow::capi::Int64BipartiteOutcome*>(ptr));
}


#endif // CAMPION_flow_Int64BipartiteOutcome_HPP
