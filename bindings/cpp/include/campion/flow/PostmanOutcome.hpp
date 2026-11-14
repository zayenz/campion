#ifndef CAMPION_flow_PostmanOutcome_HPP
#define CAMPION_flow_PostmanOutcome_HPP

#include "PostmanOutcome.d.hpp"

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

    campion::flow::capi::FlowStatus campion_flow_PostmanOutcome_status(const campion::flow::capi::PostmanOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_flow_PostmanOutcome_walk(const campion::flow::capi::PostmanOutcome* self);

    int64_t campion_flow_PostmanOutcome_weight(const campion::flow::capi::PostmanOutcome* self);

    campion::diplomat::capi::DiplomatBoolView campion_flow_PostmanOutcome_inside(const campion::flow::capi::PostmanOutcome* self);

    void campion_flow_PostmanOutcome_destroy(PostmanOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::flow::FlowStatus campion::flow::PostmanOutcome::status() const {
    auto result = campion::flow::capi::campion_flow_PostmanOutcome_status(this->AsFFI());
    return campion::flow::FlowStatus::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::flow::PostmanOutcome::walk() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_PostmanOutcome_walk(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline int64_t campion::flow::PostmanOutcome::weight() const {
    auto result = campion::flow::capi::campion_flow_PostmanOutcome_weight(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const bool> campion::flow::PostmanOutcome::inside() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::flow::capi::campion_flow_PostmanOutcome_inside(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline const campion::flow::capi::PostmanOutcome* campion::flow::PostmanOutcome::AsFFI() const {
    return reinterpret_cast<const campion::flow::capi::PostmanOutcome*>(this);
}

inline campion::flow::capi::PostmanOutcome* campion::flow::PostmanOutcome::AsFFI() {
    return reinterpret_cast<campion::flow::capi::PostmanOutcome*>(this);
}

inline const campion::flow::PostmanOutcome* campion::flow::PostmanOutcome::FromFFI(const campion::flow::capi::PostmanOutcome* ptr) {
    return reinterpret_cast<const campion::flow::PostmanOutcome*>(ptr);
}

inline campion::flow::PostmanOutcome* campion::flow::PostmanOutcome::FromFFI(campion::flow::capi::PostmanOutcome* ptr) {
    return reinterpret_cast<campion::flow::PostmanOutcome*>(ptr);
}

inline void campion::flow::PostmanOutcome::operator delete(void* ptr) {
    campion::flow::capi::campion_flow_PostmanOutcome_destroy(reinterpret_cast<campion::flow::capi::PostmanOutcome*>(ptr));
}


#endif // CAMPION_flow_PostmanOutcome_HPP
