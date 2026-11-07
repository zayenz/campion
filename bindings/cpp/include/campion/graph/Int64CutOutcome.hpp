#ifndef CAMPION_graph_Int64CutOutcome_HPP
#define CAMPION_graph_Int64CutOutcome_HPP

#include "Int64CutOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "CutStatus.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::CutStatus campion_graph_Int64CutOutcome_status(const campion::graph::capi::Int64CutOutcome* self);

    campion::diplomat::capi::DiplomatBoolView campion_graph_Int64CutOutcome_side(const campion::graph::capi::Int64CutOutcome* self);

    int64_t campion_graph_Int64CutOutcome_value(const campion::graph::capi::Int64CutOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Int64CutOutcome_infinite_edges(const campion::graph::capi::Int64CutOutcome* self);

    void campion_graph_Int64CutOutcome_destroy(Int64CutOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::CutStatus campion::graph::Int64CutOutcome::status() const {
    auto result = campion::graph::capi::campion_graph_Int64CutOutcome_status(this->AsFFI());
    return campion::graph::CutStatus::FromFFI(result);
}

inline campion::diplomat::span<const bool> campion::graph::Int64CutOutcome::side() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64CutOutcome_side(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline int64_t campion::graph::Int64CutOutcome::value() const {
    auto result = campion::graph::capi::campion_graph_Int64CutOutcome_value(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Int64CutOutcome::infinite_edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64CutOutcome_infinite_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Int64CutOutcome* campion::graph::Int64CutOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Int64CutOutcome*>(this);
}

inline campion::graph::capi::Int64CutOutcome* campion::graph::Int64CutOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Int64CutOutcome*>(this);
}

inline const campion::graph::Int64CutOutcome* campion::graph::Int64CutOutcome::FromFFI(const campion::graph::capi::Int64CutOutcome* ptr) {
    return reinterpret_cast<const campion::graph::Int64CutOutcome*>(ptr);
}

inline campion::graph::Int64CutOutcome* campion::graph::Int64CutOutcome::FromFFI(campion::graph::capi::Int64CutOutcome* ptr) {
    return reinterpret_cast<campion::graph::Int64CutOutcome*>(ptr);
}

inline void campion::graph::Int64CutOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Int64CutOutcome_destroy(reinterpret_cast<campion::graph::capi::Int64CutOutcome*>(ptr));
}


#endif // CAMPION_graph_Int64CutOutcome_HPP
