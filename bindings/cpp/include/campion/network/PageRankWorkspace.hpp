#ifndef CAMPION_network_PageRankWorkspace_HPP
#define CAMPION_network_PageRankWorkspace_HPP

#include "PageRankWorkspace.d.hpp"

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
#include "NetworkError.hpp"
#include "PageRank.hpp"
#include "PageRankOptions.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::PageRankWorkspace* campion_network_PageRankWorkspace_create(void);

    typedef struct campion_network_PageRankWorkspace_solve_undirected_result {union {campion::network::capi::PageRank* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_PageRankWorkspace_solve_undirected_result;
    campion_network_PageRankWorkspace_solve_undirected_result campion_network_PageRankWorkspace_solve_undirected(campion::network::capi::PageRankWorkspace* self, const campion::graph::capi::Graph* graph, campion::network::capi::PageRankOptions options, campion::diplomat::capi::OptionF64View personalisation);

    typedef struct campion_network_PageRankWorkspace_solve_directed_result {union {campion::network::capi::PageRank* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_PageRankWorkspace_solve_directed_result;
    campion_network_PageRankWorkspace_solve_directed_result campion_network_PageRankWorkspace_solve_directed(campion::network::capi::PageRankWorkspace* self, const campion::graph::capi::Digraph* graph, campion::network::capi::PageRankOptions options, campion::diplomat::capi::OptionF64View personalisation);

    void campion_network_PageRankWorkspace_destroy(PageRankWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::PageRankWorkspace> campion::network::PageRankWorkspace::create() {
    auto result = campion::network::capi::campion_network_PageRankWorkspace_create();
    return std::unique_ptr<campion::network::PageRankWorkspace>(campion::network::PageRankWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::PageRank>, campion::network::NetworkError> campion::network::PageRankWorkspace::solve(const campion::graph::Graph& graph, campion::network::PageRankOptions options, std::optional<campion::diplomat::span<const double>> personalisation) {
    auto result = campion::network::capi::campion_network_PageRankWorkspace_solve_undirected(this->AsFFI(),
        graph.AsFFI(),
        options.AsFFI(),
        personalisation.has_value() ? (campion::diplomat::capi::OptionF64View{ { {personalisation.value().data(), personalisation.value().size()} }, true }) : (campion::diplomat::capi::OptionF64View{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::PageRank>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::PageRank>>(std::unique_ptr<campion::network::PageRank>(campion::network::PageRank::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::PageRank>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::PageRank>, campion::network::NetworkError> campion::network::PageRankWorkspace::solve(const campion::graph::Digraph& graph, campion::network::PageRankOptions options, std::optional<campion::diplomat::span<const double>> personalisation) {
    auto result = campion::network::capi::campion_network_PageRankWorkspace_solve_directed(this->AsFFI(),
        graph.AsFFI(),
        options.AsFFI(),
        personalisation.has_value() ? (campion::diplomat::capi::OptionF64View{ { {personalisation.value().data(), personalisation.value().size()} }, true }) : (campion::diplomat::capi::OptionF64View{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::PageRank>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::PageRank>>(std::unique_ptr<campion::network::PageRank>(campion::network::PageRank::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::PageRank>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::PageRankWorkspace* campion::network::PageRankWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::PageRankWorkspace*>(this);
}

inline campion::network::capi::PageRankWorkspace* campion::network::PageRankWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::PageRankWorkspace*>(this);
}

inline const campion::network::PageRankWorkspace* campion::network::PageRankWorkspace::FromFFI(const campion::network::capi::PageRankWorkspace* ptr) {
    return reinterpret_cast<const campion::network::PageRankWorkspace*>(ptr);
}

inline campion::network::PageRankWorkspace* campion::network::PageRankWorkspace::FromFFI(campion::network::capi::PageRankWorkspace* ptr) {
    return reinterpret_cast<campion::network::PageRankWorkspace*>(ptr);
}

inline void campion::network::PageRankWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_PageRankWorkspace_destroy(reinterpret_cast<campion::network::capi::PageRankWorkspace*>(ptr));
}


#endif // CAMPION_network_PageRankWorkspace_HPP
