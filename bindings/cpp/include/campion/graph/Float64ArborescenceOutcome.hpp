#ifndef CAMPION_graph_Float64ArborescenceOutcome_HPP
#define CAMPION_graph_Float64ArborescenceOutcome_HPP

#include "Float64ArborescenceOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "ArborescenceStatus.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::ArborescenceStatus campion_graph_Float64ArborescenceOutcome_status(const campion::graph::capi::Float64ArborescenceOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64ArborescenceOutcome_edges(const campion::graph::capi::Float64ArborescenceOutcome* self);

    double campion_graph_Float64ArborescenceOutcome_weight(const campion::graph::capi::Float64ArborescenceOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_Float64ArborescenceOutcome_dual_parents(const campion::graph::capi::Float64ArborescenceOutcome* self);

    campion::diplomat::capi::DiplomatF64View campion_graph_Float64ArborescenceOutcome_dual_values(const campion::graph::capi::Float64ArborescenceOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64ArborescenceOutcome_unreachable(const campion::graph::capi::Float64ArborescenceOutcome* self);

    void campion_graph_Float64ArborescenceOutcome_destroy(Float64ArborescenceOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::ArborescenceStatus campion::graph::Float64ArborescenceOutcome::status() const {
    auto result = campion::graph::capi::campion_graph_Float64ArborescenceOutcome_status(this->AsFFI());
    return campion::graph::ArborescenceStatus::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64ArborescenceOutcome::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64ArborescenceOutcome_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline double campion::graph::Float64ArborescenceOutcome::weight() const {
    auto result = campion::graph::capi::campion_graph_Float64ArborescenceOutcome_weight(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const int64_t> campion::graph::Float64ArborescenceOutcome::dual_parents() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64ArborescenceOutcome_dual_parents(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::graph::Float64ArborescenceOutcome::dual_values() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64ArborescenceOutcome_dual_values(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64ArborescenceOutcome::unreachable() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64ArborescenceOutcome_unreachable(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Float64ArborescenceOutcome* campion::graph::Float64ArborescenceOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64ArborescenceOutcome*>(this);
}

inline campion::graph::capi::Float64ArborescenceOutcome* campion::graph::Float64ArborescenceOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64ArborescenceOutcome*>(this);
}

inline const campion::graph::Float64ArborescenceOutcome* campion::graph::Float64ArborescenceOutcome::FromFFI(const campion::graph::capi::Float64ArborescenceOutcome* ptr) {
    return reinterpret_cast<const campion::graph::Float64ArborescenceOutcome*>(ptr);
}

inline campion::graph::Float64ArborescenceOutcome* campion::graph::Float64ArborescenceOutcome::FromFFI(campion::graph::capi::Float64ArborescenceOutcome* ptr) {
    return reinterpret_cast<campion::graph::Float64ArborescenceOutcome*>(ptr);
}

inline void campion::graph::Float64ArborescenceOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64ArborescenceOutcome_destroy(reinterpret_cast<campion::graph::capi::Float64ArborescenceOutcome*>(ptr));
}


#endif // CAMPION_graph_Float64ArborescenceOutcome_HPP
