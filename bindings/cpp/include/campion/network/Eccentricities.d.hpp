#ifndef CAMPION_network_Eccentricities_D_HPP
#define CAMPION_network_Eccentricities_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::network {
namespace capi {
    struct Eccentricities;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * Each node's eccentricity, its largest distance to another node, with the radius,
 * the diameter, the centre and the periphery.
 */
class Eccentricities {
public:

  inline campion::diplomat::span<const uint64_t> per_node() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The least eccentricity, or nothing for a graph without nodes.
   */
  inline std::optional<uint64_t> radius() const;

  /**
   * The largest eccentricity, or nothing for a graph without nodes.
   */
  inline std::optional<uint64_t> diameter() const;

  /**
   * The nodes whose eccentricity is the radius, in ascending order.
   */
  inline campion::diplomat::span<const uint32_t> centre() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The nodes whose eccentricity is the diameter, in ascending order.
   */
  inline campion::diplomat::span<const uint32_t> periphery() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::network::capi::Eccentricities* AsFFI() const;
    inline campion::network::capi::Eccentricities* AsFFI();
    inline static const campion::network::Eccentricities* FromFFI(const campion::network::capi::Eccentricities* ptr);
    inline static campion::network::Eccentricities* FromFFI(campion::network::capi::Eccentricities* ptr);
    inline static void operator delete(void* ptr);
private:
    Eccentricities() = delete;
    Eccentricities(const campion::network::Eccentricities&) = delete;
    Eccentricities(campion::network::Eccentricities&&) noexcept = delete;
    Eccentricities operator=(const campion::network::Eccentricities&) = delete;
    Eccentricities operator=(campion::network::Eccentricities&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_Eccentricities_D_HPP
