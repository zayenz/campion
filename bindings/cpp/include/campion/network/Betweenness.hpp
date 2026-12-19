#ifndef CAMPION_network_Betweenness_HPP
#define CAMPION_network_Betweenness_HPP

#include "Betweenness.d.hpp"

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

    campion::diplomat::capi::DiplomatF64View campion_network_Betweenness_per_node(const campion::network::capi::Betweenness* self);

    campion::diplomat::capi::DiplomatF64View campion_network_Betweenness_per_edge(const campion::network::capi::Betweenness* self);

    double campion_network_Betweenness_maximum(const campion::network::capi::Betweenness* self);

    void campion_network_Betweenness_destroy(Betweenness* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const double> campion::network::Betweenness::per_node() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Betweenness_per_node(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::network::Betweenness::per_edge() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Betweenness_per_edge(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline double campion::network::Betweenness::maximum() const {
    auto result = campion::network::capi::campion_network_Betweenness_maximum(this->AsFFI());
    return result;
}

inline const campion::network::capi::Betweenness* campion::network::Betweenness::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::Betweenness*>(this);
}

inline campion::network::capi::Betweenness* campion::network::Betweenness::AsFFI() {
    return reinterpret_cast<campion::network::capi::Betweenness*>(this);
}

inline const campion::network::Betweenness* campion::network::Betweenness::FromFFI(const campion::network::capi::Betweenness* ptr) {
    return reinterpret_cast<const campion::network::Betweenness*>(ptr);
}

inline campion::network::Betweenness* campion::network::Betweenness::FromFFI(campion::network::capi::Betweenness* ptr) {
    return reinterpret_cast<campion::network::Betweenness*>(ptr);
}

inline void campion::network::Betweenness::operator delete(void* ptr) {
    campion::network::capi::campion_network_Betweenness_destroy(reinterpret_cast<campion::network::capi::Betweenness*>(ptr));
}


#endif // CAMPION_network_Betweenness_HPP
