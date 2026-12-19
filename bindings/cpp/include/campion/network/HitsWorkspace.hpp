#ifndef CAMPION_network_HitsWorkspace_HPP
#define CAMPION_network_HitsWorkspace_HPP

#include "HitsWorkspace.d.hpp"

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
#include "Hits.hpp"
#include "HitsOptions.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::HitsWorkspace* campion_network_HitsWorkspace_create(void);

    typedef struct campion_network_HitsWorkspace_solve_undirected_result {union {campion::network::capi::Hits* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_HitsWorkspace_solve_undirected_result;
    campion_network_HitsWorkspace_solve_undirected_result campion_network_HitsWorkspace_solve_undirected(campion::network::capi::HitsWorkspace* self, const campion::graph::capi::Graph* graph, campion::network::capi::HitsOptions options);

    typedef struct campion_network_HitsWorkspace_solve_directed_result {union {campion::network::capi::Hits* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_HitsWorkspace_solve_directed_result;
    campion_network_HitsWorkspace_solve_directed_result campion_network_HitsWorkspace_solve_directed(campion::network::capi::HitsWorkspace* self, const campion::graph::capi::Digraph* graph, campion::network::capi::HitsOptions options);

    void campion_network_HitsWorkspace_destroy(HitsWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::HitsWorkspace> campion::network::HitsWorkspace::create() {
    auto result = campion::network::capi::campion_network_HitsWorkspace_create();
    return std::unique_ptr<campion::network::HitsWorkspace>(campion::network::HitsWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Hits>, campion::network::NetworkError> campion::network::HitsWorkspace::solve(const campion::graph::Graph& graph, campion::network::HitsOptions options) {
    auto result = campion::network::capi::campion_network_HitsWorkspace_solve_undirected(this->AsFFI(),
        graph.AsFFI(),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Hits>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Hits>>(std::unique_ptr<campion::network::Hits>(campion::network::Hits::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Hits>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Hits>, campion::network::NetworkError> campion::network::HitsWorkspace::solve(const campion::graph::Digraph& graph, campion::network::HitsOptions options) {
    auto result = campion::network::capi::campion_network_HitsWorkspace_solve_directed(this->AsFFI(),
        graph.AsFFI(),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Hits>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Hits>>(std::unique_ptr<campion::network::Hits>(campion::network::Hits::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Hits>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::HitsWorkspace* campion::network::HitsWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::HitsWorkspace*>(this);
}

inline campion::network::capi::HitsWorkspace* campion::network::HitsWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::HitsWorkspace*>(this);
}

inline const campion::network::HitsWorkspace* campion::network::HitsWorkspace::FromFFI(const campion::network::capi::HitsWorkspace* ptr) {
    return reinterpret_cast<const campion::network::HitsWorkspace*>(ptr);
}

inline campion::network::HitsWorkspace* campion::network::HitsWorkspace::FromFFI(campion::network::capi::HitsWorkspace* ptr) {
    return reinterpret_cast<campion::network::HitsWorkspace*>(ptr);
}

inline void campion::network::HitsWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_HitsWorkspace_destroy(reinterpret_cast<campion::network::capi::HitsWorkspace*>(ptr));
}


#endif // CAMPION_network_HitsWorkspace_HPP
