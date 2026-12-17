#ifndef CAMPION_flow_FlowError_D_HPP
#define CAMPION_flow_FlowError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::flow {
namespace capi {
    enum FlowError {
      FlowError_SupplyCount = 0,
      FlowError_ArcCount = 1,
      FlowError_NegativeLowerBound = 2,
      FlowError_LowerAboveCapacity = 3,
      FlowError_InvalidCost = 4,
      FlowError_UnbalancedSupplies = 5,
      FlowError_AmountRange = 6,
      FlowError_CostRange = 7,
      FlowError_CostOverflow = 8,
      FlowError_Rounding = 9,
      FlowError_NegativeAmount = 10,
      FlowError_InvalidQuota = 11,
      FlowError_UnknownEnd = 12,
      FlowError_LinkCount = 13,
      FlowError_QuotaCount = 14,
      FlowError_TooManyNodes = 15,
      FlowError_TooManyEdges = 16,
      FlowError_WeightCount = 17,
      FlowError_NegativeWeight = 18,
      FlowError_Overflow = 19,
      FlowError_Panic = 20,
    };

    typedef struct FlowError_option {union { FlowError ok; }; bool is_ok; } FlowError_option;
} // namespace capi
} // namespace

namespace campion::flow {
/**
 * Why a flow solve or a builder refused its input. A workspace keeps its previous
 * result, except after `Panic`.
 */
class FlowError {
public:
    enum Value {
        /**
         * The supply span does not have one supply per node.
         */
        SupplyCount = 0,
        /**
         * The capacity, cost and lower bound spans do not each have one value per edge.
         */
        ArcCount = 1,
        /**
         * A lower bound is negative.
         */
        NegativeLowerBound = 2,
        /**
         * A lower bound is above its capacity.
         */
        LowerAboveCapacity = 3,
        /**
         * A cost is infinite or NaN.
         */
        InvalidCost = 4,
        /**
         * The supplies do not sum to zero, or the supplies and demands of a
         * transportation problem have different totals.
         */
        UnbalancedSupplies = 5,
        /**
         * The supplies, lower bounds and capacities are too large for a solve, as the
         * pages' Range sections say: with B the sum of the magnitudes of the supplies
         * plus each finite capacity and the lower bound of each infinite one, 4B is not
         * below `INT64_MAX`.
         */
        AmountRange = 6,
        /**
         * The costs are too large in magnitude for a solve: with n the node count, k 4n
         * rounded up to a power of two, and C the largest magnitude of a cost, kC is not
         * finite.
         */
        CostRange = 7,
        /**
         * The optimal cost is not a finite cost, which the range of a network does not
         * rule out.
         */
        CostOverflow = 8,
        /**
         * Rounding on `double` invalidated a negative cycle or the final potentials.
         * This cannot happen on `int64_t`.
         */
        Rounding = 9,
        /**
         * A supply, demand or degree of a builder is negative.
         */
        NegativeAmount = 10,
        /**
         * A quota has a lower bound below zero or above its upper bound.
         */
        InvalidQuota = 11,
        /**
         * A link names a row or a column that the problem does not have.
         */
        UnknownEnd = 12,
        /**
         * The row, column and cost spans of a builder do not have one value per link.
         */
        LinkCount = 13,
        /**
         * The lower and upper quota spans do not have one value per column.
         */
        QuotaCount = 14,
        /**
         * The rows and columns of a builder, with a hub, do not fit `uint32_t` node ids.
         */
        TooManyNodes = 15,
        /**
         * A builder's network would have more than 2^31 - 1 edges.
         */
        TooManyEdges = 16,
        /**
         * The weight span of the Chinese postman does not have one weight per edge.
         */
        WeightCount = 17,
        /**
         * The Chinese postman was given a negative weight.
         */
        NegativeWeight = 18,
        /**
         * The Chinese postman's weights could overflow its arithmetic, or the walk's
         * weight is not a finite `int64_t`. `campion::graph::INF` is always refused.
         */
        Overflow = 19,
        /**
         * Campion panicked, which is a bug. A workspace's results have no meaning until
         * its next solve.
         */
        Panic = 20,
    };

    FlowError(): value(Value::SupplyCount) {}

    // Implicit conversions between enum and ::Value
    constexpr FlowError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::flow::capi::FlowError AsFFI() const;
    inline static campion::flow::FlowError FromFFI(campion::flow::capi::FlowError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_flow_FlowError_D_HPP
