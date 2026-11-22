#ifndef CAMPION_graph_ChordalOutcome_HPP
#define CAMPION_graph_ChordalOutcome_HPP

#include "ChordalOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Colouring.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    bool campion_graph_ChordalOutcome_is_chordal(const campion::graph::capi::ChordalOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_ChordalOutcome_order(const campion::graph::capi::ChordalOutcome* self);

    const campion::graph::capi::Colouring* campion_graph_ChordalOutcome_colouring(const campion::graph::capi::ChordalOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_ChordalOutcome_independent_set(const campion::graph::capi::ChordalOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_ChordalOutcome_cycle(const campion::graph::capi::ChordalOutcome* self);

    void campion_graph_ChordalOutcome_destroy(ChordalOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline bool campion::graph::ChordalOutcome::is_chordal() const {
    auto result = campion::graph::capi::campion_graph_ChordalOutcome_is_chordal(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::ChordalOutcome::order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_ChordalOutcome_order(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::Colouring& campion::graph::ChordalOutcome::colouring() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_ChordalOutcome_colouring(this->AsFFI());
    return *campion::graph::Colouring::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::graph::ChordalOutcome::independent_set() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_ChordalOutcome_independent_set(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::ChordalOutcome::cycle() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_ChordalOutcome_cycle(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::ChordalOutcome* campion::graph::ChordalOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::ChordalOutcome*>(this);
}

inline campion::graph::capi::ChordalOutcome* campion::graph::ChordalOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::ChordalOutcome*>(this);
}

inline const campion::graph::ChordalOutcome* campion::graph::ChordalOutcome::FromFFI(const campion::graph::capi::ChordalOutcome* ptr) {
    return reinterpret_cast<const campion::graph::ChordalOutcome*>(ptr);
}

inline campion::graph::ChordalOutcome* campion::graph::ChordalOutcome::FromFFI(campion::graph::capi::ChordalOutcome* ptr) {
    return reinterpret_cast<campion::graph::ChordalOutcome*>(ptr);
}

inline void campion::graph::ChordalOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_ChordalOutcome_destroy(reinterpret_cast<campion::graph::capi::ChordalOutcome*>(ptr));
}


#endif // CAMPION_graph_ChordalOutcome_HPP
