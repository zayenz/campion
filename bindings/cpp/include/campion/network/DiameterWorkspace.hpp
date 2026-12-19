#ifndef CAMPION_network_DiameterWorkspace_HPP
#define CAMPION_network_DiameterWorkspace_HPP

#include "DiameterWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "../graph/Digraph.hpp"
#include "../graph/Graph.hpp"
#include "Diameter.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::DiameterWorkspace* campion_network_DiameterWorkspace_create(void);

    typedef struct campion_network_DiameterWorkspace_solve_undirected_result {union {campion::network::capi::Diameter* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_DiameterWorkspace_solve_undirected_result;
    campion_network_DiameterWorkspace_solve_undirected_result campion_network_DiameterWorkspace_solve_undirected(campion::network::capi::DiameterWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionI64View weights);

    typedef struct campion_network_DiameterWorkspace_solve_directed_result {union {campion::network::capi::Diameter* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_DiameterWorkspace_solve_directed_result;
    campion_network_DiameterWorkspace_solve_directed_result campion_network_DiameterWorkspace_solve_directed(campion::network::capi::DiameterWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::OptionI64View weights);

    void campion_network_DiameterWorkspace_destroy(DiameterWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::DiameterWorkspace> campion::network::DiameterWorkspace::create() {
    auto result = campion::network::capi::campion_network_DiameterWorkspace_create();
    return std::unique_ptr<campion::network::DiameterWorkspace>(campion::network::DiameterWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Diameter>, campion::network::NetworkError> campion::network::DiameterWorkspace::solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights) {
    auto result = campion::network::capi::campion_network_DiameterWorkspace_solve_undirected(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Diameter>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Diameter>>(std::unique_ptr<campion::network::Diameter>(campion::network::Diameter::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Diameter>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Diameter>, campion::network::NetworkError> campion::network::DiameterWorkspace::solve(const campion::graph::Digraph& graph, std::optional<campion::diplomat::span<const int64_t>> weights) {
    auto result = campion::network::capi::campion_network_DiameterWorkspace_solve_directed(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Diameter>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Diameter>>(std::unique_ptr<campion::network::Diameter>(campion::network::Diameter::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Diameter>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::DiameterWorkspace* campion::network::DiameterWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::DiameterWorkspace*>(this);
}

inline campion::network::capi::DiameterWorkspace* campion::network::DiameterWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::DiameterWorkspace*>(this);
}

inline const campion::network::DiameterWorkspace* campion::network::DiameterWorkspace::FromFFI(const campion::network::capi::DiameterWorkspace* ptr) {
    return reinterpret_cast<const campion::network::DiameterWorkspace*>(ptr);
}

inline campion::network::DiameterWorkspace* campion::network::DiameterWorkspace::FromFFI(campion::network::capi::DiameterWorkspace* ptr) {
    return reinterpret_cast<campion::network::DiameterWorkspace*>(ptr);
}

inline void campion::network::DiameterWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_DiameterWorkspace_destroy(reinterpret_cast<campion::network::capi::DiameterWorkspace*>(ptr));
}


#endif // CAMPION_network_DiameterWorkspace_HPP
