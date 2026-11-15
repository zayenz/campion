#ifndef CAMPION_stable_matching_free_functions_HPP
#define CAMPION_stable_matching_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Objective.hpp"
#include "OptimalMatching.hpp"
#include "Roommates.hpp"
#include "RoommatesOutcome.hpp"
#include "SolveError.hpp"
#include "TwoSided.hpp"
#include "TwoSidedMatching.hpp"


namespace campion::stable_matching {
namespace capi {
    extern "C" {

    typedef struct campion_stable_matching_gale_shapley_result {union {campion::stable_matching::capi::TwoSidedMatching* ok; campion::stable_matching::capi::SolveError err;}; bool is_ok;} campion_stable_matching_gale_shapley_result;
    campion_stable_matching_gale_shapley_result campion_stable_matching_gale_shapley(const campion::stable_matching::capi::TwoSided* instance);

    typedef struct campion_stable_matching_irving_result {union {campion::stable_matching::capi::RoommatesOutcome* ok; campion::stable_matching::capi::SolveError err;}; bool is_ok;} campion_stable_matching_irving_result;
    campion_stable_matching_irving_result campion_stable_matching_irving(const campion::stable_matching::capi::Roommates* instance);

    typedef struct campion_stable_matching_optimal_result {union {campion::stable_matching::capi::OptimalMatching* ok; campion::stable_matching::capi::SolveError err;}; bool is_ok;} campion_stable_matching_optimal_result;
    campion_stable_matching_optimal_result campion_stable_matching_optimal(const campion::stable_matching::capi::TwoSided* instance, campion::stable_matching::capi::Objective objective);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::stable_matching {

inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSidedMatching>, campion::stable_matching::SolveError> gale_shapley(const campion::stable_matching::TwoSided& instance) {
    auto result = campion::stable_matching::capi::campion_stable_matching_gale_shapley(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSidedMatching>, campion::stable_matching::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::stable_matching::TwoSidedMatching>>(std::unique_ptr<campion::stable_matching::TwoSidedMatching>(campion::stable_matching::TwoSidedMatching::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::stable_matching::TwoSidedMatching>, campion::stable_matching::SolveError>(campion::diplomat::Err<campion::stable_matching::SolveError>(campion::stable_matching::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::RoommatesOutcome>, campion::stable_matching::SolveError> irving(const campion::stable_matching::Roommates& instance) {
    auto result = campion::stable_matching::capi::campion_stable_matching_irving(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::stable_matching::RoommatesOutcome>, campion::stable_matching::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::stable_matching::RoommatesOutcome>>(std::unique_ptr<campion::stable_matching::RoommatesOutcome>(campion::stable_matching::RoommatesOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::stable_matching::RoommatesOutcome>, campion::stable_matching::SolveError>(campion::diplomat::Err<campion::stable_matching::SolveError>(campion::stable_matching::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::stable_matching::OptimalMatching>, campion::stable_matching::SolveError> optimal(const campion::stable_matching::TwoSided& instance, campion::stable_matching::Objective objective) {
    auto result = campion::stable_matching::capi::campion_stable_matching_optimal(instance.AsFFI(),
        objective.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::stable_matching::OptimalMatching>, campion::stable_matching::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::stable_matching::OptimalMatching>>(std::unique_ptr<campion::stable_matching::OptimalMatching>(campion::stable_matching::OptimalMatching::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::stable_matching::OptimalMatching>, campion::stable_matching::SolveError>(campion::diplomat::Err<campion::stable_matching::SolveError>(campion::stable_matching::SolveError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_stable_matching_free_functions_HPP
