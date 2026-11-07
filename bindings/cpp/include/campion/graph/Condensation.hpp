#ifndef CAMPION_graph_Condensation_HPP
#define CAMPION_graph_Condensation_HPP

#include "Condensation.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Digraph.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    const campion::graph::capi::Digraph* campion_graph_Condensation_graph(const campion::graph::capi::Condensation* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Condensation_input_edges(const campion::graph::capi::Condensation* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Condensation_labels(const campion::graph::capi::Condensation* self);

    void campion_graph_Condensation_destroy(Condensation* self);

    } // extern "C"
} // namespace capi
} // namespace

inline const campion::graph::Digraph& campion::graph::Condensation::graph() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Condensation_graph(this->AsFFI());
    return *campion::graph::Digraph::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Condensation::input_edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Condensation_input_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Condensation::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Condensation_labels(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Condensation* campion::graph::Condensation::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Condensation*>(this);
}

inline campion::graph::capi::Condensation* campion::graph::Condensation::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Condensation*>(this);
}

inline const campion::graph::Condensation* campion::graph::Condensation::FromFFI(const campion::graph::capi::Condensation* ptr) {
    return reinterpret_cast<const campion::graph::Condensation*>(ptr);
}

inline campion::graph::Condensation* campion::graph::Condensation::FromFFI(campion::graph::capi::Condensation* ptr) {
    return reinterpret_cast<campion::graph::Condensation*>(ptr);
}

inline void campion::graph::Condensation::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Condensation_destroy(reinterpret_cast<campion::graph::capi::Condensation*>(ptr));
}


#endif // CAMPION_graph_Condensation_HPP
