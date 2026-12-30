#ifndef CAMPION_graph_KuratowskiGraph_HPP
#define CAMPION_graph_KuratowskiGraph_HPP

#include "KuratowskiGraph.d.hpp"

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

} // namespace capi
} // namespace

inline campion::graph::capi::KuratowskiGraph campion::graph::KuratowskiGraph::AsFFI() const {
    return static_cast<campion::graph::capi::KuratowskiGraph>(value);
}

inline campion::graph::KuratowskiGraph campion::graph::KuratowskiGraph::FromFFI(campion::graph::capi::KuratowskiGraph c_enum) {
    switch (c_enum) {
        case campion::graph::capi::KuratowskiGraph_K5:
        case campion::graph::capi::KuratowskiGraph_K33:
            return static_cast<campion::graph::KuratowskiGraph::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_KuratowskiGraph_HPP
