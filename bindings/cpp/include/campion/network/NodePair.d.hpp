#ifndef CAMPION_network_NodePair_D_HPP
#define CAMPION_network_NodePair_D_HPP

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
    struct NodePair {
      uint32_t from;
      uint32_t to;
    };

    typedef struct NodePair_option {union { NodePair ok; }; bool is_ok; } NodePair_option;
} // namespace capi
} // namespace


namespace campion::network {
/**
 * Two nodes, from the first to the second.
 */
struct NodePair {
    uint32_t from;
    uint32_t to;

    inline campion::network::capi::NodePair AsFFI() const;
    inline static campion::network::NodePair FromFFI(campion::network::capi::NodePair c_struct);
};

} // namespace
#endif // CAMPION_network_NodePair_D_HPP
