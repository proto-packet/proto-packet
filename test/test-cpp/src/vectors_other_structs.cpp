#include <array>
#include <span>

#include "boxing/boxed_fields.hpp"
#include "boxing/boxed_point.hpp"
#include "boxing/boxed_points.hpp"
#include "boxing/fork.hpp"
#include "boxing/link.hpp"
#include "boxing/node.hpp"
#include "deprecated/holder.hpp"
#include "enums/fields/enum_collections.hpp"
#include "enums/fields/enum_fields.hpp"
#include "generic_names/structs/a.hpp"
#include "levels/structs/branch.hpp"
#include "levels/structs/bud.hpp"
#include "levels/structs/pot.hpp"
#include "messages/nested/message_fields.hpp"
#include "numbers/big_ints/big_int_fields.hpp"
#include "numbers/fixed/fixed_fields.hpp"
#include "numbers/fixed/prices.hpp"
#include "numbers/floats/float_fields.hpp"
#include "numbers/floats/halves.hpp"
#include "numbers/floats/quads.hpp"
#include "numbers/probabilities/odds.hpp"
#include "numbers/probabilities/probability_fields.hpp"
#include "renames/camel.hpp"
#include "renames/coords.hpp"
#include "renames/node_link.hpp"
#include "structs/optional_fields/float_fields.hpp"
#include "structs/optional_fields/general_fields.hpp"
#include "structs/optional_fields/integer_fields.hpp"
#include "structs/optional_fields/list_fields.hpp"
#include "structs/optional_fields/named_fields.hpp"
#include "structs/optional_fields/time_fields.hpp"
#include "structs/optional_values/optional_values.hpp"
#include "time_of_day/hours.hpp"
#include "time_of_day/time_of_day_fields.hpp"
#include "variants/fields/variant_fields.hpp"

#include "fields.hpp"
#include "vectors.hpp"

namespace test {

std::span<const NamedChecks> other_struct_checks() {
    static constexpr std::array<NamedChecks, 35> registry = {{
        {"boxing.BoxedFields", checks<::boxing::BoxedFields>},
        {"boxing.BoxedPoint", checks<::boxing::BoxedPoint>},
        {"boxing.BoxedPoints", checks<::boxing::BoxedPoints>},
        {"boxing.Fork", checks<::boxing::Fork>},
        {"boxing.Link", checks<::boxing::Link>},
        {"boxing.Node", checks<::boxing::Node>},
        {"deprecated.Holder", checks<::deprecated::Holder>},
        {"enums.fields.EnumCollections", checks<::enums::fields::EnumCollections>},
        {"enums.fields.EnumFields", checks<::enums::fields::EnumFields>},
        {"generic_names.structs.A", checks<::generic_names::structs::A>},
        {"levels.structs.Branch", checks<::levels::structs::Branch>},
        {"levels.structs.Bud", checks<::levels::structs::Bud>},
        {"levels.structs.Pot", checks<::levels::structs::Pot>},
        {"messages.nested.MessageFields", checks<::messages::nested::MessageFields>},
        {"numbers.big_ints.BigIntFields", checks<::numbers::big_ints::BigIntFields>},
        {"numbers.fixed.FixedFields", checks<::numbers::fixed::FixedFields>},
        {"numbers.fixed.Prices", checks<::numbers::fixed::Prices>},
        {"numbers.floats.FloatFields", checks<::numbers::floats::FloatFields>},
        {"numbers.floats.Halves", checks<::numbers::floats::Halves>},
        {"numbers.floats.Quads", checks<::numbers::floats::Quads>},
        {"numbers.probabilities.Odds", checks<::numbers::probabilities::Odds>},
        {"numbers.probabilities.ProbabilityFields", checks<::numbers::probabilities::ProbabilityFields>},
        {"renames.Camel", checks<::renames::Camel>},
        {"renames.Coords", checks<::renames::Coords>},
        {"renames.NodeRef", checks<::renames::NodeLink>},
        {"structs.optional_fields.FloatFields", checks<::structs::optional_fields::FloatFields>},
        {"structs.optional_fields.GeneralFields", checks<::structs::optional_fields::GeneralFields>},
        {"structs.optional_fields.IntegerFields", checks<::structs::optional_fields::IntegerFields>},
        {"structs.optional_fields.ListFields", checks<::structs::optional_fields::ListFields>},
        {"structs.optional_fields.NamedFields", checks<::structs::optional_fields::NamedFields>},
        {"structs.optional_fields.TimeFields", checks<::structs::optional_fields::TimeFields>},
        {"structs.optional_values.OptionalValues", checks<::structs::optional_values::OptionalValues>},
        {"time_of_day.Hours", checks<::time_of_day::Hours>},
        {"time_of_day.TimeOfDayFields", checks<::time_of_day::TimeOfDayFields>},
        {"variants.fields.VariantFields", checks<::variants::fields::VariantFields>},
    }};
    return registry;
}

} // namespace test
