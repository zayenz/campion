#ifndef CAMPION_clique_Outcome_HPP
#define CAMPION_clique_Outcome_HPP

#include "Outcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "Direction.hpp"
#include "Statistics.hpp"
#include "Status.hpp"
#include "../diplomat_runtime.hpp"


namespace campion::clique {
namespace capi {
    extern "C" {

    campion::clique::capi::Status campion_clique_Outcome_status(const campion::clique::capi::Outcome* self);

    campion::diplomat::capi::DiplomatU32View campion_clique_Outcome_nodes(const campion::clique::capi::Outcome* self);

    typedef struct campion_clique_Outcome_bound_result {union {int64_t ok; }; bool is_ok;} campion_clique_Outcome_bound_result;
    campion_clique_Outcome_bound_result campion_clique_Outcome_bound(const campion::clique::capi::Outcome* self);

    campion::clique::capi::Direction campion_clique_Outcome_direction(const campion::clique::capi::Outcome* self);

    campion::clique::capi::Statistics campion_clique_Outcome_statistics(const campion::clique::capi::Outcome* self);

    void campion_clique_Outcome_destroy(Outcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::clique::Status campion::clique::Outcome::status() const {
    auto result = campion::clique::capi::campion_clique_Outcome_status(this->AsFFI());
    return campion::clique::Status::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::clique::Outcome::nodes() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::clique::capi::campion_clique_Outcome_nodes(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline std::optional<int64_t> campion::clique::Outcome::bound() const {
    auto result = campion::clique::capi::campion_clique_Outcome_bound(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline campion::clique::Direction campion::clique::Outcome::direction() const {
    auto result = campion::clique::capi::campion_clique_Outcome_direction(this->AsFFI());
    return campion::clique::Direction::FromFFI(result);
}

inline campion::clique::Statistics campion::clique::Outcome::statistics() const {
    auto result = campion::clique::capi::campion_clique_Outcome_statistics(this->AsFFI());
    return campion::clique::Statistics::FromFFI(result);
}

inline const campion::clique::capi::Outcome* campion::clique::Outcome::AsFFI() const {
    return reinterpret_cast<const campion::clique::capi::Outcome*>(this);
}

inline campion::clique::capi::Outcome* campion::clique::Outcome::AsFFI() {
    return reinterpret_cast<campion::clique::capi::Outcome*>(this);
}

inline const campion::clique::Outcome* campion::clique::Outcome::FromFFI(const campion::clique::capi::Outcome* ptr) {
    return reinterpret_cast<const campion::clique::Outcome*>(ptr);
}

inline campion::clique::Outcome* campion::clique::Outcome::FromFFI(campion::clique::capi::Outcome* ptr) {
    return reinterpret_cast<campion::clique::Outcome*>(ptr);
}

inline void campion::clique::Outcome::operator delete(void* ptr) {
    campion::clique::capi::campion_clique_Outcome_destroy(reinterpret_cast<campion::clique::capi::Outcome*>(ptr));
}


#endif // CAMPION_clique_Outcome_HPP
