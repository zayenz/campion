#ifndef CAMPION_network_LouvainWorkspace_HPP
#define CAMPION_network_LouvainWorkspace_HPP

#include "LouvainWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "../graph/Graph.hpp"
#include "Communities.hpp"
#include "LouvainOptions.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::LouvainWorkspace* campion_network_LouvainWorkspace_create(void);

    typedef struct campion_network_LouvainWorkspace_solve_result {union {campion::network::capi::Communities* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_LouvainWorkspace_solve_result;
    campion_network_LouvainWorkspace_solve_result campion_network_LouvainWorkspace_solve(campion::network::capi::LouvainWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionI64View weights, campion::network::capi::LouvainOptions options);

    void campion_network_LouvainWorkspace_destroy(LouvainWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::LouvainWorkspace> campion::network::LouvainWorkspace::create() {
    auto result = campion::network::capi::campion_network_LouvainWorkspace_create();
    return std::unique_ptr<campion::network::LouvainWorkspace>(campion::network::LouvainWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Communities>, campion::network::NetworkError> campion::network::LouvainWorkspace::solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights, campion::network::LouvainOptions options) {
    auto result = campion::network::capi::campion_network_LouvainWorkspace_solve(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Communities>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Communities>>(std::unique_ptr<campion::network::Communities>(campion::network::Communities::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Communities>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::LouvainWorkspace* campion::network::LouvainWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::LouvainWorkspace*>(this);
}

inline campion::network::capi::LouvainWorkspace* campion::network::LouvainWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::LouvainWorkspace*>(this);
}

inline const campion::network::LouvainWorkspace* campion::network::LouvainWorkspace::FromFFI(const campion::network::capi::LouvainWorkspace* ptr) {
    return reinterpret_cast<const campion::network::LouvainWorkspace*>(ptr);
}

inline campion::network::LouvainWorkspace* campion::network::LouvainWorkspace::FromFFI(campion::network::capi::LouvainWorkspace* ptr) {
    return reinterpret_cast<campion::network::LouvainWorkspace*>(ptr);
}

inline void campion::network::LouvainWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_LouvainWorkspace_destroy(reinterpret_cast<campion::network::capi::LouvainWorkspace*>(ptr));
}


#endif // CAMPION_network_LouvainWorkspace_HPP
