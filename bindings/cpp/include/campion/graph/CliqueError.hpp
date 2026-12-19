#ifndef CAMPION_graph_CliqueError_HPP
#define CAMPION_graph_CliqueError_HPP

#include "CliqueError.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {

} // namespace capi
} // namespace

inline campion::graph::capi::CliqueError campion::graph::CliqueError::AsFFI() const {
    return static_cast<campion::graph::capi::CliqueError>(value);
}

inline campion::graph::CliqueError campion::graph::CliqueError::FromFFI(campion::graph::capi::CliqueError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::CliqueError_Panic:
            return static_cast<campion::graph::CliqueError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_CliqueError_HPP
