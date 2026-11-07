#ifndef CAMPION_graph_Float64PerfectMatchingOutcome_HPP
#define CAMPION_graph_Float64PerfectMatchingOutcome_HPP

#include "Float64PerfectMatchingOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Float64Duals.hpp"
#include "PerfectMatchingStatus.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::PerfectMatchingStatus campion_graph_Float64PerfectMatchingOutcome_status(const campion::graph::capi::Float64PerfectMatchingOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_Float64PerfectMatchingOutcome_mates(const campion::graph::capi::Float64PerfectMatchingOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64PerfectMatchingOutcome_edges(const campion::graph::capi::Float64PerfectMatchingOutcome* self);

    double campion_graph_Float64PerfectMatchingOutcome_weight(const campion::graph::capi::Float64PerfectMatchingOutcome* self);

    campion::graph::capi::Float64Duals* campion_graph_Float64PerfectMatchingOutcome_duals(const campion::graph::capi::Float64PerfectMatchingOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64PerfectMatchingOutcome_barrier(const campion::graph::capi::Float64PerfectMatchingOutcome* self);

    void campion_graph_Float64PerfectMatchingOutcome_destroy(Float64PerfectMatchingOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::PerfectMatchingStatus campion::graph::Float64PerfectMatchingOutcome::status() const {
    auto result = campion::graph::capi::campion_graph_Float64PerfectMatchingOutcome_status(this->AsFFI());
    return campion::graph::PerfectMatchingStatus::FromFFI(result);
}

inline campion::diplomat::span<const int64_t> campion::graph::Float64PerfectMatchingOutcome::mates() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64PerfectMatchingOutcome_mates(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64PerfectMatchingOutcome::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64PerfectMatchingOutcome_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline double campion::graph::Float64PerfectMatchingOutcome::weight() const {
    auto result = campion::graph::capi::campion_graph_Float64PerfectMatchingOutcome_weight(this->AsFFI());
    return result;
}

inline std::unique_ptr<campion::graph::Float64Duals> campion::graph::Float64PerfectMatchingOutcome::duals() const {
    auto result = campion::graph::capi::campion_graph_Float64PerfectMatchingOutcome_duals(this->AsFFI());
    return std::unique_ptr<campion::graph::Float64Duals>(campion::graph::Float64Duals::FromFFI(result));
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64PerfectMatchingOutcome::barrier() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64PerfectMatchingOutcome_barrier(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Float64PerfectMatchingOutcome* campion::graph::Float64PerfectMatchingOutcome::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64PerfectMatchingOutcome*>(this);
}

inline campion::graph::capi::Float64PerfectMatchingOutcome* campion::graph::Float64PerfectMatchingOutcome::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64PerfectMatchingOutcome*>(this);
}

inline const campion::graph::Float64PerfectMatchingOutcome* campion::graph::Float64PerfectMatchingOutcome::FromFFI(const campion::graph::capi::Float64PerfectMatchingOutcome* ptr) {
    return reinterpret_cast<const campion::graph::Float64PerfectMatchingOutcome*>(ptr);
}

inline campion::graph::Float64PerfectMatchingOutcome* campion::graph::Float64PerfectMatchingOutcome::FromFFI(campion::graph::capi::Float64PerfectMatchingOutcome* ptr) {
    return reinterpret_cast<campion::graph::Float64PerfectMatchingOutcome*>(ptr);
}

inline void campion::graph::Float64PerfectMatchingOutcome::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64PerfectMatchingOutcome_destroy(reinterpret_cast<campion::graph::capi::Float64PerfectMatchingOutcome*>(ptr));
}


#endif // CAMPION_graph_Float64PerfectMatchingOutcome_HPP
