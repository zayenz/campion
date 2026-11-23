#ifndef CAMPION_graph_Clustering_HPP
#define CAMPION_graph_Clustering_HPP

#include "Clustering.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Ratio.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatI64View campion_graph_Clustering_local_numerators(const campion::graph::capi::Clustering* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_Clustering_local_denominators(const campion::graph::capi::Clustering* self);

    double campion_graph_Clustering_average(const campion::graph::capi::Clustering* self);

    campion::graph::capi::Ratio campion_graph_Clustering_transitivity(const campion::graph::capi::Clustering* self);

    void campion_graph_Clustering_destroy(Clustering* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::graph::Clustering::local_numerators() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Clustering_local_numerators(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::graph::Clustering::local_denominators() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Clustering_local_denominators(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline double campion::graph::Clustering::average() const {
    auto result = campion::graph::capi::campion_graph_Clustering_average(this->AsFFI());
    return result;
}

inline campion::graph::Ratio campion::graph::Clustering::transitivity() const {
    auto result = campion::graph::capi::campion_graph_Clustering_transitivity(this->AsFFI());
    return campion::graph::Ratio::FromFFI(result);
}

inline const campion::graph::capi::Clustering* campion::graph::Clustering::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Clustering*>(this);
}

inline campion::graph::capi::Clustering* campion::graph::Clustering::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Clustering*>(this);
}

inline const campion::graph::Clustering* campion::graph::Clustering::FromFFI(const campion::graph::capi::Clustering* ptr) {
    return reinterpret_cast<const campion::graph::Clustering*>(ptr);
}

inline campion::graph::Clustering* campion::graph::Clustering::FromFFI(campion::graph::capi::Clustering* ptr) {
    return reinterpret_cast<campion::graph::Clustering*>(ptr);
}

inline void campion::graph::Clustering::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Clustering_destroy(reinterpret_cast<campion::graph::capi::Clustering*>(ptr));
}


#endif // CAMPION_graph_Clustering_HPP
