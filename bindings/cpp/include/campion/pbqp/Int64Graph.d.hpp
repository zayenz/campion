#ifndef CAMPION_pbqp_Int64Graph_D_HPP
#define CAMPION_pbqp_Int64Graph_D_HPP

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
namespace capi { struct Int64Graph; }
class Int64Graph;
class ReadError;
} // namespace pbqp
} // namespace campion



namespace campion::pbqp {
namespace capi {
    struct Int64Graph;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * A checked graph.
 */
class Int64Graph {
public:

  /**
   * Reads an OpenGM model of order 2 from the bytes of its HDF5 file, which
   * may not be compressed. Variable `i` becomes node `i`, and an infinite
   * energy forbids its options. `double` costs keep each energy.
   * `int64_t` costs count in millionths: each energy is multiplied by
   * 10^6 and rounded to the nearest integer.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Graph>, campion::pbqp::ReadError> read_opengm(campion::diplomat::span<const uint8_t> input);

  inline size_t node_count() const;

  inline std::optional<std::string_view> node_label(size_t node) const DIPLOMAT_LIFETIME_BOUND;

  inline std::optional<std::string_view> option_label(size_t node, size_t option) const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::pbqp::capi::Int64Graph* AsFFI() const;
    inline campion::pbqp::capi::Int64Graph* AsFFI();
    inline static const campion::pbqp::Int64Graph* FromFFI(const campion::pbqp::capi::Int64Graph* ptr);
    inline static campion::pbqp::Int64Graph* FromFFI(campion::pbqp::capi::Int64Graph* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64Graph() = delete;
    Int64Graph(const campion::pbqp::Int64Graph&) = delete;
    Int64Graph(campion::pbqp::Int64Graph&&) noexcept = delete;
    Int64Graph operator=(const campion::pbqp::Int64Graph&) = delete;
    Int64Graph operator=(campion::pbqp::Int64Graph&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_pbqp_Int64Graph_D_HPP
