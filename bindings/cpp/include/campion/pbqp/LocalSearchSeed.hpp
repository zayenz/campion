#ifndef CAMPION_pbqp_LocalSearchSeed_HPP
#define CAMPION_pbqp_LocalSearchSeed_HPP

#include "LocalSearchSeed.d.hpp"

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


inline campion::pbqp::capi::LocalSearchSeed campion::pbqp::LocalSearchSeed::AsFFI() const {
    return campion::pbqp::capi::LocalSearchSeed {
        /* .moves = */ moves,
    };
}

inline campion::pbqp::LocalSearchSeed campion::pbqp::LocalSearchSeed::FromFFI(campion::pbqp::capi::LocalSearchSeed c_struct) {
    return campion::pbqp::LocalSearchSeed {
        /* .moves = */ c_struct.moves,
    };
}


#endif // CAMPION_pbqp_LocalSearchSeed_HPP
