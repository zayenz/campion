#ifndef CAMPION_network_PageRank_HPP
#define CAMPION_network_PageRank_HPP

#include "PageRank.d.hpp"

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

    campion::diplomat::capi::DiplomatF64View campion_network_PageRank_scores(const campion::network::capi::PageRank* self);

    uint64_t campion_network_PageRank_iterations(const campion::network::capi::PageRank* self);

    double campion_network_PageRank_residual(const campion::network::capi::PageRank* self);

    double campion_network_PageRank_error_bound(const campion::network::capi::PageRank* self);

    bool campion_network_PageRank_converged(const campion::network::capi::PageRank* self);

    void campion_network_PageRank_destroy(PageRank* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const double> campion::network::PageRank::scores() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_PageRank_scores(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline uint64_t campion::network::PageRank::iterations() const {
    auto result = campion::network::capi::campion_network_PageRank_iterations(this->AsFFI());
    return result;
}

inline double campion::network::PageRank::residual() const {
    auto result = campion::network::capi::campion_network_PageRank_residual(this->AsFFI());
    return result;
}

inline double campion::network::PageRank::error_bound() const {
    auto result = campion::network::capi::campion_network_PageRank_error_bound(this->AsFFI());
    return result;
}

inline bool campion::network::PageRank::converged() const {
    auto result = campion::network::capi::campion_network_PageRank_converged(this->AsFFI());
    return result;
}

inline const campion::network::capi::PageRank* campion::network::PageRank::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::PageRank*>(this);
}

inline campion::network::capi::PageRank* campion::network::PageRank::AsFFI() {
    return reinterpret_cast<campion::network::capi::PageRank*>(this);
}

inline const campion::network::PageRank* campion::network::PageRank::FromFFI(const campion::network::capi::PageRank* ptr) {
    return reinterpret_cast<const campion::network::PageRank*>(ptr);
}

inline campion::network::PageRank* campion::network::PageRank::FromFFI(campion::network::capi::PageRank* ptr) {
    return reinterpret_cast<campion::network::PageRank*>(ptr);
}

inline void campion::network::PageRank::operator delete(void* ptr) {
    campion::network::capi::campion_network_PageRank_destroy(reinterpret_cast<campion::network::capi::PageRank*>(ptr));
}


#endif // CAMPION_network_PageRank_HPP
