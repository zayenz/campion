#ifndef CAMPION_flow_Float64FlowOutcome_HPP
#define CAMPION_flow_Float64FlowOutcome_HPP

#include "Float64FlowOutcome.d.hpp"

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

    campion::flow::capi::FlowStatus campion_flow_Float64FlowOutcome_status(const campion::flow::capi::Float64FlowOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_flow_Float64FlowOutcome_flows(const campion::flow::capi::Float64FlowOutcome* self);

    campion::diplomat::capi::DiplomatF64View campion_flow_Float64FlowOutcome_potentials(const campion::flow::capi::Float64FlowOutcome* self);

    double campion_flow_Float64FlowOutcome_cost(const campion::flow::capi::Float64FlowOutcome* self);

    campion::diplomat::capi::DiplomatBoolView campion_flow_Float64FlowOutcome_inside(const campion::flow::capi::Float64FlowOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_flow_Float64FlowOutcome_cycle(const campion::flow::capi::Float64FlowOutcome* self);

    void campion_flow_Float64FlowOutcome_destroy(Float64FlowOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::flow::FlowStatus campion::flow::Float64FlowOutcome::status() const {
    auto result = campion::flow::capi::campion_flow_Float64FlowOutcome_status(this->AsFFI());
    return campion::flow::FlowStatus::FromFFI(result);
}

inline campion::diplomat::span<const int64_t> campion::flow::Float64FlowOutcome::flows() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Float64FlowOutcome_flows(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::flow::Float64FlowOutcome::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Float64FlowOutcome_potentials(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline double campion::flow::Float64FlowOutcome::cost() const {
    auto result = campion::flow::capi::campion_flow_Float64FlowOutcome_cost(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const bool> campion::flow::Float64FlowOutcome::inside() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Float64FlowOutcome_inside(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::flow::Float64FlowOutcome::cycle() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_Float64FlowOutcome_cycle(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::flow::capi::Float64FlowOutcome* campion::flow::Float64FlowOutcome::AsFFI() const {
    return reinterpret_cast<const campion::flow::capi::Float64FlowOutcome*>(this);
}

inline campion::flow::capi::Float64FlowOutcome* campion::flow::Float64FlowOutcome::AsFFI() {
    return reinterpret_cast<campion::flow::capi::Float64FlowOutcome*>(this);
}

inline const campion::flow::Float64FlowOutcome* campion::flow::Float64FlowOutcome::FromFFI(const campion::flow::capi::Float64FlowOutcome* ptr) {
    return reinterpret_cast<const campion::flow::Float64FlowOutcome*>(ptr);
}

inline campion::flow::Float64FlowOutcome* campion::flow::Float64FlowOutcome::FromFFI(campion::flow::capi::Float64FlowOutcome* ptr) {
    return reinterpret_cast<campion::flow::Float64FlowOutcome*>(ptr);
}

inline void campion::flow::Float64FlowOutcome::operator delete(void* ptr) {
    campion::flow::capi::campion_flow_Float64FlowOutcome_destroy(reinterpret_cast<campion::flow::capi::Float64FlowOutcome*>(ptr));
}


#endif // CAMPION_flow_Float64FlowOutcome_HPP
