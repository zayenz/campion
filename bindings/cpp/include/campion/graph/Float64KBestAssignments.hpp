#ifndef CAMPION_graph_Float64KBestAssignments_HPP
#define CAMPION_graph_Float64KBestAssignments_HPP

#include "Float64KBestAssignments.d.hpp"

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

    campion::graph::capi::AssignmentStatus campion_graph_Float64KBestAssignments_status(const campion::graph::capi::Float64KBestAssignments* self);

    campion::diplomat::capi::DiplomatF64View campion_graph_Float64KBestAssignments_costs(const campion::graph::capi::Float64KBestAssignments* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64KBestAssignments_edges(const campion::graph::capi::Float64KBestAssignments* self);

    campion::diplomat::capi::DiplomatUsizeView campion_graph_Float64KBestAssignments_offsets(const campion::graph::capi::Float64KBestAssignments* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64KBestAssignments_violator(const campion::graph::capi::Float64KBestAssignments* self);

    void campion_graph_Float64KBestAssignments_destroy(Float64KBestAssignments* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::AssignmentStatus campion::graph::Float64KBestAssignments::status() const {
    auto result = campion::graph::capi::campion_graph_Float64KBestAssignments_status(this->AsFFI());
    return campion::graph::AssignmentStatus::FromFFI(result);
}

inline campion::diplomat::span<const double> campion::graph::Float64KBestAssignments::costs() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64KBestAssignments_costs(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64KBestAssignments::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64KBestAssignments_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::graph::Float64KBestAssignments::offsets() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64KBestAssignments_offsets(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64KBestAssignments::violator() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64KBestAssignments_violator(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Float64KBestAssignments* campion::graph::Float64KBestAssignments::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64KBestAssignments*>(this);
}

inline campion::graph::capi::Float64KBestAssignments* campion::graph::Float64KBestAssignments::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64KBestAssignments*>(this);
}

inline const campion::graph::Float64KBestAssignments* campion::graph::Float64KBestAssignments::FromFFI(const campion::graph::capi::Float64KBestAssignments* ptr) {
    return reinterpret_cast<const campion::graph::Float64KBestAssignments*>(ptr);
}

inline campion::graph::Float64KBestAssignments* campion::graph::Float64KBestAssignments::FromFFI(campion::graph::capi::Float64KBestAssignments* ptr) {
    return reinterpret_cast<campion::graph::Float64KBestAssignments*>(ptr);
}

inline void campion::graph::Float64KBestAssignments::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64KBestAssignments_destroy(reinterpret_cast<campion::graph::capi::Float64KBestAssignments*>(ptr));
}


#endif // CAMPION_graph_Float64KBestAssignments_HPP
