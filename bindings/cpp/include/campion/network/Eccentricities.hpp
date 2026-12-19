#ifndef CAMPION_network_Eccentricities_HPP
#define CAMPION_network_Eccentricities_HPP

#include "Eccentricities.d.hpp"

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

    campion::diplomat::capi::DiplomatU64View campion_network_Eccentricities_per_node(const campion::network::capi::Eccentricities* self);

    typedef struct campion_network_Eccentricities_radius_result {union {uint64_t ok; }; bool is_ok;} campion_network_Eccentricities_radius_result;
    campion_network_Eccentricities_radius_result campion_network_Eccentricities_radius(const campion::network::capi::Eccentricities* self);

    typedef struct campion_network_Eccentricities_diameter_result {union {uint64_t ok; }; bool is_ok;} campion_network_Eccentricities_diameter_result;
    campion_network_Eccentricities_diameter_result campion_network_Eccentricities_diameter(const campion::network::capi::Eccentricities* self);

    campion::diplomat::capi::DiplomatU32View campion_network_Eccentricities_centre(const campion::network::capi::Eccentricities* self);

    campion::diplomat::capi::DiplomatU32View campion_network_Eccentricities_periphery(const campion::network::capi::Eccentricities* self);

    void campion_network_Eccentricities_destroy(Eccentricities* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint64_t> campion::network::Eccentricities::per_node() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Eccentricities_per_node(this->AsFFI());
    return campion::diplomat::span<const uint64_t>(result.data, result.len);
}

inline std::optional<uint64_t> campion::network::Eccentricities::radius() const {
    auto result = campion::network::capi::campion_network_Eccentricities_radius(this->AsFFI());
    return result.is_ok ? std::optional<uint64_t>(result.ok) : std::nullopt;
}

inline std::optional<uint64_t> campion::network::Eccentricities::diameter() const {
    auto result = campion::network::capi::campion_network_Eccentricities_diameter(this->AsFFI());
    return result.is_ok ? std::optional<uint64_t>(result.ok) : std::nullopt;
}

inline campion::diplomat::span<const uint32_t> campion::network::Eccentricities::centre() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Eccentricities_centre(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::network::Eccentricities::periphery() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Eccentricities_periphery(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::network::capi::Eccentricities* campion::network::Eccentricities::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::Eccentricities*>(this);
}

inline campion::network::capi::Eccentricities* campion::network::Eccentricities::AsFFI() {
    return reinterpret_cast<campion::network::capi::Eccentricities*>(this);
}

inline const campion::network::Eccentricities* campion::network::Eccentricities::FromFFI(const campion::network::capi::Eccentricities* ptr) {
    return reinterpret_cast<const campion::network::Eccentricities*>(ptr);
}

inline campion::network::Eccentricities* campion::network::Eccentricities::FromFFI(campion::network::capi::Eccentricities* ptr) {
    return reinterpret_cast<campion::network::Eccentricities*>(ptr);
}

inline void campion::network::Eccentricities::operator delete(void* ptr) {
    campion::network::capi::campion_network_Eccentricities_destroy(reinterpret_cast<campion::network::capi::Eccentricities*>(ptr));
}


#endif // CAMPION_network_Eccentricities_HPP
