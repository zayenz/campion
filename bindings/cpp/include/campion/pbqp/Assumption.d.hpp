#ifndef CAMPION_pbqp_Assumption_D_HPP
#define CAMPION_pbqp_Assumption_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "AssumptionKind.d.hpp"
namespace campion {
namespace pbqp {
class AssumptionKind;
} // namespace pbqp
} // namespace campion



namespace campion::pbqp {
namespace capi {
    struct Assumption {
      campion::pbqp::capi::AssumptionKind kind;
      size_t node;
      size_t option;
    };

    typedef struct Assumption_option {union { Assumption ok; }; bool is_ok; } Assumption_option;
    typedef struct DiplomatAssumptionView {
      const Assumption* data;
      size_t len;
    } DiplomatAssumptionView;

    typedef struct DiplomatAssumptionViewMut {
      Assumption* data;
      size_t len;
    } DiplomatAssumptionViewMut;
} // namespace capi
} // namespace


namespace campion::pbqp {
/**
 * A constraint that holds for a whole exact solve.
 */
struct Assumption {
    campion::pbqp::AssumptionKind kind;
    size_t node;
    size_t option;

    inline campion::pbqp::capi::Assumption AsFFI() const;
    inline static campion::pbqp::Assumption FromFFI(campion::pbqp::capi::Assumption c_struct);
};

} // namespace
namespace campion::diplomat {
    template<typename T>
    struct diplomat_c_span_convert<T, std::enable_if_t<std::is_same_v<T, span<const campion::pbqp::Assumption>>>> {
        using type = campion::pbqp::capi::DiplomatAssumptionView;
    };

    template<typename T>
    struct diplomat_c_span_convert<T, std::enable_if_t<std::is_same_v<T, span<campion::pbqp::Assumption>>>> {
        using type = campion::pbqp::capi::DiplomatAssumptionViewMut;
};
}
#endif // CAMPION_pbqp_Assumption_D_HPP
