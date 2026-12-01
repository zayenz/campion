#ifndef CAMPION_graph_CirculationOutcome_HPP
#define CAMPION_graph_CirculationOutcome_HPP

#include "CirculationOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "CirculationStatus.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::CirculationStatus campion_graph_CirculationOutcome_status(const campion::graph::capi::CirculationOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_CirculationOutcome_flows(const campion::graph::capi::CirculationOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_CirculationOutcome_barrier(const campion::graph::capi::CirculationOutcome* self);

    void campion_graph_CirculationOutcome_destroy(CirculationOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::CirculationStatus campion::graph::CirculationOutcome::status() const {
    auto result = campion::graph::capi::campion_graph_CirculationOutcome_status(this->AsFFI());
    return campion::graph::CirculationStatus::FromFFI(result);
}

inline campion::diplomat::span<const int64_t> campion::graph::CirculationOutcome::flows() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_CirculationOutcome_flows(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::CirculationOutcome::barrier() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_CirculationOutcome_barrier(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::CirculationOutcome* campion::graph::CirculationOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::CirculationOutcome*>(this);
}

inline campion::graph::capi::CirculationOutcome* campion::graph::CirculationOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::CirculationOutcome*>(this);
}

inline const campion::graph::CirculationOutcome* campion::graph::CirculationOutcome::FromFFI(const campion::graph::capi::CirculationOutcome* ptr) {
    return reinterpret_cast<const campion::graph::CirculationOutcome*>(ptr);
}

inline campion::graph::CirculationOutcome* campion::graph::CirculationOutcome::FromFFI(campion::graph::capi::CirculationOutcome* ptr) {
    return reinterpret_cast<campion::graph::CirculationOutcome*>(ptr);
}

inline void campion::graph::CirculationOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_CirculationOutcome_destroy(reinterpret_cast<campion::graph::capi::CirculationOutcome*>(ptr));
}


#endif // CAMPION_graph_CirculationOutcome_HPP
