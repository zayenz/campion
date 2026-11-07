#ifndef CAMPION_graph_Int64Forest_D_HPP
#define CAMPION_graph_Int64Forest_D_HPP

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
    struct Int64Forest;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A minimum spanning forest: its edge ids in ascending order and
 * their total weight.
 */
class Int64Forest {
public:

  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t weight() const;

    inline const campion::graph::capi::Int64Forest* AsFFI() const;
    inline campion::graph::capi::Int64Forest* AsFFI();
    inline static const campion::graph::Int64Forest* FromFFI(const campion::graph::capi::Int64Forest* ptr);
    inline static campion::graph::Int64Forest* FromFFI(campion::graph::capi::Int64Forest* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64Forest() = delete;
    Int64Forest(const campion::graph::Int64Forest&) = delete;
    Int64Forest(campion::graph::Int64Forest&&) noexcept = delete;
    Int64Forest operator=(const campion::graph::Int64Forest&) = delete;
    Int64Forest operator=(campion::graph::Int64Forest&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Int64Forest_D_HPP
