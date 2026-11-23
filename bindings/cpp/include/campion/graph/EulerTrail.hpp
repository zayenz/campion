#ifndef CAMPION_graph_EulerTrail_HPP
#define CAMPION_graph_EulerTrail_HPP

#include "EulerTrail.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "EulerStatus.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::EulerStatus campion_graph_EulerTrail_status(const campion::graph::capi::EulerTrail* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_EulerTrail_arcs(const campion::graph::capi::EulerTrail* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_EulerTrail_nodes(const campion::graph::capi::EulerTrail* self);

    void campion_graph_EulerTrail_destroy(EulerTrail* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::EulerStatus campion::graph::EulerTrail::status() const {
    auto result = campion::graph::capi::campion_graph_EulerTrail_status(this->AsFFI());
    return campion::graph::EulerStatus::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::graph::EulerTrail::arcs() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_EulerTrail_arcs(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::EulerTrail::nodes() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_EulerTrail_nodes(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::EulerTrail* campion::graph::EulerTrail::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::EulerTrail*>(this);
}

inline campion::graph::capi::EulerTrail* campion::graph::EulerTrail::AsFFI() {
    return reinterpret_cast<campion::graph::capi::EulerTrail*>(this);
}

inline const campion::graph::EulerTrail* campion::graph::EulerTrail::FromFFI(const campion::graph::capi::EulerTrail* ptr) {
    return reinterpret_cast<const campion::graph::EulerTrail*>(ptr);
}

inline campion::graph::EulerTrail* campion::graph::EulerTrail::FromFFI(campion::graph::capi::EulerTrail* ptr) {
    return reinterpret_cast<campion::graph::EulerTrail*>(ptr);
}

inline void campion::graph::EulerTrail::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_EulerTrail_destroy(reinterpret_cast<campion::graph::capi::EulerTrail*>(ptr));
}


#endif // CAMPION_graph_EulerTrail_HPP
