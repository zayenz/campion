#ifndef CAMPION_pbqp_ParallelHbfs_HPP
#define CAMPION_pbqp_ParallelHbfs_HPP

#include "ParallelHbfs.d.hpp"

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


inline campion::pbqp::capi::ParallelHbfs campion::pbqp::ParallelHbfs::AsFFI() const {
    return campion::pbqp::capi::ParallelHbfs {
        /* .threads = */ threads,
    };
}

inline campion::pbqp::ParallelHbfs campion::pbqp::ParallelHbfs::FromFFI(campion::pbqp::capi::ParallelHbfs c_struct) {
    return campion::pbqp::ParallelHbfs {
        /* .threads = */ c_struct.threads,
    };
}


#endif // CAMPION_pbqp_ParallelHbfs_HPP
