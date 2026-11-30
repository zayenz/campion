#ifndef CAMPION_clustering_LinkageMethod_D_HPP
#define CAMPION_clustering_LinkageMethod_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clustering {
namespace capi {
    enum LinkageMethod {
      LinkageMethod_Single = 0,
      LinkageMethod_Complete = 1,
      LinkageMethod_Average = 2,
      LinkageMethod_Ward = 3,
    };

    typedef struct LinkageMethod_option {union { LinkageMethod ok; }; bool is_ok; } LinkageMethod_option;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * How a linkage measures the dissimilarity of two clusters.
 */
class LinkageMethod {
public:
    enum Value {
        /**
         * The least dissimilarity between the clusters' objects.
         */
        Single = 0,
        /**
         * The largest dissimilarity between the clusters' objects.
         */
        Complete = 1,
        /**
         * The mean dissimilarity between the clusters' objects.
         */
        Average = 2,
        /**
         * sqrt(2·ΔSSE), over entries that are squared Euclidean distances.
         */
        Ward = 3,
    };

    LinkageMethod(): value(Value::Single) {}

    // Implicit conversions between enum and ::Value
    constexpr LinkageMethod(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::clustering::capi::LinkageMethod AsFFI() const;
    inline static campion::clustering::LinkageMethod FromFFI(campion::clustering::capi::LinkageMethod c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_clustering_LinkageMethod_D_HPP
