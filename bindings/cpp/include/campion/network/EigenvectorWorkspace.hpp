#ifndef CAMPION_network_EigenvectorWorkspace_HPP
#define CAMPION_network_EigenvectorWorkspace_HPP

#include "EigenvectorWorkspace.d.hpp"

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
#include "Eigenvector.hpp"
#include "EigenvectorOptions.hpp"
#include "NetworkError.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::network::capi::EigenvectorWorkspace* campion_network_EigenvectorWorkspace_create(void);

    typedef struct campion_network_EigenvectorWorkspace_solve_result {union {campion::network::capi::Eigenvector* ok; campion::network::capi::NetworkError err;}; bool is_ok;} campion_network_EigenvectorWorkspace_solve_result;
    campion_network_EigenvectorWorkspace_solve_result campion_network_EigenvectorWorkspace_solve(campion::network::capi::EigenvectorWorkspace* self, const campion::graph::capi::Graph* graph, campion::network::capi::EigenvectorOptions options);

    void campion_network_EigenvectorWorkspace_destroy(EigenvectorWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::network::EigenvectorWorkspace> campion::network::EigenvectorWorkspace::create() {
    auto result = campion::network::capi::campion_network_EigenvectorWorkspace_create();
    return std::unique_ptr<campion::network::EigenvectorWorkspace>(campion::network::EigenvectorWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::unique_ptr<campion::network::Eigenvector>, campion::network::NetworkError> campion::network::EigenvectorWorkspace::solve(const campion::graph::Graph& graph, campion::network::EigenvectorOptions options) {
    auto result = campion::network::capi::campion_network_EigenvectorWorkspace_solve(this->AsFFI(),
        graph.AsFFI(),
        options.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::network::Eigenvector>, campion::network::NetworkError>(campion::diplomat::Ok<std::unique_ptr<campion::network::Eigenvector>>(std::unique_ptr<campion::network::Eigenvector>(campion::network::Eigenvector::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::network::Eigenvector>, campion::network::NetworkError>(campion::diplomat::Err<campion::network::NetworkError>(campion::network::NetworkError::FromFFI(result.err)));
}

inline const campion::network::capi::EigenvectorWorkspace* campion::network::EigenvectorWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::EigenvectorWorkspace*>(this);
}

inline campion::network::capi::EigenvectorWorkspace* campion::network::EigenvectorWorkspace::AsFFI() {
    return reinterpret_cast<campion::network::capi::EigenvectorWorkspace*>(this);
}

inline const campion::network::EigenvectorWorkspace* campion::network::EigenvectorWorkspace::FromFFI(const campion::network::capi::EigenvectorWorkspace* ptr) {
    return reinterpret_cast<const campion::network::EigenvectorWorkspace*>(ptr);
}

inline campion::network::EigenvectorWorkspace* campion::network::EigenvectorWorkspace::FromFFI(campion::network::capi::EigenvectorWorkspace* ptr) {
    return reinterpret_cast<campion::network::EigenvectorWorkspace*>(ptr);
}

inline void campion::network::EigenvectorWorkspace::operator delete(void* ptr) {
    campion::network::capi::campion_network_EigenvectorWorkspace_destroy(reinterpret_cast<campion::network::capi::EigenvectorWorkspace*>(ptr));
}


#endif // CAMPION_network_EigenvectorWorkspace_HPP
