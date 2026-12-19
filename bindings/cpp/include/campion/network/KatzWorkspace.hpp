#ifndef CAMPION_network_KatzWorkspace_HPP
#define CAMPION_network_KatzWorkspace_HPP

#include "KatzWorkspace.d.hpp"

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
#include "Katz.hpp"
#include "KatzOptions.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::KatzWorkspace* campion_network_KatzWorkspace_create(void);

    typedef struct campion_network_KatzWorkspace_solve_undirected_result {union {campion::network::capi::Katz* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_KatzWorkspace_solve_undirected_result;
    campion_network_KatzWorkspace_solve_undirected_result campion_network_KatzWorkspace_solve_undirected(campion::network::capi::KatzWorkspace* self, const campion::graph::capi::Graph* graph, campion::network::capi::KatzOptions options);

    typedef struct campion_network_KatzWorkspace_solve_directed_result {union {campion::network::capi::Katz* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_KatzWorkspace_solve_directed_result;
    campion_network_KatzWorkspace_solve_directed_result campion_network_KatzWorkspace_solve_directed(campion::network::capi::KatzWorkspace* self, const campion::graph::capi::Digraph* graph, campion::network::capi::KatzOptions options);

    void campion_network_KatzWorkspace_destroy(KatzWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::KatzWorkspace> campion::network::KatzWorkspace::create() {
    auto result = campion::network::capi::campion_network_KatzWorkspace_create();
    return std::unique_ptr<campion::network::KatzWorkspace>(campion::network::KatzWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Katz>, campion::network::NetworkError> campion::network::KatzWorkspace::solve(const campion::graph::Graph& graph, campion::network::KatzOptions options) {
    auto result = campion::network::capi::campion_network_KatzWorkspace_solve_undirected(this->AsFFI(),
        graph.AsFFI(),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Katz>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Katz>>(std::unique_ptr<campion::network::Katz>(campion::network::Katz::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Katz>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Katz>, campion::network::NetworkError> campion::network::KatzWorkspace::solve(const campion::graph::Digraph& graph, campion::network::KatzOptions options) {
    auto result = campion::network::capi::campion_network_KatzWorkspace_solve_directed(this->AsFFI(),
        graph.AsFFI(),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Katz>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Katz>>(std::unique_ptr<campion::network::Katz>(campion::network::Katz::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Katz>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::KatzWorkspace* campion::network::KatzWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::KatzWorkspace*>(this);
}

inline campion::network::capi::KatzWorkspace* campion::network::KatzWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::KatzWorkspace*>(this);
}

inline const campion::network::KatzWorkspace* campion::network::KatzWorkspace::FromFFI(const campion::network::capi::KatzWorkspace* ptr) {
    return reinterpret_cast<const campion::network::KatzWorkspace*>(ptr);
}

inline campion::network::KatzWorkspace* campion::network::KatzWorkspace::FromFFI(campion::network::capi::KatzWorkspace* ptr) {
    return reinterpret_cast<campion::network::KatzWorkspace*>(ptr);
}

inline void campion::network::KatzWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_KatzWorkspace_destroy(reinterpret_cast<campion::network::capi::KatzWorkspace*>(ptr));
}


#endif // CAMPION_network_KatzWorkspace_HPP
