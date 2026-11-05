#ifndef CAMPION_pbqp_Float64GraphBuilder_D_HPP
#define CAMPION_pbqp_Float64GraphBuilder_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
namespace campion {
namespace pbqp {
namespace capi { struct Float64Graph; }
class Float64Graph;
namespace capi { struct Float64GraphBuilder; }
class Float64GraphBuilder;
class BuildError;
} // namespace pbqp
} // namespace campion



namespace campion::pbqp {
namespace capi {
    struct Float64GraphBuilder;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * Collects the nodes and edges of a graph.
 */
class Float64GraphBuilder {
public:

  inline static std::unique_ptr<campion::pbqp::Float64GraphBuilder> create();

  inline campion::diplomat::result<size_t, campion::pbqp::BuildError> add_node(campion::diplomat::span<const double> costs);

  /**
   * Adds an edge whose `costs` are `rows` by `cols`, in row-major order.
   */
  inline campion::diplomat::result<size_t, campion::pbqp::BuildError> add_edge(size_t first, size_t second, size_t rows, size_t cols, campion::diplomat::span<const double> costs);

  inline campion::diplomat::result<std::monostate, campion::pbqp::BuildError> label_node(size_t node, std::string_view label);

  inline campion::diplomat::result<std::monostate, campion::pbqp::BuildError> label_options(size_t node, campion::diplomat::span<const diplomat::string_view_for_slice> labels);

  /**
   * Returns the graph and leaves this builder empty, even on failure.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Graph>, campion::pbqp::BuildError> build();

    inline const campion::pbqp::capi::Float64GraphBuilder* AsFFI() const;
    inline campion::pbqp::capi::Float64GraphBuilder* AsFFI();
    inline static const campion::pbqp::Float64GraphBuilder* FromFFI(const campion::pbqp::capi::Float64GraphBuilder* ptr);
    inline static campion::pbqp::Float64GraphBuilder* FromFFI(campion::pbqp::capi::Float64GraphBuilder* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64GraphBuilder() = delete;
    Float64GraphBuilder(const campion::pbqp::Float64GraphBuilder&) = delete;
    Float64GraphBuilder(campion::pbqp::Float64GraphBuilder&&) noexcept = delete;
    Float64GraphBuilder operator=(const campion::pbqp::Float64GraphBuilder&) = delete;
    Float64GraphBuilder operator=(campion::pbqp::Float64GraphBuilder&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_pbqp_Float64GraphBuilder_D_HPP
