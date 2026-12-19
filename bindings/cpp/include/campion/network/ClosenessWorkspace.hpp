#ifndef CAMPION_network_ClosenessWorkspace_HPP
#define CAMPION_network_ClosenessWorkspace_HPP

#include "ClosenessWorkspace.d.hpp"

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
#include "Closeness.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::ClosenessWorkspace* campion_network_ClosenessWorkspace_create(void);

    typedef struct campion_network_ClosenessWorkspace_solve_undirected_result {union {campion::network::capi::Closeness* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_ClosenessWorkspace_solve_undirected_result;
    campion_network_ClosenessWorkspace_solve_undirected_result campion_network_ClosenessWorkspace_solve_undirected(campion::network::capi::ClosenessWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionI64View weights);

    typedef struct campion_network_ClosenessWorkspace_solve_directed_result {union {campion::network::capi::Closeness* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_ClosenessWorkspace_solve_directed_result;
    campion_network_ClosenessWorkspace_solve_directed_result campion_network_ClosenessWorkspace_solve_directed(campion::network::capi::ClosenessWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::OptionI64View weights);

    void campion_network_ClosenessWorkspace_destroy(ClosenessWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::ClosenessWorkspace> campion::network::ClosenessWorkspace::create() {
    auto result = campion::network::capi::campion_network_ClosenessWorkspace_create();
    return std::unique_ptr<campion::network::ClosenessWorkspace>(campion::network::ClosenessWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Closeness>, campion::network::NetworkError> campion::network::ClosenessWorkspace::solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights) {
    auto result = campion::network::capi::campion_network_ClosenessWorkspace_solve_undirected(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Closeness>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Closeness>>(std::unique_ptr<campion::network::Closeness>(campion::network::Closeness::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Closeness>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Closeness>, campion::network::NetworkError> campion::network::ClosenessWorkspace::solve(const campion::graph::Digraph& graph, std::optional<campion::diplomat::span<const int64_t>> weights) {
    auto result = campion::network::capi::campion_network_ClosenessWorkspace_solve_directed(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Closeness>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Closeness>>(std::unique_ptr<campion::network::Closeness>(campion::network::Closeness::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Closeness>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::ClosenessWorkspace* campion::network::ClosenessWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::ClosenessWorkspace*>(this);
}

inline campion::network::capi::ClosenessWorkspace* campion::network::ClosenessWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::ClosenessWorkspace*>(this);
}

inline const campion::network::ClosenessWorkspace* campion::network::ClosenessWorkspace::FromFFI(const campion::network::capi::ClosenessWorkspace* ptr) {
    return reinterpret_cast<const campion::network::ClosenessWorkspace*>(ptr);
}

inline campion::network::ClosenessWorkspace* campion::network::ClosenessWorkspace::FromFFI(campion::network::capi::ClosenessWorkspace* ptr) {
    return reinterpret_cast<campion::network::ClosenessWorkspace*>(ptr);
}

inline void campion::network::ClosenessWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_ClosenessWorkspace_destroy(reinterpret_cast<campion::network::capi::ClosenessWorkspace*>(ptr));
}


#endif // CAMPION_network_ClosenessWorkspace_HPP
