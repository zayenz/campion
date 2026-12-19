#ifndef CAMPION_network_Hits_HPP
#define CAMPION_network_Hits_HPP

#include "Hits.d.hpp"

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

    campion::diplomat::capi::DiplomatF64View campion_network_Hits_hubs(const campion::network::capi::Hits* self);

    campion::diplomat::capi::DiplomatF64View campion_network_Hits_authorities(const campion::network::capi::Hits* self);

    double campion_network_Hits_eigenvalue(const campion::network::capi::Hits* self);

    double campion_network_Hits_hub_residual(const campion::network::capi::Hits* self);

    double campion_network_Hits_authority_residual(const campion::network::capi::Hits* self);

    uint64_t campion_network_Hits_iterations(const campion::network::capi::Hits* self);

    void campion_network_Hits_destroy(Hits* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const double> campion::network::Hits::hubs() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Hits_hubs(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::network::Hits::authorities() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Hits_authorities(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline double campion::network::Hits::eigenvalue() const {
    auto result = campion::network::capi::campion_network_Hits_eigenvalue(this->AsFFI());
    return result;
}

inline double campion::network::Hits::hub_residual() const {
    auto result = campion::network::capi::campion_network_Hits_hub_residual(this->AsFFI());
    return result;
}

inline double campion::network::Hits::authority_residual() const {
    auto result = campion::network::capi::campion_network_Hits_authority_residual(this->AsFFI());
    return result;
}

inline uint64_t campion::network::Hits::iterations() const {
    auto result = campion::network::capi::campion_network_Hits_iterations(this->AsFFI());
    return result;
}

inline const campion::network::capi::Hits* campion::network::Hits::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::Hits*>(this);
}

inline campion::network::capi::Hits* campion::network::Hits::AsFFI() {
    return reinterpret_cast<campion::network::capi::Hits*>(this);
}

inline const campion::network::Hits* campion::network::Hits::FromFFI(const campion::network::capi::Hits* ptr) {
    return reinterpret_cast<const campion::network::Hits*>(ptr);
}

inline campion::network::Hits* campion::network::Hits::FromFFI(campion::network::capi::Hits* ptr) {
    return reinterpret_cast<campion::network::Hits*>(ptr);
}

inline void campion::network::Hits::operator delete(void* ptr) {
    campion::network::capi::campion_network_Hits_destroy(reinterpret_cast<campion::network::capi::Hits*>(ptr));
}


#endif // CAMPION_network_Hits_HPP
