#ifndef CAMPION_network_Diameter_D_HPP
#define CAMPION_network_Diameter_D_HPP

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
namespace network {
struct NodePair;
} // namespace network
} // namespace campion



namespace campion::network {
namespace capi {
    struct Diameter;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * The diameter, the largest distance from one node to another, and two nodes that
 * far apart.
 */
class Diameter {
public:

  inline uint64_t length() const;

  /**
   * Two nodes whose distance, from the first to the second, is the diameter.
   */
  inline campion::network::NodePair witness() const;

    inline const campion::network::capi::Diameter* AsFFI() const;
    inline campion::network::capi::Diameter* AsFFI();
    inline static const campion::network::Diameter* FromFFI(const campion::network::capi::Diameter* ptr);
    inline static campion::network::Diameter* FromFFI(campion::network::capi::Diameter* ptr);
    inline static void operator delete(void* ptr);
private:
    Diameter() = delete;
    Diameter(const campion::network::Diameter&) = delete;
    Diameter(campion::network::Diameter&&) noexcept = delete;
    Diameter operator=(const campion::network::Diameter&) = delete;
    Diameter operator=(campion::network::Diameter&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_Diameter_D_HPP
