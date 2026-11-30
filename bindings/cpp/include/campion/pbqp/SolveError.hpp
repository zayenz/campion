#ifndef CAMPION_pbqp_SolveError_HPP
#define CAMPION_pbqp_SolveError_HPP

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


namespace campion::pbqp {
namespace capi {

} // namespace capi
} // namespace

inline campion::pbqp::capi::SolveError campion::pbqp::SolveError::AsFFI() const {
    return static_cast<campion::pbqp::capi::SolveError>(value);
}

inline campion::pbqp::SolveError campion::pbqp::SolveError::FromFFI(campion::pbqp::capi::SolveError c_enum) {
    switch (c_enum) {
        case campion::pbqp::capi::SolveError_TooManyAssignments:
        case campion::pbqp::capi::SolveError_InvalidTimeLimit:
        case campion::pbqp::capi::SolveError_InvalidAssumption:
        case campion::pbqp::capi::SolveError_InvalidWarmStart:
        case campion::pbqp::capi::SolveError_WarmStartOutsideAssumption:
        case campion::pbqp::capi::SolveError_InexactCosts:
        case campion::pbqp::capi::SolveError_Io:
        case campion::pbqp::capi::SolveError_SameProofFile:
        case campion::pbqp::capi::SolveError_InvalidMoves:
        case campion::pbqp::capi::SolveError_InvalidThreads:
        case campion::pbqp::capi::SolveError_Panic:
            return static_cast<campion::pbqp::SolveError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_pbqp_SolveError_HPP
