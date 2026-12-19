#ifndef CAMPION_network_Communities_HPP
#define CAMPION_network_Communities_HPP

#include "Communities.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "../graph/Ratio.hpp"


namespace campion::network {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatUsizeView campion_network_Communities_labels(const campion::network::capi::Communities* self);

    campion::graph::capi::Ratio campion_network_Communities_quality(const campion::network::capi::Communities* self);

    void campion_network_Communities_destroy(Communities* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::network::Communities::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::network::capi::campion_network_Communities_labels(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::graph::Ratio campion::network::Communities::quality() const {
    auto result = campion::network::capi::campion_network_Communities_quality(this->AsFFI());
    return campion::graph::Ratio::FromFFI(result);
}

inline const campion::network::capi::Communities* campion::network::Communities::AsFFI() const {
    return reinterpret_cast<const campion::network::capi::Communities*>(this);
}

inline campion::network::capi::Communities* campion::network::Communities::AsFFI() {
    return reinterpret_cast<campion::network::capi::Communities*>(this);
}

inline const campion::network::Communities* campion::network::Communities::FromFFI(const campion::network::capi::Communities* ptr) {
    return reinterpret_cast<const campion::network::Communities*>(ptr);
}

inline campion::network::Communities* campion::network::Communities::FromFFI(campion::network::capi::Communities* ptr) {
    return reinterpret_cast<campion::network::Communities*>(ptr);
}

inline void campion::network::Communities::operator delete(void* ptr) {
    campion::network::capi::campion_network_Communities_destroy(reinterpret_cast<campion::network::capi::Communities*>(ptr));
}


#endif // CAMPION_network_Communities_HPP
