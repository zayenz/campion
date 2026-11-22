#ifndef CAMPION_graph_Colouring_HPP
#define CAMPION_graph_Colouring_HPP

#include "Colouring.d.hpp"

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

    campion::diplomat::capi::DiplomatU32View campion_graph_Colouring_colours(const campion::graph::capi::Colouring* self);

    uint32_t campion_graph_Colouring_colour_count(const campion::graph::capi::Colouring* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Colouring_clique(const campion::graph::capi::Colouring* self);

    void campion_graph_Colouring_destroy(Colouring* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint32_t> campion::graph::Colouring::colours() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Colouring_colours(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint32_t campion::graph::Colouring::colour_count() const {
    auto result = campion::graph::capi::campion_graph_Colouring_colour_count(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Colouring::clique() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Colouring_clique(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Colouring* campion::graph::Colouring::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Colouring*>(this);
}

inline campion::graph::capi::Colouring* campion::graph::Colouring::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Colouring*>(this);
}

inline const campion::graph::Colouring* campion::graph::Colouring::FromFFI(const campion::graph::capi::Colouring* ptr) {
    return reinterpret_cast<const campion::graph::Colouring*>(ptr);
}

inline campion::graph::Colouring* campion::graph::Colouring::FromFFI(campion::graph::capi::Colouring* ptr) {
    return reinterpret_cast<campion::graph::Colouring*>(ptr);
}

inline void campion::graph::Colouring::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Colouring_destroy(reinterpret_cast<campion::graph::capi::Colouring*>(ptr));
}


#endif // CAMPION_graph_Colouring_HPP
