#include <array>
#include <span>

#include "boxing/boxed_message.hpp"
#include "boxing/tree.hpp"
#include "enums/fields/enum_message.hpp"
#include "generic_names/messages/a.hpp"
#include "imports/aliases.hpp"
#include "levels/messages/vine.hpp"
#include "messages/collections/collections.hpp"
#include "messages/collections/entry.hpp"
#include "messages/empty/empty.hpp"
#include "messages/fields/float_fields.hpp"
#include "messages/fields/general_fields.hpp"
#include "messages/fields/integer_fields.hpp"
#include "messages/fields/list_fields.hpp"
#include "messages/fields/named_fields.hpp"
#include "messages/fields/time_fields.hpp"
#include "messages/names/clear_names.hpp"
#include "messages/names/function_names.hpp"
#include "messages/nested/label.hpp"
#include "messages/nested/named_fields.hpp"
#include "messages/optional_fields/float_fields.hpp"
#include "messages/optional_fields/general_fields.hpp"
#include "messages/optional_fields/integer_fields.hpp"
#include "messages/optional_fields/list_fields.hpp"
#include "messages/optional_fields/named_fields.hpp"
#include "messages/optional_fields/time_fields.hpp"
#include "messages/tags/edge_tags.hpp"
#include "messages/tags/unordered_tags.hpp"
#include "messages/versions/version_one.hpp"
#include "messages/versions/version_two.hpp"
#include "numbers/big_ints/big_int_message.hpp"
#include "numbers/fixed/fixed_message.hpp"
#include "numbers/floats/float_message.hpp"
#include "numbers/probabilities/probability_message.hpp"
#include "renames/labeled.hpp"
#include "services/greet_request.hpp"
#include "services/greet_response.hpp"
#include "structs/bitsets/bitset_message.hpp"
#include "time_of_day/time_of_day_message.hpp"
#include "variants/fields/variant_message.hpp"

#include "fields.hpp"
#include "vectors.hpp"

namespace test {

std::span<const NamedChecks> message_checks() {
    static constexpr std::array<NamedChecks, 39> registry = {{
        {"boxing.BoxedMessage", checks<::boxing::BoxedMessage>},
        {"boxing.Tree", checks<::boxing::Tree>},
        {"enums.fields.EnumMessage", checks<::enums::fields::EnumMessage>},
        {"generic_names.messages.A", checks<::generic_names::messages::A>},
        {"imports.Aliases", checks<::imports::Aliases>},
        {"levels.messages.Vine", checks<::levels::messages::Vine>},
        {"messages.collections.Collections", checks<::messages::collections::Collections>},
        {"messages.collections.Entry", checks<::messages::collections::Entry>},
        {"messages.empty.Empty", checks<::messages::empty::Empty>},
        {"messages.fields.FloatFields", checks<::messages::fields::FloatFields>},
        {"messages.fields.GeneralFields", checks<::messages::fields::GeneralFields>},
        {"messages.fields.IntegerFields", checks<::messages::fields::IntegerFields>},
        {"messages.fields.ListFields", checks<::messages::fields::ListFields>},
        {"messages.fields.NamedFields", checks<::messages::fields::NamedFields>},
        {"messages.fields.TimeFields", checks<::messages::fields::TimeFields>},
        {"messages.names.ClearNames", checks<::messages::names::ClearNames>},
        {"messages.names.FunctionNames", checks<::messages::names::FunctionNames>},
        {"messages.nested.Label", checks<::messages::nested::Label>},
        {"messages.nested.NamedFields", checks<::messages::nested::NamedFields>},
        {"messages.optional_fields.FloatFields", checks<::messages::optional_fields::FloatFields>},
        {"messages.optional_fields.GeneralFields", checks<::messages::optional_fields::GeneralFields>},
        {"messages.optional_fields.IntegerFields", checks<::messages::optional_fields::IntegerFields>},
        {"messages.optional_fields.ListFields", checks<::messages::optional_fields::ListFields>},
        {"messages.optional_fields.NamedFields", checks<::messages::optional_fields::NamedFields>},
        {"messages.optional_fields.TimeFields", checks<::messages::optional_fields::TimeFields>},
        {"messages.tags.EdgeTags", checks<::messages::tags::EdgeTags>},
        {"messages.tags.UnorderedTags", checks<::messages::tags::UnorderedTags>},
        {"messages.versions.VersionOne", checks<::messages::versions::VersionOne>},
        {"messages.versions.VersionTwo", checks<::messages::versions::VersionTwo>},
        {"numbers.big_ints.BigIntMessage", checks<::numbers::big_ints::BigIntMessage>},
        {"numbers.fixed.FixedMessage", checks<::numbers::fixed::FixedMessage>},
        {"numbers.floats.FloatMessage", checks<::numbers::floats::FloatMessage>},
        {"numbers.probabilities.ProbabilityMessage", checks<::numbers::probabilities::ProbabilityMessage>},
        {"renames.Labeled", checks<::renames::Labeled>},
        {"services.GreetRequest", checks<::services::GreetRequest>},
        {"services.GreetResponse", checks<::services::GreetResponse>},
        {"structs.bitsets.BitsetMessage", checks<::structs::bitsets::BitsetMessage>},
        {"time_of_day.TimeOfDayMessage", checks<::time_of_day::TimeOfDayMessage>},
        {"variants.fields.VariantMessage", checks<::variants::fields::VariantMessage>},
    }};
    return registry;
}

} // namespace test
