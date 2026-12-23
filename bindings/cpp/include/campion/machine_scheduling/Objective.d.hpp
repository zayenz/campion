#ifndef CAMPION_machine_scheduling_Objective_D_HPP
#define CAMPION_machine_scheduling_Objective_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::machine_scheduling {
namespace capi {
    enum Objective {
      Objective_Makespan = 0,
      Objective_MaxLateness = 1,
      Objective_WeightedCompletion = 2,
      Objective_LateJobs = 3,
      Objective_WeightedLateJobs = 4,
      Objective_WeightedTardiness = 5,
      Objective_MaxCost = 6,
    };

    typedef struct Objective_option {union { Objective ok; }; bool is_ok; } Objective_option;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * The objective to minimise, a function of the completions C_j.
 */
class Objective {
public:
    enum Value {
        /**
         * Cmax, the largest completion.
         */
        Makespan = 0,
        /**
         * Lmax, the largest lateness C_j − d_j.
         */
        MaxLateness = 1,
        /**
         * ΣwC, the sum of w_j·C_j.
         */
        WeightedCompletion = 2,
        /**
         * ΣU, the number of late jobs, those with C_j > d_j.
         */
        LateJobs = 3,
        /**
         * ΣwU, the sum of the weights of the late jobs.
         */
        WeightedLateJobs = 4,
        /**
         * ΣwT, the sum of w_j·max(0, C_j − d_j).
         */
        WeightedTardiness = 5,
        /**
         * fmax, the largest job cost: the weighted lateness w_j·(C_j − d_j), or the
         * job's step cost function.
         */
        MaxCost = 6,
    };

    Objective(): value(Value::Makespan) {}

    // Implicit conversions between enum and ::Value
    constexpr Objective(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::machine_scheduling::capi::Objective AsFFI() const;
    inline static campion::machine_scheduling::Objective FromFFI(campion::machine_scheduling::capi::Objective c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_machine_scheduling_Objective_D_HPP
