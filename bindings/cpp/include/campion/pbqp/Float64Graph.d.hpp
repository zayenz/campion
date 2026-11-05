#ifndef CAMPION_pbqp_Float64Graph_D_HPP
#define CAMPION_pbqp_Float64Graph_D_HPP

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
    struct Float64Graph;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * A checked graph.
 */
class Float64Graph {
public:

  inline size_t node_count() const;

  inline std::optional<std::string_view> node_label(size_t node) const DIPLOMAT_LIFETIME_BOUND;

  inline std::optional<std::string_view> option_label(size_t node, size_t option) const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::pbqp::capi::Float64Graph* AsFFI() const;
    inline campion::pbqp::capi::Float64Graph* AsFFI();
    inline static const campion::pbqp::Float64Graph* FromFFI(const campion::pbqp::capi::Float64Graph* ptr);
    inline static campion::pbqp::Float64Graph* FromFFI(campion::pbqp::capi::Float64Graph* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64Graph() = delete;
    Float64Graph(const campion::pbqp::Float64Graph&) = delete;
    Float64Graph(campion::pbqp::Float64Graph&&) noexcept = delete;
    Float64Graph operator=(const campion::pbqp::Float64Graph&) = delete;
    Float64Graph operator=(campion::pbqp::Float64Graph&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_pbqp_Float64Graph_D_HPP
