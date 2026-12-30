#ifndef CAMPION_graph_PlanarityOutcome_HPP
#define CAMPION_graph_PlanarityOutcome_HPP

#include "PlanarityOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Embedding.hpp"
#include "KuratowskiSubdivision.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    bool campion_graph_PlanarityOutcome_is_planar(const campion::graph::capi::PlanarityOutcome* self);

    const campion::graph::capi::Embedding* campion_graph_PlanarityOutcome_embedding(const campion::graph::capi::PlanarityOutcome* self);

    const campion::graph::capi::KuratowskiSubdivision* campion_graph_PlanarityOutcome_subdivision(const campion::graph::capi::PlanarityOutcome* self);

    void campion_graph_PlanarityOutcome_destroy(PlanarityOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline bool campion::graph::PlanarityOutcome::is_planar() const {
    auto result = campion::graph::capi::campion_graph_PlanarityOutcome_is_planar(this->AsFFI());
    return result;
}

inline campion::diplomat::maybe_null<const campion::graph::Embedding*> campion::graph::PlanarityOutcome::embedding() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_PlanarityOutcome_embedding(this->AsFFI());
    return campion::graph::Embedding::FromFFI(result);
}

inline campion::diplomat::maybe_null<const campion::graph::KuratowskiSubdivision*> campion::graph::PlanarityOutcome::subdivision() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_PlanarityOutcome_subdivision(this->AsFFI());
    return campion::graph::KuratowskiSubdivision::FromFFI(result);
}

inline const campion::graph::capi::PlanarityOutcome* campion::graph::PlanarityOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::PlanarityOutcome*>(this);
}

inline campion::graph::capi::PlanarityOutcome* campion::graph::PlanarityOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::PlanarityOutcome*>(this);
}

inline const campion::graph::PlanarityOutcome* campion::graph::PlanarityOutcome::FromFFI(const campion::graph::capi::PlanarityOutcome* ptr) {
    return reinterpret_cast<const campion::graph::PlanarityOutcome*>(ptr);
}

inline campion::graph::PlanarityOutcome* campion::graph::PlanarityOutcome::FromFFI(campion::graph::capi::PlanarityOutcome* ptr) {
    return reinterpret_cast<campion::graph::PlanarityOutcome*>(ptr);
}

inline void campion::graph::PlanarityOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_PlanarityOutcome_destroy(reinterpret_cast<campion::graph::capi::PlanarityOutcome*>(ptr));
}


#endif // CAMPION_graph_PlanarityOutcome_HPP
