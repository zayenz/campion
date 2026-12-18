#ifndef CAMPION_graph_Int64DenseAssignmentWorkspace_HPP
#define CAMPION_graph_Int64DenseAssignmentWorkspace_HPP

#include "Int64DenseAssignmentWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "AssignmentError.hpp"
#include "AssignmentStatus.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::Int64DenseAssignmentWorkspace* campion_graph_Int64DenseAssignmentWorkspace_create(void);

    typedef struct campion_graph_Int64DenseAssignmentWorkspace_solve_result {union {campion::graph::capi::AssignmentStatus ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_Int64DenseAssignmentWorkspace_solve_result;
    campion_graph_Int64DenseAssignmentWorkspace_solve_result campion_graph_Int64DenseAssignmentWorkspace_solve(campion::graph::capi::Int64DenseAssignmentWorkspace* self, uint32_t rows, uint32_t columns, campion::diplomat::capi::DiplomatI64View costs);

    typedef struct campion_graph_Int64DenseAssignmentWorkspace_reoptimise_result {union {campion::graph::capi::AssignmentStatus ok; campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_Int64DenseAssignmentWorkspace_reoptimise_result;
    campion_graph_Int64DenseAssignmentWorkspace_reoptimise_result campion_graph_Int64DenseAssignmentWorkspace_reoptimise(campion::graph::capi::Int64DenseAssignmentWorkspace* self, uint32_t rows, uint32_t columns, campion::diplomat::capi::DiplomatI64View costs, campion::diplomat::capi::DiplomatU32View changed);

    typedef struct campion_graph_Int64DenseAssignmentWorkspace_compute_forced_costs_result {union { campion::graph::capi::AssignmentError err;}; bool is_ok;} campion_graph_Int64DenseAssignmentWorkspace_compute_forced_costs_result;
    campion_graph_Int64DenseAssignmentWorkspace_compute_forced_costs_result campion_graph_Int64DenseAssignmentWorkspace_compute_forced_costs(campion::graph::capi::Int64DenseAssignmentWorkspace* self, uint32_t rows, uint32_t columns, campion::diplomat::capi::DiplomatI64View costs);

    campion::diplomat::capi::DiplomatI64View campion_graph_Int64DenseAssignmentWorkspace_forced_costs(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatBoolView campion_graph_Int64DenseAssignmentWorkspace_completable(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_Int64DenseAssignmentWorkspace_columns(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_Int64DenseAssignmentWorkspace_row_potentials(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatI64View campion_graph_Int64DenseAssignmentWorkspace_column_potentials(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    int64_t campion_graph_Int64DenseAssignmentWorkspace_cost(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    uint64_t campion_graph_Int64DenseAssignmentWorkspace_scans(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    uint64_t campion_graph_Int64DenseAssignmentWorkspace_searches(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Int64DenseAssignmentWorkspace_violator(const campion::graph::capi::Int64DenseAssignmentWorkspace* self);

    void campion_graph_Int64DenseAssignmentWorkspace_destroy(Int64DenseAssignmentWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::graph::Int64DenseAssignmentWorkspace> campion::graph::Int64DenseAssignmentWorkspace::create() {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_create();
    return std::unique_ptr<campion::graph::Int64DenseAssignmentWorkspace>(campion::graph::Int64DenseAssignmentWorkspace::FromFFI(result));
}

inline campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError> campion::graph::Int64DenseAssignmentWorkspace::solve(uint32_t rows, uint32_t columns, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_solve(this->AsFFI(),
        rows,
        columns,
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError>(campion::diplomat::Ok<campion::graph::AssignmentStatus>(campion::graph::AssignmentStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError> campion::graph::Int64DenseAssignmentWorkspace::reoptimise(uint32_t rows, uint32_t columns, campion::diplomat::span<const int64_t> costs, campion::diplomat::span<const uint32_t> changed) {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_reoptimise(this->AsFFI(),
        rows,
        columns,
        {costs.data(), costs.size()},
        {changed.data(), changed.size()});
    return result.is_ok ? campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError>(campion::diplomat::Ok<campion::graph::AssignmentStatus>(campion::graph::AssignmentStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::graph::AssignmentStatus, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::graph::AssignmentError> campion::graph::Int64DenseAssignmentWorkspace::compute_forced_costs(uint32_t rows, uint32_t columns, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_compute_forced_costs(this->AsFFI(),
        rows,
        columns,
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::graph::AssignmentError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::graph::AssignmentError>(campion::diplomat::Err<campion::graph::AssignmentError>(campion::graph::AssignmentError::FromFFI(result.err)));
}

inline campion::diplomat::span<const int64_t> campion::graph::Int64DenseAssignmentWorkspace::forced_costs() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_forced_costs(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const bool> campion::graph::Int64DenseAssignmentWorkspace::completable() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_completable(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::graph::Int64DenseAssignmentWorkspace::columns() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_columns(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::graph::Int64DenseAssignmentWorkspace::row_potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_row_potentials(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::graph::Int64DenseAssignmentWorkspace::column_potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_column_potentials(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::graph::Int64DenseAssignmentWorkspace::cost() const {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_cost(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::Int64DenseAssignmentWorkspace::scans() const {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_scans(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::Int64DenseAssignmentWorkspace::searches() const {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_searches(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Int64DenseAssignmentWorkspace::violator() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_violator(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Int64DenseAssignmentWorkspace* campion::graph::Int64DenseAssignmentWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Int64DenseAssignmentWorkspace*>(this);
}

inline campion::graph::capi::Int64DenseAssignmentWorkspace* campion::graph::Int64DenseAssignmentWorkspace::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Int64DenseAssignmentWorkspace*>(this);
}

inline const campion::graph::Int64DenseAssignmentWorkspace* campion::graph::Int64DenseAssignmentWorkspace::FromFFI(const campion::graph::capi::Int64DenseAssignmentWorkspace* ptr) {
    return reinterpret_cast<const campion::graph::Int64DenseAssignmentWorkspace*>(ptr);
}

inline campion::graph::Int64DenseAssignmentWorkspace* campion::graph::Int64DenseAssignmentWorkspace::FromFFI(campion::graph::capi::Int64DenseAssignmentWorkspace* ptr) {
    return reinterpret_cast<campion::graph::Int64DenseAssignmentWorkspace*>(ptr);
}

inline void campion::graph::Int64DenseAssignmentWorkspace::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Int64DenseAssignmentWorkspace_destroy(reinterpret_cast<campion::graph::capi::Int64DenseAssignmentWorkspace*>(ptr));
}


#endif // CAMPION_graph_Int64DenseAssignmentWorkspace_HPP
