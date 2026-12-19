#ifndef CAMPION_network_BetweennessWorkspace_HPP
#define CAMPION_network_BetweennessWorkspace_HPP

#include "BetweennessWorkspace.d.hpp"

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
#include "Betweenness.hpp"
#include "BetweennessOptions.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::BetweennessWorkspace* campion_network_BetweennessWorkspace_create(void);

    typedef struct campion_network_BetweennessWorkspace_solve_undirected_result {union {campion::network::capi::Betweenness* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_BetweennessWorkspace_solve_undirected_result;
    campion_network_BetweennessWorkspace_solve_undirected_result campion_network_BetweennessWorkspace_solve_undirected(campion::network::capi::BetweennessWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionI64View weights, campion::network::capi::BetweennessOptions options);

    typedef struct campion_network_BetweennessWorkspace_solve_directed_result {union {campion::network::capi::Betweenness* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_BetweennessWorkspace_solve_directed_result;
    campion_network_BetweennessWorkspace_solve_directed_result campion_network_BetweennessWorkspace_solve_directed(campion::network::capi::BetweennessWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::OptionI64View weights, campion::network::capi::BetweennessOptions options);

    void campion_network_BetweennessWorkspace_destroy(BetweennessWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::BetweennessWorkspace> campion::network::BetweennessWorkspace::create() {
    auto result = campion::network::capi::campion_network_BetweennessWorkspace_create();
    return std::unique_ptr<campion::network::BetweennessWorkspace>(campion::network::BetweennessWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Betweenness>, campion::network::NetworkError> campion::network::BetweennessWorkspace::solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights, campion::network::BetweennessOptions options) {
    auto result = campion::network::capi::campion_network_BetweennessWorkspace_solve_undirected(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Betweenness>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Betweenness>>(std::unique_ptr<campion::network::Betweenness>(campion::network::Betweenness::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Betweenness>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Betweenness>, campion::network::NetworkError> campion::network::BetweennessWorkspace::solve(const campion::graph::Digraph& graph, std::optional<campion::diplomat::span<const int64_t>> weights, campion::network::BetweennessOptions options) {
    auto result = campion::network::capi::campion_network_BetweennessWorkspace_solve_directed(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Betweenness>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Betweenness>>(std::unique_ptr<campion::network::Betweenness>(campion::network::Betweenness::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Betweenness>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::BetweennessWorkspace* campion::network::BetweennessWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::BetweennessWorkspace*>(this);
}

inline campion::network::capi::BetweennessWorkspace* campion::network::BetweennessWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::BetweennessWorkspace*>(this);
}

inline const campion::network::BetweennessWorkspace* campion::network::BetweennessWorkspace::FromFFI(const campion::network::capi::BetweennessWorkspace* ptr) {
    return reinterpret_cast<const campion::network::BetweennessWorkspace*>(ptr);
}

inline campion::network::BetweennessWorkspace* campion::network::BetweennessWorkspace::FromFFI(campion::network::capi::BetweennessWorkspace* ptr) {
    return reinterpret_cast<campion::network::BetweennessWorkspace*>(ptr);
}

inline void campion::network::BetweennessWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_BetweennessWorkspace_destroy(reinterpret_cast<campion::network::capi::BetweennessWorkspace*>(ptr));
}


#endif // CAMPION_network_BetweennessWorkspace_HPP
