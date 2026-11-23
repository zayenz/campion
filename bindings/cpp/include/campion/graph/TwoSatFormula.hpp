#ifndef CAMPION_graph_TwoSatFormula_HPP
#define CAMPION_graph_TwoSatFormula_HPP

#include "TwoSatFormula.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "FormulaError.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    typedef struct campion_graph_TwoSatFormula_create_result {union {campion::graph::capi::TwoSatFormula* ok; campion::graph::capi::FormulaError err;}; bool is_ok;} campion_graph_TwoSatFormula_create_result;
    campion_graph_TwoSatFormula_create_result campion_graph_TwoSatFormula_create(uint32_t variable_count, campion::diplomat::capi::DiplomatI32View firsts, campion::diplomat::capi::DiplomatI32View seconds);

    typedef struct campion_graph_TwoSatFormula_read_result {union {campion::graph::capi::TwoSatFormula* ok; campion::graph::capi::FormulaError err;}; bool is_ok;} campion_graph_TwoSatFormula_read_result;
    campion_graph_TwoSatFormula_read_result campion_graph_TwoSatFormula_read(campion::diplomat::capi::DiplomatU8View input);

    uint32_t campion_graph_TwoSatFormula_variable_count(const campion::graph::capi::TwoSatFormula* self);

    uint32_t campion_graph_TwoSatFormula_clause_count(const campion::graph::capi::TwoSatFormula* self);

    void campion_graph_TwoSatFormula_destroy(TwoSatFormula* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatFormula>, campion::graph::FormulaError> campion::graph::TwoSatFormula::create(uint32_t variable_count, campion::diplomat::span<const int32_t> firsts, campion::diplomat::span<const int32_t> seconds) {
    auto result = campion::graph::capi::campion_graph_TwoSatFormula_create(variable_count,
        {firsts.data(), firsts.size()},
        {seconds.data(), seconds.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatFormula>, campion::graph::FormulaError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::TwoSatFormula>>(std::unique_ptr<campion::graph::TwoSatFormula>(campion::graph::TwoSatFormula::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatFormula>, campion::graph::FormulaError>(campion::diplomat::Err<campion::graph::FormulaError>(campion::graph::FormulaError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatFormula>, campion::graph::FormulaError> campion::graph::TwoSatFormula::read(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::graph::capi::campion_graph_TwoSatFormula_read({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatFormula>, campion::graph::FormulaError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::TwoSatFormula>>(std::unique_ptr<campion::graph::TwoSatFormula>(campion::graph::TwoSatFormula::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatFormula>, campion::graph::FormulaError>(campion::diplomat::Err<campion::graph::FormulaError>(campion::graph::FormulaError::FromFFI(result.err)));
}

inline uint32_t campion::graph::TwoSatFormula::variable_count() const {
    auto result = campion::graph::capi::campion_graph_TwoSatFormula_variable_count(this->AsFFI());
    return result;
}

inline uint32_t campion::graph::TwoSatFormula::clause_count() const {
    auto result = campion::graph::capi::campion_graph_TwoSatFormula_clause_count(this->AsFFI());
    return result;
}

inline const campion::graph::capi::TwoSatFormula* campion::graph::TwoSatFormula::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::TwoSatFormula*>(this);
}

inline campion::graph::capi::TwoSatFormula* campion::graph::TwoSatFormula::AsFFI() {
    return reinterpret_cast<campion::graph::capi::TwoSatFormula*>(this);
}

inline const campion::graph::TwoSatFormula* campion::graph::TwoSatFormula::FromFFI(const campion::graph::capi::TwoSatFormula* ptr) {
    return reinterpret_cast<const campion::graph::TwoSatFormula*>(ptr);
}

inline campion::graph::TwoSatFormula* campion::graph::TwoSatFormula::FromFFI(campion::graph::capi::TwoSatFormula* ptr) {
    return reinterpret_cast<campion::graph::TwoSatFormula*>(ptr);
}

inline void campion::graph::TwoSatFormula::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_TwoSatFormula_destroy(reinterpret_cast<campion::graph::capi::TwoSatFormula*>(ptr));
}


#endif // CAMPION_graph_TwoSatFormula_HPP
