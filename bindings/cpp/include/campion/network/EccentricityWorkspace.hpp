#ifndef CAMPION_network_EccentricityWorkspace_HPP
#define CAMPION_network_EccentricityWorkspace_HPP

#include "EccentricityWorkspace.d.hpp"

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
#include "Eccentricities.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::EccentricityWorkspace* campion_network_EccentricityWorkspace_create(void);

    typedef struct campion_network_EccentricityWorkspace_solve_undirected_result {union {campion::network::capi::Eccentricities* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_EccentricityWorkspace_solve_undirected_result;
    campion_network_EccentricityWorkspace_solve_undirected_result campion_network_EccentricityWorkspace_solve_undirected(campion::network::capi::EccentricityWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionI64View weights);

    typedef struct campion_network_EccentricityWorkspace_solve_directed_result {union {campion::network::capi::Eccentricities* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_EccentricityWorkspace_solve_directed_result;
    campion_network_EccentricityWorkspace_solve_directed_result campion_network_EccentricityWorkspace_solve_directed(campion::network::capi::EccentricityWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::OptionI64View weights);

    void campion_network_EccentricityWorkspace_destroy(EccentricityWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::EccentricityWorkspace> campion::network::EccentricityWorkspace::create() {
    auto result = campion::network::capi::campion_network_EccentricityWorkspace_create();
    return std::unique_ptr<campion::network::EccentricityWorkspace>(campion::network::EccentricityWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Eccentricities>, campion::network::NetworkError> campion::network::EccentricityWorkspace::solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights) {
    auto result = campion::network::capi::campion_network_EccentricityWorkspace_solve_undirected(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Eccentricities>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Eccentricities>>(std::unique_ptr<campion::network::Eccentricities>(campion::network::Eccentricities::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Eccentricities>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Eccentricities>, campion::network::NetworkError> campion::network::EccentricityWorkspace::solve(const campion::graph::Digraph& graph, std::optional<campion::diplomat::span<const int64_t>> weights) {
    auto result = campion::network::capi::campion_network_EccentricityWorkspace_solve_directed(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Eccentricities>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Eccentricities>>(std::unique_ptr<campion::network::Eccentricities>(campion::network::Eccentricities::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Eccentricities>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::EccentricityWorkspace* campion::network::EccentricityWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::EccentricityWorkspace*>(this);
}

inline campion::network::capi::EccentricityWorkspace* campion::network::EccentricityWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::EccentricityWorkspace*>(this);
}

inline const campion::network::EccentricityWorkspace* campion::network::EccentricityWorkspace::FromFFI(const campion::network::capi::EccentricityWorkspace* ptr) {
    return reinterpret_cast<const campion::network::EccentricityWorkspace*>(ptr);
}

inline campion::network::EccentricityWorkspace* campion::network::EccentricityWorkspace::FromFFI(campion::network::capi::EccentricityWorkspace* ptr) {
    return reinterpret_cast<campion::network::EccentricityWorkspace*>(ptr);
}

inline void campion::network::EccentricityWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_EccentricityWorkspace_destroy(reinterpret_cast<campion::network::capi::EccentricityWorkspace*>(ptr));
}


#endif // CAMPION_network_EccentricityWorkspace_HPP
