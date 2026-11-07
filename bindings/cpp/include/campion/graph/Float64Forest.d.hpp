#ifndef CAMPION_graph_Float64Forest_D_HPP
#define CAMPION_graph_Float64Forest_D_HPP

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
    struct Float64Forest;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A minimum spanning forest: its edge ids in ascending order and
 * their total weight.
 */
class Float64Forest {
public:

  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  inline double weight() const;

    inline const campion::graph::capi::Float64Forest* AsFFI() const;
    inline campion::graph::capi::Float64Forest* AsFFI();
    inline static const campion::graph::Float64Forest* FromFFI(const campion::graph::capi::Float64Forest* ptr);
    inline static campion::graph::Float64Forest* FromFFI(campion::graph::capi::Float64Forest* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64Forest() = delete;
    Float64Forest(const campion::graph::Float64Forest&) = delete;
    Float64Forest(campion::graph::Float64Forest&&) noexcept = delete;
    Float64Forest operator=(const campion::graph::Float64Forest&) = delete;
    Float64Forest operator=(campion::graph::Float64Forest&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64Forest_D_HPP
