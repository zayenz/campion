#ifndef CAMPION_network_Eigenvector_HPP
#define CAMPION_network_Eigenvector_HPP

#include "Eigenvector.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatF64View campion_network_Eigenvector_scores(const campion::network::capi::Eigenvector* self);

    double campion_network_Eigenvector_eigenvalue(const campion::network::capi::Eigenvector* self);

    double campion_network_Eigenvector_residual(const campion::network::capi::Eigenvector* self);

    uint64_t campion_network_Eigenvector_iterations(const campion::network::capi::Eigenvector* self);

    bool campion_network_Eigenvector_converged(const campion::network::capi::Eigenvector* self);

    void campion_network_Eigenvector_destroy(Eigenvector* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const double> campion::network::Eigenvector::scores() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Eigenvector_scores(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline double campion::network::Eigenvector::eigenvalue() const {
    auto result = campion::network::capi::campion_network_Eigenvector_eigenvalue(this->AsFFI());
    return result;
}

inline double campion::network::Eigenvector::residual() const {
    auto result = campion::network::capi::campion_network_Eigenvector_residual(this->AsFFI());
    return result;
}

inline uint64_t campion::network::Eigenvector::iterations() const {
    auto result = campion::network::capi::campion_network_Eigenvector_iterations(this->AsFFI());
    return result;
}

inline bool campion::network::Eigenvector::converged() const {
    auto result = campion::network::capi::campion_network_Eigenvector_converged(this->AsFFI());
    return result;
}

inline const campion::network::capi::Eigenvector* campion::network::Eigenvector::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::Eigenvector*>(this);
}

inline campion::network::capi::Eigenvector* campion::network::Eigenvector::AsFFI() {
    return reinterpret_cast<campion::network::capi::Eigenvector*>(this);
}

inline const campion::network::Eigenvector* campion::network::Eigenvector::FromFFI(const campion::network::capi::Eigenvector* ptr) {
    return reinterpret_cast<const campion::network::Eigenvector*>(ptr);
}

inline campion::network::Eigenvector* campion::network::Eigenvector::FromFFI(campion::network::capi::Eigenvector* ptr) {
    return reinterpret_cast<campion::network::Eigenvector*>(ptr);
}

inline void campion::network::Eigenvector::operator delete(void* ptr) {
    campion::network::capi::campion_network_Eigenvector_destroy(reinterpret_cast<campion::network::capi::Eigenvector*>(ptr));
}


#endif // CAMPION_network_Eigenvector_HPP
