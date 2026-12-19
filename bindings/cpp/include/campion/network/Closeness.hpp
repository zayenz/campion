#ifndef CAMPION_network_Closeness_HPP
#define CAMPION_network_Closeness_HPP

#include "Closeness.d.hpp"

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

    campion::diplomat::capi::DiplomatI64View campion_network_Closeness_numerators(const campion::network::capi::Closeness* self);

    campion::diplomat::capi::DiplomatI64View campion_network_Closeness_denominators(const campion::network::capi::Closeness* self);

    campion::diplomat::capi::DiplomatF64View campion_network_Closeness_harmonic(const campion::network::capi::Closeness* self);

    typedef struct campion_network_Closeness_distance_total_result {union {uint64_t ok; }; bool is_ok;} campion_network_Closeness_distance_total_result;
    campion_network_Closeness_distance_total_result campion_network_Closeness_distance_total(const campion::network::capi::Closeness* self);

    void campion_network_Closeness_destroy(Closeness* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::network::Closeness::numerators() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Closeness_numerators(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::network::Closeness::denominators() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Closeness_denominators(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::network::Closeness::harmonic() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Closeness_harmonic(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline std::optional<uint64_t> campion::network::Closeness::distance_total() const {
    auto result = campion::network::capi::campion_network_Closeness_distance_total(this->AsFFI());
    return result.is_ok ? std::optional<uint64_t>(result.ok) : std::nullopt;
}

inline const campion::network::capi::Closeness* campion::network::Closeness::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::Closeness*>(this);
}

inline campion::network::capi::Closeness* campion::network::Closeness::AsFFI() {
    return reinterpret_cast<campion::network::capi::Closeness*>(this);
}

inline const campion::network::Closeness* campion::network::Closeness::FromFFI(const campion::network::capi::Closeness* ptr) {
    return reinterpret_cast<const campion::network::Closeness*>(ptr);
}

inline campion::network::Closeness* campion::network::Closeness::FromFFI(campion::network::capi::Closeness* ptr) {
    return reinterpret_cast<campion::network::Closeness*>(ptr);
}

inline void campion::network::Closeness::operator delete(void* ptr) {
    campion::network::capi::campion_network_Closeness_destroy(reinterpret_cast<campion::network::capi::Closeness*>(ptr));
}


#endif // CAMPION_network_Closeness_HPP
