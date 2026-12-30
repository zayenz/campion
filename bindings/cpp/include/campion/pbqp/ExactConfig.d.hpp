#ifndef CAMPION_pbqp_ExactConfig_D_HPP
#define CAMPION_pbqp_ExactConfig_D_HPP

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
    enum ExactConfig {
      ExactConfig_DfsBab = 0,
      ExactConfig_DfsBabWdegEdac = 1,
      ExactConfig_DfsBabWdegEdacAlt = 2,
      ExactConfig_DfsBabWdegEdacLs = 3,
      ExactConfig_DfsBabWdegEdacLap = 4,
    };

    typedef struct ExactConfig_option {union { ExactConfig ok; }; bool is_ok; } ExactConfig_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * The exact solver that `solve_exact(graph, config, ...)` runs on the
 * calling thread. Pass a `ParallelHbfs` instead for a search on several
 * threads.
 *
 * Every configuration is a preview algorithm whose API may change.
 */
class ExactConfig {
public:
    enum Value {
        /**
         * Exact depth-first branch and bound with LLVM's ordering and AC*,
         * `pbqp.dfs_bab`.
         */
        DfsBab = 0,
        /**
         * Exact depth-first branch and bound with dom/wdeg ordering and
         * EDAC, `pbqp.dfs_bab_wdeg_edac`.
         */
        DfsBabWdegEdac = 1,
        /**
         * `DfsBabWdegEdac` whose root also propagates in the reverse DAC
         * order, `pbqp.dfs_bab_wdeg_edac_alt`.
         */
        DfsBabWdegEdacAlt = 2,
        /**
         * `DfsBabWdegEdac` whose RN seed is first improved by 10,000 moves
         * of descent, `pbqp.dfs_bab_wdeg_edac_ls`. Pass a `LocalSearchSeed`
         * instead to choose the number of moves.
         */
        DfsBabWdegEdacLs = 3,
        /**
         * `DfsBabWdegEdac` with the LAP clique bound,
         * `pbqp.dfs_bab_wdeg_edac_lap`.
         */
        DfsBabWdegEdacLap = 4,
    };

    ExactConfig(): value(Value::DfsBab) {}

    // Implicit conversions between enum and ::Value
    constexpr ExactConfig(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::ExactConfig AsFFI() const;
    inline static campion::pbqp::ExactConfig FromFFI(campion::pbqp::capi::ExactConfig c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_pbqp_ExactConfig_D_HPP
