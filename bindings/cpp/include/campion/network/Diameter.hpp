#ifndef CAMPION_network_Diameter_HPP
#define CAMPION_network_Diameter_HPP

#include "Diameter.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "NodePair.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    uint64_t campion_network_Diameter_length(const campion::network::capi::Diameter* self);

    campion::network::capi::NodePair campion_network_Diameter_witness(const campion::network::capi::Diameter* self);

    void campion_network_Diameter_destroy(Diameter* self);

    } // extern "C"
} // namespace capi
} // namespace

inline uint64_t campion::network::Diameter::length() const {
    auto result = campion::network::capi::campion_network_Diameter_length(this->AsFFI());
    return result;
}

inline campion::network::NodePair campion::network::Diameter::witness() const {
    auto result = campion::network::capi::campion_network_Diameter_witness(this->AsFFI());
    return campion::network::NodePair::FromFFI(result);
}

inline const campion::network::capi::Diameter* campion::network::Diameter::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::Diameter*>(this);
}

inline campion::network::capi::Diameter* campion::network::Diameter::AsFFI() {
    return reinterpret_cast<campion::network::capi::Diameter*>(this);
}

inline const campion::network::Diameter* campion::network::Diameter::FromFFI(const campion::network::capi::Diameter* ptr) {
    return reinterpret_cast<const campion::network::Diameter*>(ptr);
}

inline campion::network::Diameter* campion::network::Diameter::FromFFI(campion::network::capi::Diameter* ptr) {
    return reinterpret_cast<campion::network::Diameter*>(ptr);
}

inline void campion::network::Diameter::operator delete(void* ptr) {
    campion::network::capi::campion_network_Diameter_destroy(reinterpret_cast<campion::network::capi::Diameter*>(ptr));
}


#endif // CAMPION_network_Diameter_HPP
