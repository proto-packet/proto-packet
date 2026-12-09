#include <algorithm>
#include <array>
#include <cstdint>
#include <fstream>
#include <map>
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
#include "renames/node_link.hpp"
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

#include "fields.hpp"
#include "test.hpp"
#include "vectors.hpp"

namespace test {

const Checks* vector_checks(std::string_view name) {
    static constexpr std::array<std::pair<std::string_view, Checks>, 127> registry = {{
        {"boxing.BoxedFields", checks<::boxing::BoxedFields>},
        {"boxing.BoxedMessage", checks<::boxing::BoxedMessage>},
        {"boxing.BoxedPoint", checks<::boxing::BoxedPoint>},
        {"boxing.BoxedPoints", checks<::boxing::BoxedPoints>},
        {"boxing.BoxedVariant", checks<::boxing::BoxedVariant>},
        {"boxing.Chain", checks<::boxing::Chain>},
        {"boxing.Expression", checks<::boxing::Expression>},
        {"boxing.Fork", checks<::boxing::Fork>},
        {"boxing.Link", checks<::boxing::Link>},
        {"boxing.Node", checks<::boxing::Node>},
        {"boxing.Tree", checks<::boxing::Tree>},
        {"deprecated.Holder", checks<::deprecated::Holder>},
        {"enums.fields.EnumCollections", checks<::enums::fields::EnumCollections>},
        {"enums.fields.EnumFields", checks<::enums::fields::EnumFields>},
        {"enums.fields.EnumMessage", checks<::enums::fields::EnumMessage>},
        {"generic_names.messages.A", checks<::generic_names::messages::A>},
        {"generic_names.structs.A", checks<::generic_names::structs::A>},
        {"generic_names.variants.A", checks<::generic_names::variants::A>},
        {"generic_names.variants.E", checks<::generic_names::variants::E>},
        {"imports.Aliases", checks<::imports::Aliases>},
        {"levels.messages.Vine", checks<::levels::messages::Vine>},
        {"levels.structs.Branch", checks<::levels::structs::Branch>},
        {"levels.structs.Bud", checks<::levels::structs::Bud>},
        {"levels.structs.Pot", checks<::levels::structs::Pot>},
        {"levels.variants.Fruit", checks<::levels::variants::Fruit>},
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
        {"messages.nested.MessageFields", checks<::messages::nested::MessageFields>},
        {"messages.nested.NamedFields", checks<::messages::nested::NamedFields>},
        {"messages.optional_fields.FloatFields",
         checks<::messages::optional_fields::FloatFields>},
        {"messages.optional_fields.GeneralFields",
         checks<::messages::optional_fields::GeneralFields>},
        {"messages.optional_fields.IntegerFields",
         checks<::messages::optional_fields::IntegerFields>},
        {"messages.optional_fields.ListFields",
         checks<::messages::optional_fields::ListFields>},
        {"messages.optional_fields.NamedFields",
         checks<::messages::optional_fields::NamedFields>},
        {"messages.optional_fields.TimeFields",
         checks<::messages::optional_fields::TimeFields>},
        {"messages.tags.EdgeTags", checks<::messages::tags::EdgeTags>},
        {"messages.tags.UnorderedTags", checks<::messages::tags::UnorderedTags>},
        {"messages.versions.VersionOne", checks<::messages::versions::VersionOne>},
        {"messages.versions.VersionTwo", checks<::messages::versions::VersionTwo>},
        {"renames.Camel", checks<::renames::Camel>},
        {"renames.Coords", checks<::renames::Coords>},
        {"renames.Labeled", checks<::renames::Labeled>},
        {"renames.NodeRef", checks<::renames::NodeLink>},
        {"renames.Value", checks<::renames::Value>},
        {"services.GreetRequest", checks<::services::GreetRequest>},
        {"services.GreetResponse", checks<::services::GreetResponse>},
        {"structs.arrays.ArrayFields", checks<::structs::arrays::ArrayFields>},
        {"structs.bitsets.BitsetFields", checks<::structs::bitsets::BitsetFields>},
        {"structs.bitsets.BitsetMessage", checks<::structs::bitsets::BitsetMessage>},
        {"structs.bitsets.BitsetVariant", checks<::structs::bitsets::BitsetVariant>},
        {"structs.empty.Empty", checks<::structs::empty::Empty>},
        {"structs.fields.FloatFields", checks<::structs::fields::FloatFields>},
        {"structs.fields.GeneralFields", checks<::structs::fields::GeneralFields>},
        {"structs.fields.IntegerFields", checks<::structs::fields::IntegerFields>},
        {"structs.fields.ListFields", checks<::structs::fields::ListFields>},
        {"structs.fields.NamedFields", checks<::structs::fields::NamedFields>},
        {"structs.fields.TimeFields", checks<::structs::fields::TimeFields>},
        {"structs.keys.KeyOrder", checks<::structs::keys::KeyOrder>},
        {"structs.keys.Labeled", checks<::structs::keys::Labeled>},
        {"structs.keys.Pair", checks<::structs::keys::Pair>},
        {"structs.layout.FlagHolder", checks<::structs::layout::FlagHolder>},
        {"structs.layout.Flags", checks<::structs::layout::Flags>},
        {"structs.layout.ManyBits", checks<::structs::layout::ManyBits>},
        {"structs.layout.OddArrays", checks<::structs::layout::OddArrays>},
        {"structs.layout.TextHolder", checks<::structs::layout::TextHolder>},
        {"structs.layout.Texts", checks<::structs::layout::Texts>},
        {"structs.lists.ListFields", checks<::structs::lists::ListFields>},
        {"structs.lists.Tree", checks<::structs::lists::Tree>},
        {"structs.maps.MapFields", checks<::structs::maps::MapFields>},
        {"structs.names.ClearNames", checks<::structs::names::ClearNames>},
        {"structs.names.FunctionNames", checks<::structs::names::FunctionNames>},
        {"structs.names.KeywordNames", checks<::structs::names::KeywordNames>},
        {"structs.nested.Point", checks<::structs::nested::Point>},
        {"structs.nested.StructFields", checks<::structs::nested::StructFields>},
        {"structs.optional_fields.FloatFields",
         checks<::structs::optional_fields::FloatFields>},
        {"structs.optional_fields.GeneralFields",
         checks<::structs::optional_fields::GeneralFields>},
        {"structs.optional_fields.IntegerFields",
         checks<::structs::optional_fields::IntegerFields>},
        {"structs.optional_fields.ListFields",
         checks<::structs::optional_fields::ListFields>},
        {"structs.optional_fields.NamedFields",
         checks<::structs::optional_fields::NamedFields>},
        {"structs.optional_fields.TimeFields",
         checks<::structs::optional_fields::TimeFields>},
        {"structs.optional_values.OptionalValues",
         checks<::structs::optional_values::OptionalValues>},
        {"structs.optional_values.Shape", checks<::structs::optional_values::Shape>},
        {"structs.plain.Glyph", checks<::structs::plain::Glyph>},
        {"structs.plain.Letters", checks<::structs::plain::Letters>},
        {"structs.plain.Padded", checks<::structs::plain::Padded>},
        {"structs.plain.PlainLists", checks<::structs::plain::PlainLists>},
        {"structs.plain.Triangle", checks<::structs::plain::Triangle>},
        {"structs.plain.Vector", checks<::structs::plain::Vector>},
        {"structs.plain.Weighted", checks<::structs::plain::Weighted>},
        {"structs.plain.Wide", checks<::structs::plain::Wide>},
        {"structs.sets.SetFields", checks<::structs::sets::SetFields>},
        {"structs.types.SpecialTypes", checks<::structs::types::SpecialTypes>},
        {"time_of_day.Hours", checks<::time_of_day::Hours>},
        {"time_of_day.TimeOfDayCase", checks<::time_of_day::TimeOfDayCase>},
        {"time_of_day.TimeOfDayFields", checks<::time_of_day::TimeOfDayFields>},
        {"time_of_day.TimeOfDayMessage", checks<::time_of_day::TimeOfDayMessage>},
        {"variants.cases.FloatCases", checks<::variants::cases::FloatCases>},
        {"variants.cases.GeneralCases", checks<::variants::cases::GeneralCases>},
        {"variants.cases.IntegerCases", checks<::variants::cases::IntegerCases>},
        {"variants.cases.ListCases", checks<::variants::cases::ListCases>},
        {"variants.cases.NamedCases", checks<::variants::cases::NamedCases>},
        {"variants.cases.TimeCases", checks<::variants::cases::TimeCases>},
        {"variants.empty_cases.Signal", checks<::variants::empty_cases::Signal>},
        {"variants.empty_cases.Value", checks<::variants::empty_cases::Value>},
        {"variants.fields.VariantFields", checks<::variants::fields::VariantFields>},
        {"variants.fields.VariantMessage", checks<::variants::fields::VariantMessage>},
        {"variants.names.EmptyFormNames", checks<::variants::names::EmptyFormNames>},
        {"variants.names.FunctionNames", checks<::variants::names::FunctionNames>},
        {"variants.optional_cases.FloatCases",
         checks<::variants::optional_cases::FloatCases>},
        {"variants.optional_cases.GeneralCases",
         checks<::variants::optional_cases::GeneralCases>},
        {"variants.optional_cases.IntegerCases",
         checks<::variants::optional_cases::IntegerCases>},
        {"variants.optional_cases.ListCases", checks<::variants::optional_cases::ListCases>},
        {"variants.optional_cases.NamedCases",
         checks<::variants::optional_cases::NamedCases>},
        {"variants.optional_cases.TimeCases", checks<::variants::optional_cases::TimeCases>},
        {"variants.shapes.Empty", checks<::variants::shapes::Empty>},
        {"variants.shapes.Shape", checks<::variants::shapes::Shape>},
        {"variants.shapes.ShapeTwo", checks<::variants::shapes::ShapeTwo>},
    }};
    const auto* const entry = std::ranges::lower_bound(
        registry, name, {}, &std::pair<std::string_view, Checks>::first);
    return entry != registry.end() && entry->first == name ? &entry->second : nullptr;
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

/// Reads the vectors of `test/vectors/encodings.jsonl`.
std::vector<Vector> read_vectors() {
    std::ifstream file(PROTO_PACKET_VECTORS);
    CHECK(file.is_open());
    std::vector<Vector> vectors;
    std::string line;
    while (std::getline(file, line)) {
        vectors.push_back(read_vector(line));
    }
    CHECK(!vectors.empty());
    return vectors;
}

} // namespace

/// Checks each vector of the shared test vectors, which every language passes.
TEST(vectors) {
    std::string failures;
    for (const Vector& vector : read_vectors()) {
        const test::Checks* const checks = test::vector_checks(vector.type);
        if (checks == nullptr) {
            failures += "\n  no check of the type " + vector.type;
            continue;
        }
        try {
            checks->vector(test::bytes(vector.hex), vector.json);
        } catch (const test::Failure& failure) {
            failures += "\n  " + vector.type + " " + vector.hex + "\n    " + failure.message;
        }
    }
    if (!failures.empty()) {
        test::fail(__FILE__, __LINE__, "failed vectors:" + failures);
    }
}

/// Checks the setters of the bufs of each two vectors of a type, setting the first to the second.
TEST(vector_setters) {
    std::map<std::string, std::vector<std::string>> types;
    for (const Vector& vector : read_vectors()) {
        types[vector.type].push_back(vector.hex);
    }
    std::string failures;
    for (const auto& [type, vectors] : types) {
        const test::Checks* const checks = test::vector_checks(type);
        CHECK(checks != nullptr);
        for (const std::string& first : vectors) {
            for (const std::string& second : vectors) {
                try {
                    checks->pair(test::bytes(first), test::bytes(second));
                } catch (const test::Failure& failure) {
                    failures += "\n  " + type;
                    failures += " " + first;
                    failures += " " + second;
                    failures += "\n    " + failure.message;
                }
            }
        }
    }
    if (!failures.empty()) {
        test::fail(__FILE__, __LINE__, "failed setters:" + failures);
    }
}
