#ifndef CAMPION_graph_Subtree_D_HPP
#define CAMPION_graph_Subtree_D_HPP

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
    struct Subtree;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Per node, whether it is in the subtree below one edge of a cut tree.
 */
class Subtree {
public:

  inline campion::diplomat::span<const bool> flags() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::Subtree* AsFFI() const;
    inline campion::graph::capi::Subtree* AsFFI();
    inline static const campion::graph::Subtree* FromFFI(const campion::graph::capi::Subtree* ptr);
    inline static campion::graph::Subtree* FromFFI(campion::graph::capi::Subtree* ptr);
    inline static void operator delete(void* ptr);
private:
    Subtree() = delete;
    Subtree(const campion::graph::Subtree&) = delete;
    Subtree(campion::graph::Subtree&&) noexcept = delete;
    Subtree operator=(const campion::graph::Subtree&) = delete;
    Subtree operator=(campion::graph::Subtree&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Subtree_D_HPP
