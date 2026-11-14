#ifndef CAMPION_flow_Int64FlowOutcome_HPP
#define CAMPION_flow_Int64FlowOutcome_HPP

#include "Int64FlowOutcome.d.hpp"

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

    campion::flow::capi::FlowStatus campion_flow_Int64FlowOutcome_status(const campion::flow::capi::Int64FlowOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_flow_Int64FlowOutcome_flows(const campion::flow::capi::Int64FlowOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_flow_Int64FlowOutcome_potentials(const campion::flow::capi::Int64FlowOutcome* self);

    int64_t campion_flow_Int64FlowOutcome_cost(const campion::flow::capi::Int64FlowOutcome* self);

    campion::diplomat::capi::DiplomatBoolView campion_flow_Int64FlowOutcome_inside(const campion::flow::capi::Int64FlowOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_flow_Int64FlowOutcome_cycle(const campion::flow::capi::Int64FlowOutcome* self);

    void campion_flow_Int64FlowOutcome_destroy(Int64FlowOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::flow::FlowStatus campion::flow::Int64FlowOutcome::status() const {
    auto result = campion::flow::capi::campion_flow_Int64FlowOutcome_status(this->AsFFI());
    return campion::flow::FlowStatus::FromFFI(result);
}

inline campion::diplomat::span<const int64_t> campion::flow::Int64FlowOutcome::flows() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64FlowOutcome_flows(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::flow::Int64FlowOutcome::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64FlowOutcome_potentials(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::flow::Int64FlowOutcome::cost() const {
    auto result = campion::flow::capi::campion_flow_Int64FlowOutcome_cost(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const bool> campion::flow::Int64FlowOutcome::inside() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64FlowOutcome_inside(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::flow::Int64FlowOutcome::cycle() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Int64FlowOutcome_cycle(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::flow::capi::Int64FlowOutcome* campion::flow::Int64FlowOutcome::AsFFI() const {
    return reinterpret_cast<const campion::flow::capi::Int64FlowOutcome*>(this);
}

inline campion::flow::capi::Int64FlowOutcome* campion::flow::Int64FlowOutcome::AsFFI() {
    return reinterpret_cast<campion::flow::capi::Int64FlowOutcome*>(this);
}

inline const campion::flow::Int64FlowOutcome* campion::flow::Int64FlowOutcome::FromFFI(const campion::flow::capi::Int64FlowOutcome* ptr) {
    return reinterpret_cast<const campion::flow::Int64FlowOutcome*>(ptr);
}

inline campion::flow::Int64FlowOutcome* campion::flow::Int64FlowOutcome::FromFFI(campion::flow::capi::Int64FlowOutcome* ptr) {
    return reinterpret_cast<campion::flow::Int64FlowOutcome*>(ptr);
}

inline void campion::flow::Int64FlowOutcome::operator delete(void* ptr) {
    campion::flow::capi::campion_flow_Int64FlowOutcome_destroy(reinterpret_cast<campion::flow::capi::Int64FlowOutcome*>(ptr));
}


#endif // CAMPION_flow_Int64FlowOutcome_HPP
