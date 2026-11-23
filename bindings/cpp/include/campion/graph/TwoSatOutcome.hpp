#ifndef CAMPION_graph_TwoSatOutcome_HPP
#define CAMPION_graph_TwoSatOutcome_HPP

#include "TwoSatOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    bool campion_graph_TwoSatOutcome_is_satisfiable(const campion::graph::capi::TwoSatOutcome* self);

    campion::diplomat::capi::DiplomatBoolView campion_graph_TwoSatOutcome_assignment(const campion::graph::capi::TwoSatOutcome* self);

    campion::diplomat::capi::DiplomatI32View campion_graph_TwoSatOutcome_cycle_literals(const campion::graph::capi::TwoSatOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_TwoSatOutcome_cycle_clauses(const campion::graph::capi::TwoSatOutcome* self);

    void campion_graph_TwoSatOutcome_destroy(TwoSatOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline bool campion::graph::TwoSatOutcome::is_satisfiable() const {
    auto result = campion::graph::capi::campion_graph_TwoSatOutcome_is_satisfiable(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const bool> campion::graph::TwoSatOutcome::assignment() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TwoSatOutcome_assignment(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline campion::diplomat::span<const int32_t> campion::graph::TwoSatOutcome::cycle_literals() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TwoSatOutcome_cycle_literals(this->AsFFI());
    return campion::diplomat::span<const int32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::TwoSatOutcome::cycle_clauses() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TwoSatOutcome_cycle_clauses(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::TwoSatOutcome* campion::graph::TwoSatOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::TwoSatOutcome*>(this);
}

inline campion::graph::capi::TwoSatOutcome* campion::graph::TwoSatOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::TwoSatOutcome*>(this);
}

inline const campion::graph::TwoSatOutcome* campion::graph::TwoSatOutcome::FromFFI(const campion::graph::capi::TwoSatOutcome* ptr) {
    return reinterpret_cast<const campion::graph::TwoSatOutcome*>(ptr);
}

inline campion::graph::TwoSatOutcome* campion::graph::TwoSatOutcome::FromFFI(campion::graph::capi::TwoSatOutcome* ptr) {
    return reinterpret_cast<campion::graph::TwoSatOutcome*>(ptr);
}

inline void campion::graph::TwoSatOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_TwoSatOutcome_destroy(reinterpret_cast<campion::graph::capi::TwoSatOutcome*>(ptr));
}


#endif // CAMPION_graph_TwoSatOutcome_HPP
