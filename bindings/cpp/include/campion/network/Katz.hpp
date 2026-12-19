#ifndef CAMPION_network_Katz_HPP
#define CAMPION_network_Katz_HPP

#include "Katz.d.hpp"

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

    campion::diplomat::capi::DiplomatF64View campion_network_Katz_scores(const campion::network::capi::Katz* self);

    uint64_t campion_network_Katz_iterations(const campion::network::capi::Katz* self);

    double campion_network_Katz_residual(const campion::network::capi::Katz* self);

    typedef struct campion_network_Katz_error_bound_result {union {double ok; }; bool is_ok;} campion_network_Katz_error_bound_result;
    campion_network_Katz_error_bound_result campion_network_Katz_error_bound(const campion::network::capi::Katz* self);

    void campion_network_Katz_destroy(Katz* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const double> campion::network::Katz::scores() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Katz_scores(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline uint64_t campion::network::Katz::iterations() const {
    auto result = campion::network::capi::campion_network_Katz_iterations(this->AsFFI());
    return result;
}

inline double campion::network::Katz::residual() const {
    auto result = campion::network::capi::campion_network_Katz_residual(this->AsFFI());
    return result;
}

inline std::optional<double> campion::network::Katz::error_bound() const {
    auto result = campion::network::capi::campion_network_Katz_error_bound(this->AsFFI());
    return result.is_ok ? std::optional<double>(result.ok) : std::nullopt;
}

inline const campion::network::capi::Katz* campion::network::Katz::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::Katz*>(this);
}

inline campion::network::capi::Katz* campion::network::Katz::AsFFI() {
    return reinterpret_cast<campion::network::capi::Katz*>(this);
}

inline const campion::network::Katz* campion::network::Katz::FromFFI(const campion::network::capi::Katz* ptr) {
    return reinterpret_cast<const campion::network::Katz*>(ptr);
}

inline campion::network::Katz* campion::network::Katz::FromFFI(campion::network::capi::Katz* ptr) {
    return reinterpret_cast<campion::network::Katz*>(ptr);
}

inline void campion::network::Katz::operator delete(void* ptr) {
    campion::network::capi::campion_network_Katz_destroy(reinterpret_cast<campion::network::capi::Katz*>(ptr));
}


#endif // CAMPION_network_Katz_HPP
