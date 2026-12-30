#ifndef CAMPION_graph_KuratowskiGraph_D_HPP
#define CAMPION_graph_KuratowskiGraph_D_HPP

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
    enum KuratowskiGraph {
      KuratowskiGraph_K5 = 0,
      KuratowskiGraph_K33 = 1,
    };

    typedef struct KuratowskiGraph_option {union { KuratowskiGraph ok; }; bool is_ok; } KuratowskiGraph_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The two graphs of which every non-planar graph holds a subdivision.
 */
class KuratowskiGraph {
public:
    enum Value {
        /**
         * The complete graph on five nodes.
         */
        K5 = 0,
        /**
         * The complete bipartite graph of three nodes and three.
         */
        K33 = 1,
    };

    KuratowskiGraph(): value(Value::K5) {}

    // Implicit conversions between enum and ::Value
    constexpr KuratowskiGraph(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::KuratowskiGraph AsFFI() const;
    inline static campion::graph::KuratowskiGraph FromFFI(campion::graph::capi::KuratowskiGraph c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_KuratowskiGraph_D_HPP
