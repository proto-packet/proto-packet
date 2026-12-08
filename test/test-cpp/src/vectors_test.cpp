#include <algorithm>
#include <array>
#include <cstdint>
#include <fstream>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "boxing/boxed_fields.hpp"
#include "boxing/boxed_message.hpp"
#include "boxing/boxed_point.hpp"
#include "boxing/boxed_points.hpp"
#include "boxing/boxed_variant.hpp"
#include "boxing/chain.hpp"
#include "boxing/expression.hpp"
#include "boxing/fork.hpp"
#include "boxing/link.hpp"
#include "boxing/node.hpp"
#include "boxing/tree.hpp"
#include "deprecated/holder.hpp"
#include "enums/fields/enum_collections.hpp"
#include "enums/fields/enum_fields.hpp"
#include "enums/fields/enum_message.hpp"
#include "generic_names/messages/a.hpp"
#include "generic_names/structs/a.hpp"
#include "generic_names/variants/a.hpp"
#include "generic_names/variants/e.hpp"
#include "imports/aliases.hpp"
#include "levels/messages/vine.hpp"
#include "levels/structs/branch.hpp"
#include "levels/structs/bud.hpp"
#include "levels/structs/pot.hpp"
#include "levels/variants/fruit.hpp"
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
#include "messages/nested/message_fields.hpp"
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
#include "renames/camel.hpp"
#include "renames/coords.hpp"
#include "renames/labeled.hpp"
#include "renames/node_ref.hpp"
#include "renames/value.hpp"
#include "services/greet_request.hpp"
#include "services/greet_response.hpp"
#include "structs/arrays/array_fields.hpp"
#include "structs/bitsets/bitset_fields.hpp"
#include "structs/bitsets/bitset_message.hpp"
#include "structs/bitsets/bitset_variant.hpp"
#include "structs/empty/empty.hpp"
#include "structs/fields/float_fields.hpp"
#include "structs/fields/general_fields.hpp"
#include "structs/fields/integer_fields.hpp"
#include "structs/fields/list_fields.hpp"
#include "structs/fields/named_fields.hpp"
#include "structs/fields/time_fields.hpp"
#include "structs/keys/key_order.hpp"
#include "structs/keys/labeled.hpp"
#include "structs/keys/pair.hpp"
#include "structs/layout/flag_holder.hpp"
#include "structs/layout/flags.hpp"
#include "structs/layout/many_bits.hpp"
#include "structs/layout/odd_arrays.hpp"
#include "structs/layout/text_holder.hpp"
#include "structs/layout/texts.hpp"
#include "structs/lists/list_fields.hpp"
#include "structs/lists/tree.hpp"
#include "structs/maps/map_fields.hpp"
#include "structs/names/clear_names.hpp"
#include "structs/names/function_names.hpp"
#include "structs/names/keyword_names.hpp"
#include "structs/nested/point.hpp"
#include "structs/nested/struct_fields.hpp"
#include "structs/optional_fields/float_fields.hpp"
#include "structs/optional_fields/general_fields.hpp"
#include "structs/optional_fields/integer_fields.hpp"
#include "structs/optional_fields/list_fields.hpp"
#include "structs/optional_fields/named_fields.hpp"
#include "structs/optional_fields/time_fields.hpp"
#include "structs/optional_values/optional_values.hpp"
#include "structs/optional_values/shape.hpp"
#include "structs/plain/glyph.hpp"
#include "structs/plain/letters.hpp"
#include "structs/plain/padded.hpp"
#include "structs/plain/plain_lists.hpp"
#include "structs/plain/triangle.hpp"
#include "structs/plain/vector.hpp"
#include "structs/plain/weighted.hpp"
#include "structs/plain/wide.hpp"
#include "structs/sets/set_fields.hpp"
#include "structs/types/special_types.hpp"
#include "time_of_day/hours.hpp"
#include "time_of_day/time_of_day_case.hpp"
#include "time_of_day/time_of_day_fields.hpp"
#include "time_of_day/time_of_day_message.hpp"
#include "variants/cases/float_cases.hpp"
#include "variants/cases/general_cases.hpp"
#include "variants/cases/integer_cases.hpp"
#include "variants/cases/list_cases.hpp"
#include "variants/cases/named_cases.hpp"
#include "variants/cases/time_cases.hpp"
#include "variants/empty_cases/signal.hpp"
#include "variants/empty_cases/value.hpp"
#include "variants/fields/variant_fields.hpp"
#include "variants/fields/variant_message.hpp"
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

#include "test.hpp"
#include "vectors.hpp"

namespace test {

VectorCheck vector_check(std::string_view name) {
    static constexpr std::array<std::pair<std::string_view, VectorCheck>, 127> checks = {{
        {"boxing.BoxedFields", &check_vector<::boxing::BoxedFields>},
        {"boxing.BoxedMessage", &check_vector<::boxing::BoxedMessage>},
        {"boxing.BoxedPoint", &check_vector<::boxing::BoxedPoint>},
        {"boxing.BoxedPoints", &check_vector<::boxing::BoxedPoints>},
        {"boxing.BoxedVariant", &check_vector<::boxing::BoxedVariant>},
        {"boxing.Chain", &check_vector<::boxing::Chain>},
        {"boxing.Expression", &check_vector<::boxing::Expression>},
        {"boxing.Fork", &check_vector<::boxing::Fork>},
        {"boxing.Link", &check_vector<::boxing::Link>},
        {"boxing.Node", &check_vector<::boxing::Node>},
        {"boxing.Tree", &check_vector<::boxing::Tree>},
        {"deprecated.Holder", &check_vector<::deprecated::Holder>},
        {"enums.fields.EnumCollections", &check_vector<::enums::fields::EnumCollections>},
        {"enums.fields.EnumFields", &check_vector<::enums::fields::EnumFields>},
        {"enums.fields.EnumMessage", &check_vector<::enums::fields::EnumMessage>},
        {"generic_names.messages.A", &check_vector<::generic_names::messages::A>},
        {"generic_names.structs.A", &check_vector<::generic_names::structs::A>},
        {"generic_names.variants.A", &check_vector<::generic_names::variants::A>},
        {"generic_names.variants.E", &check_vector<::generic_names::variants::E>},
        {"imports.Aliases", &check_vector<::imports::Aliases>},
        {"levels.messages.Vine", &check_vector<::levels::messages::Vine>},
        {"levels.structs.Branch", &check_vector<::levels::structs::Branch>},
        {"levels.structs.Bud", &check_vector<::levels::structs::Bud>},
        {"levels.structs.Pot", &check_vector<::levels::structs::Pot>},
        {"levels.variants.Fruit", &check_vector<::levels::variants::Fruit>},
        {"messages.collections.Collections", &check_vector<::messages::collections::Collections>},
        {"messages.collections.Entry", &check_vector<::messages::collections::Entry>},
        {"messages.empty.Empty", &check_vector<::messages::empty::Empty>},
        {"messages.fields.FloatFields", &check_vector<::messages::fields::FloatFields>},
        {"messages.fields.GeneralFields", &check_vector<::messages::fields::GeneralFields>},
        {"messages.fields.IntegerFields", &check_vector<::messages::fields::IntegerFields>},
        {"messages.fields.ListFields", &check_vector<::messages::fields::ListFields>},
        {"messages.fields.NamedFields", &check_vector<::messages::fields::NamedFields>},
        {"messages.fields.TimeFields", &check_vector<::messages::fields::TimeFields>},
        {"messages.names.ClearNames", &check_vector<::messages::names::ClearNames>},
        {"messages.names.FunctionNames", &check_vector<::messages::names::FunctionNames>},
        {"messages.nested.Label", &check_vector<::messages::nested::Label>},
        {"messages.nested.MessageFields", &check_vector<::messages::nested::MessageFields>},
        {"messages.nested.NamedFields", &check_vector<::messages::nested::NamedFields>},
        {"messages.optional_fields.FloatFields",
         &check_vector<::messages::optional_fields::FloatFields>},
        {"messages.optional_fields.GeneralFields",
         &check_vector<::messages::optional_fields::GeneralFields>},
        {"messages.optional_fields.IntegerFields",
         &check_vector<::messages::optional_fields::IntegerFields>},
        {"messages.optional_fields.ListFields",
         &check_vector<::messages::optional_fields::ListFields>},
        {"messages.optional_fields.NamedFields",
         &check_vector<::messages::optional_fields::NamedFields>},
        {"messages.optional_fields.TimeFields",
         &check_vector<::messages::optional_fields::TimeFields>},
        {"messages.tags.EdgeTags", &check_vector<::messages::tags::EdgeTags>},
        {"messages.tags.UnorderedTags", &check_vector<::messages::tags::UnorderedTags>},
        {"messages.versions.VersionOne", &check_vector<::messages::versions::VersionOne>},
        {"messages.versions.VersionTwo", &check_vector<::messages::versions::VersionTwo>},
        {"renames.Camel", &check_vector<::renames::Camel>},
        {"renames.Coords", &check_vector<::renames::Coords>},
        {"renames.Labeled", &check_vector<::renames::Labeled>},
        {"renames.NodeRef", &check_vector<::renames::NodeRef>},
        {"renames.Value", &check_vector<::renames::Value>},
        {"services.GreetRequest", &check_vector<::services::GreetRequest>},
        {"services.GreetResponse", &check_vector<::services::GreetResponse>},
        {"structs.arrays.ArrayFields", &check_vector<::structs::arrays::ArrayFields>},
        {"structs.bitsets.BitsetFields", &check_vector<::structs::bitsets::BitsetFields>},
        {"structs.bitsets.BitsetMessage", &check_vector<::structs::bitsets::BitsetMessage>},
        {"structs.bitsets.BitsetVariant", &check_vector<::structs::bitsets::BitsetVariant>},
        {"structs.empty.Empty", &check_vector<::structs::empty::Empty>},
        {"structs.fields.FloatFields", &check_vector<::structs::fields::FloatFields>},
        {"structs.fields.GeneralFields", &check_vector<::structs::fields::GeneralFields>},
        {"structs.fields.IntegerFields", &check_vector<::structs::fields::IntegerFields>},
        {"structs.fields.ListFields", &check_vector<::structs::fields::ListFields>},
        {"structs.fields.NamedFields", &check_vector<::structs::fields::NamedFields>},
        {"structs.fields.TimeFields", &check_vector<::structs::fields::TimeFields>},
        {"structs.keys.KeyOrder", &check_vector<::structs::keys::KeyOrder>},
        {"structs.keys.Labeled", &check_vector<::structs::keys::Labeled>},
        {"structs.keys.Pair", &check_vector<::structs::keys::Pair>},
        {"structs.layout.FlagHolder", &check_vector<::structs::layout::FlagHolder>},
        {"structs.layout.Flags", &check_vector<::structs::layout::Flags>},
        {"structs.layout.ManyBits", &check_vector<::structs::layout::ManyBits>},
        {"structs.layout.OddArrays", &check_vector<::structs::layout::OddArrays>},
        {"structs.layout.TextHolder", &check_vector<::structs::layout::TextHolder>},
        {"structs.layout.Texts", &check_vector<::structs::layout::Texts>},
        {"structs.lists.ListFields", &check_vector<::structs::lists::ListFields>},
        {"structs.lists.Tree", &check_vector<::structs::lists::Tree>},
        {"structs.maps.MapFields", &check_vector<::structs::maps::MapFields>},
        {"structs.names.ClearNames", &check_vector<::structs::names::ClearNames>},
        {"structs.names.FunctionNames", &check_vector<::structs::names::FunctionNames>},
        {"structs.names.KeywordNames", &check_vector<::structs::names::KeywordNames>},
        {"structs.nested.Point", &check_vector<::structs::nested::Point>},
        {"structs.nested.StructFields", &check_vector<::structs::nested::StructFields>},
        {"structs.optional_fields.FloatFields",
         &check_vector<::structs::optional_fields::FloatFields>},
        {"structs.optional_fields.GeneralFields",
         &check_vector<::structs::optional_fields::GeneralFields>},
        {"structs.optional_fields.IntegerFields",
         &check_vector<::structs::optional_fields::IntegerFields>},
        {"structs.optional_fields.ListFields",
         &check_vector<::structs::optional_fields::ListFields>},
        {"structs.optional_fields.NamedFields",
         &check_vector<::structs::optional_fields::NamedFields>},
        {"structs.optional_fields.TimeFields",
         &check_vector<::structs::optional_fields::TimeFields>},
        {"structs.optional_values.OptionalValues",
         &check_vector<::structs::optional_values::OptionalValues>},
        {"structs.optional_values.Shape", &check_vector<::structs::optional_values::Shape>},
        {"structs.plain.Glyph", &check_vector<::structs::plain::Glyph>},
        {"structs.plain.Letters", &check_vector<::structs::plain::Letters>},
        {"structs.plain.Padded", &check_vector<::structs::plain::Padded>},
        {"structs.plain.PlainLists", &check_vector<::structs::plain::PlainLists>},
        {"structs.plain.Triangle", &check_vector<::structs::plain::Triangle>},
        {"structs.plain.Vector", &check_vector<::structs::plain::Vector>},
        {"structs.plain.Weighted", &check_vector<::structs::plain::Weighted>},
        {"structs.plain.Wide", &check_vector<::structs::plain::Wide>},
        {"structs.sets.SetFields", &check_vector<::structs::sets::SetFields>},
        {"structs.types.SpecialTypes", &check_vector<::structs::types::SpecialTypes>},
        {"time_of_day.Hours", &check_vector<::time_of_day::Hours>},
        {"time_of_day.TimeOfDayCase", &check_vector<::time_of_day::TimeOfDayCase>},
        {"time_of_day.TimeOfDayFields", &check_vector<::time_of_day::TimeOfDayFields>},
        {"time_of_day.TimeOfDayMessage", &check_vector<::time_of_day::TimeOfDayMessage>},
        {"variants.cases.FloatCases", &check_vector<::variants::cases::FloatCases>},
        {"variants.cases.GeneralCases", &check_vector<::variants::cases::GeneralCases>},
        {"variants.cases.IntegerCases", &check_vector<::variants::cases::IntegerCases>},
        {"variants.cases.ListCases", &check_vector<::variants::cases::ListCases>},
        {"variants.cases.NamedCases", &check_vector<::variants::cases::NamedCases>},
        {"variants.cases.TimeCases", &check_vector<::variants::cases::TimeCases>},
        {"variants.empty_cases.Signal", &check_vector<::variants::empty_cases::Signal>},
        {"variants.empty_cases.Value", &check_vector<::variants::empty_cases::Value>},
        {"variants.fields.VariantFields", &check_vector<::variants::fields::VariantFields>},
        {"variants.fields.VariantMessage", &check_vector<::variants::fields::VariantMessage>},
        {"variants.names.EmptyFormNames", &check_vector<::variants::names::EmptyFormNames>},
        {"variants.names.FunctionNames", &check_vector<::variants::names::FunctionNames>},
        {"variants.optional_cases.FloatCases",
         &check_vector<::variants::optional_cases::FloatCases>},
        {"variants.optional_cases.GeneralCases",
         &check_vector<::variants::optional_cases::GeneralCases>},
        {"variants.optional_cases.IntegerCases",
         &check_vector<::variants::optional_cases::IntegerCases>},
        {"variants.optional_cases.ListCases", &check_vector<::variants::optional_cases::ListCases>},
        {"variants.optional_cases.NamedCases",
         &check_vector<::variants::optional_cases::NamedCases>},
        {"variants.optional_cases.TimeCases", &check_vector<::variants::optional_cases::TimeCases>},
        {"variants.shapes.Empty", &check_vector<::variants::shapes::Empty>},
        {"variants.shapes.Shape", &check_vector<::variants::shapes::Shape>},
        {"variants.shapes.ShapeTwo", &check_vector<::variants::shapes::ShapeTwo>},
    }};
    const auto* const check = std::ranges::lower_bound(
        checks, name, {}, &std::pair<std::string_view, VectorCheck>::first);
    return check != checks.end() && check->first == name ? check->second : nullptr;
}

} // namespace test

namespace {

/// A vector of `test/vectors/encodings.jsonl`.
struct Vector {
    /// The qualified schema name of the type.
    std::string type;

    /// The JSON.
    std::string json;

    /// The encoded bytes, in hex.
    std::string hex;
};

/// Reads the vector on the `line`.
Vector read_vector(std::string_view line) {
    Vector vector;
    proto_packet::JsonReader in(line);
    const proto_packet::Error error =
        proto_packet::codec::read_object(in, [&](std::string_view key) {
            if (key == "type") {
                return in.string(vector.type);
            }
            if (key == "json") {
                return in.string(vector.json);
            }
            if (key == "hex") {
                return in.string(vector.hex);
            }
            return in.skip();
        });
    CHECK_EQ(error, proto_packet::Error::None);
    return vector;
}

} // namespace

/// Checks each vector of the shared test vectors, which every language passes.
TEST(vectors) {
    std::ifstream file(PROTO_PACKET_VECTORS);
    CHECK(file.is_open());
    std::string line;
    int count = 0;
    std::string failures;
    while (std::getline(file, line)) {
        const Vector vector = read_vector(line);
        const test::VectorCheck check = test::vector_check(vector.type);
        if (check == nullptr) {
            failures += "\n  no check of the type " + vector.type;
            continue;
        }
        try {
            check(test::bytes(vector.hex), vector.json);
        } catch (const test::Failure& failure) {
            failures += "\n  " + vector.type + " " + vector.hex + "\n    " + failure.message;
        }
        ++count;
    }
    if (!failures.empty()) {
        test::fail(__FILE__, __LINE__, "failed vectors:" + failures);
    }
    CHECK(count > 0);
}
