#ifndef CAMPION_clique_SolveError_HPP
#define CAMPION_clique_SolveError_HPP

#include "SolveError.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clique {
namespace capi {

} // namespace capi
} // namespace

inline campion::clique::capi::SolveError campion::clique::SolveError::AsFFI() const {
    return static_cast<campion::clique::capi::SolveError>(value);
}

inline campion::clique::SolveError campion::clique::SolveError::FromFFI(campion::clique::capi::SolveError c_enum) {
    switch (c_enum) {
        case campion::clique::capi::SolveError_InvalidTimeLimit:
        case campion::clique::capi::SolveError_ComponentTooLarge:
        case campion::clique::capi::SolveError_Panic:
            return static_cast<campion::clique::SolveError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_clique_SolveError_HPP
