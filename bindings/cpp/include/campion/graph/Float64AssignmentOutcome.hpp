#ifndef CAMPION_graph_Float64AssignmentOutcome_HPP
#define CAMPION_graph_Float64AssignmentOutcome_HPP

#include "Float64AssignmentOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "AssignmentStatus.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::AssignmentStatus campion_graph_Float64AssignmentOutcome_status(const campion::graph::capi::Float64AssignmentOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64AssignmentOutcome_edges(const campion::graph::capi::Float64AssignmentOutcome* self);

    campion::diplomat::capi::DiplomatF64View campion_graph_Float64AssignmentOutcome_potentials(const campion::graph::capi::Float64AssignmentOutcome* self);

    double campion_graph_Float64AssignmentOutcome_cost(const campion::graph::capi::Float64AssignmentOutcome* self);

    uint64_t campion_graph_Float64AssignmentOutcome_scans(const campion::graph::capi::Float64AssignmentOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64AssignmentOutcome_violator(const campion::graph::capi::Float64AssignmentOutcome* self);

    void campion_graph_Float64AssignmentOutcome_destroy(Float64AssignmentOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::AssignmentStatus campion::graph::Float64AssignmentOutcome::status() const {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentOutcome_status(this->AsFFI());
    return campion::graph::AssignmentStatus::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64AssignmentOutcome::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentOutcome_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::graph::Float64AssignmentOutcome::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentOutcome_potentials(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline double campion::graph::Float64AssignmentOutcome::cost() const {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentOutcome_cost(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::Float64AssignmentOutcome::scans() const {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentOutcome_scans(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64AssignmentOutcome::violator() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64AssignmentOutcome_violator(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Float64AssignmentOutcome* campion::graph::Float64AssignmentOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64AssignmentOutcome*>(this);
}

inline campion::graph::capi::Float64AssignmentOutcome* campion::graph::Float64AssignmentOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64AssignmentOutcome*>(this);
}

inline const campion::graph::Float64AssignmentOutcome* campion::graph::Float64AssignmentOutcome::FromFFI(const campion::graph::capi::Float64AssignmentOutcome* ptr) {
    return reinterpret_cast<const campion::graph::Float64AssignmentOutcome*>(ptr);
}

inline campion::graph::Float64AssignmentOutcome* campion::graph::Float64AssignmentOutcome::FromFFI(campion::graph::capi::Float64AssignmentOutcome* ptr) {
    return reinterpret_cast<campion::graph::Float64AssignmentOutcome*>(ptr);
}

inline void campion::graph::Float64AssignmentOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64AssignmentOutcome_destroy(reinterpret_cast<campion::graph::capi::Float64AssignmentOutcome*>(ptr));
}


#endif // CAMPION_graph_Float64AssignmentOutcome_HPP
