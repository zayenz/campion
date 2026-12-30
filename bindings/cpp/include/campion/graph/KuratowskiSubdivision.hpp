#ifndef CAMPION_graph_KuratowskiSubdivision_HPP
#define CAMPION_graph_KuratowskiSubdivision_HPP

#include "KuratowskiSubdivision.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "KuratowskiGraph.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::KuratowskiGraph campion_graph_KuratowskiSubdivision_graph(const campion::graph::capi::KuratowskiSubdivision* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_KuratowskiSubdivision_edges(const campion::graph::capi::KuratowskiSubdivision* self);

    void campion_graph_KuratowskiSubdivision_destroy(KuratowskiSubdivision* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::KuratowskiGraph campion::graph::KuratowskiSubdivision::graph() const {
    auto result = campion::graph::capi::campion_graph_KuratowskiSubdivision_graph(this->AsFFI());
    return campion::graph::KuratowskiGraph::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::graph::KuratowskiSubdivision::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_KuratowskiSubdivision_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::KuratowskiSubdivision* campion::graph::KuratowskiSubdivision::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::KuratowskiSubdivision*>(this);
}

inline campion::graph::capi::KuratowskiSubdivision* campion::graph::KuratowskiSubdivision::AsFFI() {
    return reinterpret_cast<campion::graph::capi::KuratowskiSubdivision*>(this);
}

inline const campion::graph::KuratowskiSubdivision* campion::graph::KuratowskiSubdivision::FromFFI(const campion::graph::capi::KuratowskiSubdivision* ptr) {
    return reinterpret_cast<const campion::graph::KuratowskiSubdivision*>(ptr);
}

inline campion::graph::KuratowskiSubdivision* campion::graph::KuratowskiSubdivision::FromFFI(campion::graph::capi::KuratowskiSubdivision* ptr) {
    return reinterpret_cast<campion::graph::KuratowskiSubdivision*>(ptr);
}

inline void campion::graph::KuratowskiSubdivision::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_KuratowskiSubdivision_destroy(reinterpret_cast<campion::graph::capi::KuratowskiSubdivision*>(ptr));
}


#endif // CAMPION_graph_KuratowskiSubdivision_HPP
