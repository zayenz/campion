#ifndef CAMPION_network_LeidenWorkspace_HPP
#define CAMPION_network_LeidenWorkspace_HPP

#include "LeidenWorkspace.d.hpp"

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
#include "LeidenOptions.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::LeidenWorkspace* campion_network_LeidenWorkspace_create(void);

    typedef struct campion_network_LeidenWorkspace_solve_result {union {campion::network::capi::Communities* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_LeidenWorkspace_solve_result;
    campion_network_LeidenWorkspace_solve_result campion_network_LeidenWorkspace_solve(campion::network::capi::LeidenWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionI64View weights, campion::network::capi::LeidenOptions options);

    void campion_network_LeidenWorkspace_destroy(LeidenWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::LeidenWorkspace> campion::network::LeidenWorkspace::create() {
    auto result = campion::network::capi::campion_network_LeidenWorkspace_create();
    return std::unique_ptr<campion::network::LeidenWorkspace>(campion::network::LeidenWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Communities>, campion::network::NetworkError> campion::network::LeidenWorkspace::solve(const campion::graph::Graph& graph, std::optional<campion::diplomat::span<const int64_t>> weights, campion::network::LeidenOptions options) {
    auto result = campion::network::capi::campion_network_LeidenWorkspace_solve(this->AsFFI(),
        graph.AsFFI(),
        weights.has_value() ? (campion::diplomat::capi::OptionI64View{ { {weights.value().data(), weights.value().size()} }, true }) : (campion::diplomat::capi::OptionI64View{ {}, false }),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Communities>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Communities>>(std::unique_ptr<campion::network::Communities>(campion::network::Communities::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Communities>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::LeidenWorkspace* campion::network::LeidenWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::LeidenWorkspace*>(this);
}

inline campion::network::capi::LeidenWorkspace* campion::network::LeidenWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::LeidenWorkspace*>(this);
}

inline const campion::network::LeidenWorkspace* campion::network::LeidenWorkspace::FromFFI(const campion::network::capi::LeidenWorkspace* ptr) {
    return reinterpret_cast<const campion::network::LeidenWorkspace*>(ptr);
}

inline campion::network::LeidenWorkspace* campion::network::LeidenWorkspace::FromFFI(campion::network::capi::LeidenWorkspace* ptr) {
    return reinterpret_cast<campion::network::LeidenWorkspace*>(ptr);
}

inline void campion::network::LeidenWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_LeidenWorkspace_destroy(reinterpret_cast<campion::network::capi::LeidenWorkspace*>(ptr));
}


#endif // CAMPION_network_LeidenWorkspace_HPP
