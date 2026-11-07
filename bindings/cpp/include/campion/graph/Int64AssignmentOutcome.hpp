#ifndef CAMPION_graph_Int64AssignmentOutcome_HPP
#define CAMPION_graph_Int64AssignmentOutcome_HPP

#include "Int64AssignmentOutcome.d.hpp"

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

    campion::graph::capi::AssignmentStatus campion_graph_Int64AssignmentOutcome_status(const campion::graph::capi::Int64AssignmentOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Int64AssignmentOutcome_edges(const campion::graph::capi::Int64AssignmentOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_Int64AssignmentOutcome_potentials(const campion::graph::capi::Int64AssignmentOutcome* self);

    int64_t campion_graph_Int64AssignmentOutcome_cost(const campion::graph::capi::Int64AssignmentOutcome* self);

    uint64_t campion_graph_Int64AssignmentOutcome_scans(const campion::graph::capi::Int64AssignmentOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Int64AssignmentOutcome_violator(const campion::graph::capi::Int64AssignmentOutcome* self);

    void campion_graph_Int64AssignmentOutcome_destroy(Int64AssignmentOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::AssignmentStatus campion::graph::Int64AssignmentOutcome::status() const {
    auto result = campion::graph::capi::campion_graph_Int64AssignmentOutcome_status(this->AsFFI());
    return campion::graph::AssignmentStatus::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Int64AssignmentOutcome::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64AssignmentOutcome_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::graph::Int64AssignmentOutcome::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64AssignmentOutcome_potentials(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::graph::Int64AssignmentOutcome::cost() const {
    auto result = campion::graph::capi::campion_graph_Int64AssignmentOutcome_cost(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::Int64AssignmentOutcome::scans() const {
    auto result = campion::graph::capi::campion_graph_Int64AssignmentOutcome_scans(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Int64AssignmentOutcome::violator() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64AssignmentOutcome_violator(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Int64AssignmentOutcome* campion::graph::Int64AssignmentOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Int64AssignmentOutcome*>(this);
}

inline campion::graph::capi::Int64AssignmentOutcome* campion::graph::Int64AssignmentOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Int64AssignmentOutcome*>(this);
}

inline const campion::graph::Int64AssignmentOutcome* campion::graph::Int64AssignmentOutcome::FromFFI(const campion::graph::capi::Int64AssignmentOutcome* ptr) {
    return reinterpret_cast<const campion::graph::Int64AssignmentOutcome*>(ptr);
}

inline campion::graph::Int64AssignmentOutcome* campion::graph::Int64AssignmentOutcome::FromFFI(campion::graph::capi::Int64AssignmentOutcome* ptr) {
    return reinterpret_cast<campion::graph::Int64AssignmentOutcome*>(ptr);
}

inline void campion::graph::Int64AssignmentOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Int64AssignmentOutcome_destroy(reinterpret_cast<campion::graph::capi::Int64AssignmentOutcome*>(ptr));
}


#endif // CAMPION_graph_Int64AssignmentOutcome_HPP
