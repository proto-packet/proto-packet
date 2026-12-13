#include <array>
#include <span>

#include "boxing/boxed_variant.hpp"
#include "boxing/chain.hpp"
#include "boxing/expression.hpp"
#include "generic_names/variants/a.hpp"
#include "generic_names/variants/e.hpp"
#include "levels/variants/fruit.hpp"
#include "numbers/big_ints/big_int_case.hpp"
#include "numbers/fixed/fixed_case.hpp"
#include "numbers/floats/float_case.hpp"
#include "numbers/probabilities/probability_case.hpp"
#include "renames/value.hpp"
#include "structs/bitsets/bitset_variant.hpp"
#include "structs/optional_values/shape.hpp"
#include "time_of_day/time_of_day_case.hpp"
#include "variants/cases/float_cases.hpp"
#include "variants/cases/general_cases.hpp"
#include "variants/cases/integer_cases.hpp"
#include "variants/cases/list_cases.hpp"
#include "variants/cases/named_cases.hpp"
#include "variants/cases/time_cases.hpp"
#include "variants/empty_cases/signal.hpp"
#include "variants/empty_cases/value.hpp"
#include "variants/names/empty_form_names.hpp"
#include "variants/names/function_names.hpp"
#include "variants/optional_cases/float_cases.hpp"
#include "variants/optional_cases/general_cases.hpp"
#include "variants/optional_cases/integer_cases.hpp"
#include "variants/optional_cases/list_cases.hpp"
#include "variants/optional_cases/named_cases.hpp"
#include "variants/optional_cases/time_cases.hpp"
#include "variants/shapes/empty.hpp"
#include "variants/shapes/shape.hpp"
#include "variants/shapes/shape_two.hpp"

#include "fields.hpp"
#include "vectors.hpp"

namespace test {

std::span<const NamedChecks> variant_checks() {
    static constexpr std::array<NamedChecks, 33> registry = {{
        {"boxing.BoxedVariant", checks<::boxing::BoxedVariant>},
        {"boxing.Chain", checks<::boxing::Chain>},
        {"boxing.Expression", checks<::boxing::Expression>},
        {"generic_names.variants.A", checks<::generic_names::variants::A>},
        {"generic_names.variants.E", checks<::generic_names::variants::E>},
        {"levels.variants.Fruit", checks<::levels::variants::Fruit>},
        {"numbers.big_ints.BigIntCase", checks<::numbers::big_ints::BigIntCase>},
        {"numbers.fixed.FixedCase", checks<::numbers::fixed::FixedCase>},
        {"numbers.floats.FloatCase", checks<::numbers::floats::FloatCase>},
        {"numbers.probabilities.ProbabilityCase", checks<::numbers::probabilities::ProbabilityCase>},
        {"renames.Value", checks<::renames::Value>},
        {"structs.bitsets.BitsetVariant", checks<::structs::bitsets::BitsetVariant>},
        {"structs.optional_values.Shape", checks<::structs::optional_values::Shape>},
        {"time_of_day.TimeOfDayCase", checks<::time_of_day::TimeOfDayCase>},
        {"variants.cases.FloatCases", checks<::variants::cases::FloatCases>},
        {"variants.cases.GeneralCases", checks<::variants::cases::GeneralCases>},
        {"variants.cases.IntegerCases", checks<::variants::cases::IntegerCases>},
        {"variants.cases.ListCases", checks<::variants::cases::ListCases>},
        {"variants.cases.NamedCases", checks<::variants::cases::NamedCases>},
        {"variants.cases.TimeCases", checks<::variants::cases::TimeCases>},
        {"variants.empty_cases.Signal", checks<::variants::empty_cases::Signal>},
        {"variants.empty_cases.Value", checks<::variants::empty_cases::Value>},
        {"variants.names.EmptyFormNames", checks<::variants::names::EmptyFormNames>},
        {"variants.names.FunctionNames", checks<::variants::names::FunctionNames>},
        {"variants.optional_cases.FloatCases", checks<::variants::optional_cases::FloatCases>},
        {"variants.optional_cases.GeneralCases", checks<::variants::optional_cases::GeneralCases>},
        {"variants.optional_cases.IntegerCases", checks<::variants::optional_cases::IntegerCases>},
        {"variants.optional_cases.ListCases", checks<::variants::optional_cases::ListCases>},
        {"variants.optional_cases.NamedCases", checks<::variants::optional_cases::NamedCases>},
        {"variants.optional_cases.TimeCases", checks<::variants::optional_cases::TimeCases>},
        {"variants.shapes.Empty", checks<::variants::shapes::Empty>},
        {"variants.shapes.Shape", checks<::variants::shapes::Shape>},
        {"variants.shapes.ShapeTwo", checks<::variants::shapes::ShapeTwo>},
    }};
    return registry;
}

} // namespace test
