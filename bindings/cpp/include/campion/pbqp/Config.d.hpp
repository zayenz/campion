#ifndef CAMPION_pbqp_Config_D_HPP
#define CAMPION_pbqp_Config_D_HPP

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
    enum Config {
      Config_BruteForce = 0,
      Config_RnLlvm = 1,
      Config_RnEarlyLlvm = 2,
      Config_RnEarlyRatio = 3,
      Config_DfsBab = 4,
      Config_DfsBabWdegEdac = 5,
      Config_DfsBabWdegEdacAlt = 6,
      Config_DfsBabWdegEdacLs = 7,
      Config_DfsBabWdegEdacLap = 8,
      Config_Fusion = 9,
    };

    typedef struct Config_option {union { Config ok; }; bool is_ok; } Config_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * The solver `solve` runs.
 *
 * `solve(graph, config, time_limit)` takes a limit in seconds, or
 * `std::nullopt` for none. A limit that interrupts the search gives a
 * result with the status `Feasible` or `Unknown`; a search that finished
 * keeps its proof.
 *
 * The RN heuristic configurations take no limits and ignore a valid one.
 * Their result is `Optimal` only if the reductions alone solve the graph.
 * After a heuristic decision it is `Feasible`, or `Unknown` if the
 * decisions reach an infinite cost, and its bound is the cost that the
 * reductions showed every assignment pays before the first decision. The
 * statistics count those decisions as nodes.
 *
 * `DfsBab` and the configurations whose names start with it run without
 * assumptions, warm start or callbacks; use `solve_exact` for those.
 * `Fusion` runs with seed 0 and no node limit; use `solve_fusion` to
 * choose them. Parallel hybrid best-first search needs a thread count, so
 * only `solve_exact` with a `ParallelHbfs` runs it.
 *
 * Every solver is a preview algorithm whose API may change.
 */
class Config {
public:
    enum Value {
        /**
         * The brute-force solver, which enumerates every assignment.
         */
        BruteForce = 0,
        /**
         * The RN heuristic with late decisions and LLVM's rule,
         * `pbqp.rn_llvm`.
         */
        RnLlvm = 1,
        /**
         * The RN heuristic with early decisions and LLVM's rule,
         * `pbqp.rn_early_llvm`.
         */
        RnEarlyLlvm = 2,
        /**
         * The RN heuristic with early decisions and the ratio rule,
         * `pbqp.rn_early_ratio`.
         */
        RnEarlyRatio = 3,
        /**
         * Exact depth-first branch and bound with LLVM's ordering and AC*,
         * `pbqp.dfs_bab`.
         */
        DfsBab = 4,
        /**
         * Exact depth-first branch and bound with dom/wdeg ordering and
         * EDAC, `pbqp.dfs_bab_wdeg_edac`.
         */
        DfsBabWdegEdac = 5,
        /**
         * `DfsBabWdegEdac` whose root also propagates in the reverse DAC
         * order, `pbqp.dfs_bab_wdeg_edac_alt`.
         */
        DfsBabWdegEdacAlt = 6,
        /**
         * `DfsBabWdegEdac` whose RN seed is first improved by 10,000 moves
         * of descent, `pbqp.dfs_bab_wdeg_edac_ls`.
         */
        DfsBabWdegEdacLs = 7,
        /**
         * `DfsBabWdegEdac` with the LAP clique bound,
         * `pbqp.dfs_bab_wdeg_edac_lap`.
         */
        DfsBabWdegEdacLap = 8,
        /**
         * Fusion moves over a pool of solutions, `pbqp.fusion`. It proves
         * nothing: its result is `Feasible` without a lower bound, or
         * `Unknown`.
         */
        Fusion = 9,
    };

    Config(): value(Value::BruteForce) {}

    // Implicit conversions between enum and ::Value
    constexpr Config(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::Config AsFFI() const;
    inline static campion::pbqp::Config FromFFI(campion::pbqp::capi::Config c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_pbqp_Config_D_HPP
