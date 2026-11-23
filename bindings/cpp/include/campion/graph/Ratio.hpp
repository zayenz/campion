#ifndef CAMPION_graph_Ratio_HPP
#define CAMPION_graph_Ratio_HPP

#include "Ratio.d.hpp"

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


inline campion::graph::capi::Ratio campion::graph::Ratio::AsFFI() const {
    return campion::graph::capi::Ratio {
        /* .numerator = */ numerator,
        /* .denominator = */ denominator,
    };
}

inline campion::graph::Ratio campion::graph::Ratio::FromFFI(campion::graph::capi::Ratio c_struct) {
    return campion::graph::Ratio {
        /* .numerator = */ c_struct.numerator,
        /* .denominator = */ c_struct.denominator,
    };
}


#endif // CAMPION_graph_Ratio_HPP
