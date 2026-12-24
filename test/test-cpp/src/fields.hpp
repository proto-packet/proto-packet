#pragma once

#include <tuple>

#include "boxing/boxed_fields.hpp"
#include "boxing/boxed_message.hpp"
#include "boxing/boxed_point.hpp"
#include "boxing/boxed_points.hpp"
#include "boxing/boxed_variant.hpp"
#include "boxing/chain.hpp"
#include "boxing/expression.hpp"
#include "boxing/fork.hpp"
#include "boxing/large_message.hpp"
#include "boxing/large_struct.hpp"
#include "boxing/large_variant.hpp"
#include "boxing/link.hpp"
#include "boxing/node.hpp"
#include "boxing/point.hpp"
#include "boxing/tree.hpp"
#include "deprecated/amount.hpp"
#include "deprecated/holder.hpp"
#include "deprecated/keyword.hpp"
#include "deprecated/label.hpp"
#include "deprecated/old_label.hpp"
#include "deprecated/old_point.hpp"
#include "deprecated/sizes.hpp"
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
#include "levels/structs/leaf.hpp"
#include "levels/structs/pot.hpp"
#include "levels/structs/twig.hpp"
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
#include "numbers/big_ints/big_int_case.hpp"
#include "numbers/big_ints/big_int_fields.hpp"
#include "numbers/big_ints/big_int_message.hpp"
#include "numbers/fixed/fixed_case.hpp"
#include "numbers/fixed/fixed_fields.hpp"
#include "numbers/fixed/fixed_message.hpp"
#include "numbers/fixed/prices.hpp"
#include "numbers/floats/float_case.hpp"
#include "numbers/floats/float_fields.hpp"
#include "numbers/floats/float_message.hpp"
#include "numbers/floats/halves.hpp"
#include "numbers/floats/quads.hpp"
#include "numbers/probabilities/odds.hpp"
#include "numbers/probabilities/probability_case.hpp"
#include "numbers/probabilities/probability_fields.hpp"
#include "numbers/probabilities/probability_message.hpp"
#include "renames/camel.hpp"
#include "renames/coords.hpp"
#include "renames/labeled.hpp"
#include "renames/node.hpp"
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

#include "forms.hpp"

// The fields and the cases of each struct, message and variant of the test schema, in their order.
// - C++ has no reflection, so the forms of a type are checked through this list of its members.

/// Lists the fields of the struct or the message `Type`, each a `FIELD` or a `FIELD_AS`.
#define FIELDS(Type, ...)                   \
    template <>                             \
    struct Fields<Type> {                   \
        using T = Type;                     \
                                            \
        static auto fields() {              \
            return std::tuple{__VA_ARGS__}; \
        }                                   \
    }

/// A field of the native `member`, which a ref gets with the `getter`.
///
/// # Note
/// - A buf or a mut sets it with the `setter`, and clears it with the `clearer`.
/// - The functions that change its elements have the `name`. (ex: `set_<name>_at`)
#define FIELD_OF(member, getter, setter, clearer, name)                                          \
    field(                                                                                       \
        &T::member,                                                                              \
        [](const auto& ref) {                                                                    \
            return ref.getter();                                                                 \
        },                                                                                       \
        [](auto& form, const auto& value) -> decltype(form.setter(value)) {                      \
            return form.setter(value);                                                           \
        },                                                                                       \
        [](auto& form) -> decltype(form.clearer()) {                                             \
            form.clearer();                                                                      \
        },                                                                                       \
        elements(                                                                                \
            [](auto& form, std::size_t index, const auto& value)                                 \
                -> decltype(form.set_##name##_at(index, value)) {                                \
                return form.set_##name##_at(index, value);                                       \
            },                                                                                   \
            [](auto& form, const auto& value) -> decltype(form.add_##name##_element(value)) {    \
                return form.add_##name##_element(value);                                         \
            },                                                                                   \
            [](auto& form, const auto& value) -> decltype(form.remove_##name##_element(value)) { \
                return form.remove_##name##_element(value);                                      \
            },                                                                                   \
            [](auto& form, const auto& key, const auto& value)                                   \
                -> decltype(form.set_##name##_entry(key, value)) {                               \
                return form.set_##name##_entry(key, value);                                      \
            },                                                                                   \
            [](auto& form, const auto& key) -> decltype(form.remove_##name##_entry(key)) {       \
                return form.remove_##name##_entry(key);                                          \
            }))

/// A field of the native `member`, which a ref gets with the `getter`.
///
/// # Note
/// - A buf or a mut sets it with `set_<name>`, and clears it with `clear_<name>`.
#define FIELD_AS(member, getter, name) FIELD_OF(member, getter, set_##name, clear_##name, name)

/// A field whose native member, getter and setter have the `name`.
#define FIELD(name) FIELD_AS(name, name, name)

/// Lists the cases of the variant `Type`, each a `VALUE_CASE` or an `EMPTY_CASE`.
#define VARIANT(Type, ...)                  \
    template <>                             \
    struct Fields<Type> {                   \
        using T = Type;                     \
                                            \
        static auto cases() {               \
            return std::tuple{__VA_ARGS__}; \
        }                                   \
    }

/// A case with a value of the native struct `Case`, which a ref gets with `as_<name>`.
#define VALUE_CASE(Case, name)             \
    value_case<T::Case>(                   \
        [](const auto& ref) {              \
            return ref.as_##name();        \
        },                                 \
        [](auto& buf, const auto& value) { \
            return buf.set_##name(value);  \
        })

/// A case without a value of the native struct `Case`, which a ref checks with `is_<name>`.
#define EMPTY_CASE(Case, name)      \
    empty_case<T::Case>(            \
        [](const auto& ref) {       \
            return ref.is_##name(); \
        },                          \
        [](auto& buf) {             \
            buf.set_##name();       \
        })

namespace test {

FIELDS(::boxing::BoxedFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four), FIELD(five));
FIELDS(::boxing::BoxedMessage, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::boxing::BoxedPoint, FIELD(point));
FIELDS(::boxing::BoxedPoints, FIELD(points));
VARIANT(::boxing::BoxedVariant, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three));
VARIANT(::boxing::Chain, EMPTY_CASE(End, end), VALUE_CASE(Next, next));
VARIANT(::boxing::Expression, VALUE_CASE(Number, number), VALUE_CASE(Negate, negate),
        VALUE_CASE(Pair, pair), VALUE_CASE(All, all));
FIELDS(::boxing::Fork, FIELD(value), FIELD(branches));
FIELDS(::boxing::LargeMessage, FIELD(large));
FIELDS(::boxing::LargeStruct, FIELD(large));
VARIANT(::boxing::LargeVariant, VALUE_CASE(Large, large));
FIELDS(::boxing::Link, FIELD(value), FIELD(rest));
FIELDS(::boxing::Node, FIELD(value), FIELD(next));
FIELDS(::boxing::Point, FIELD(x), FIELD(y));
FIELDS(::boxing::Tree, FIELD(value), FIELD(left), FIELD(right));
// The deprecated types and members are tested like the others, without their warnings.
PROTO_PACKET_ALLOW_DEPRECATED_BEGIN
VARIANT(::deprecated::Amount, VALUE_CASE(Number, number), VALUE_CASE(OldNumber, old_number),
        EMPTY_CASE(Nothing, nothing));
FIELDS(::deprecated::Holder, FIELD(point));
FIELDS(::deprecated::Keyword, FIELD(deprecated));
FIELDS(::deprecated::Label, FIELD(text), FIELD(old_text));
FIELDS(::deprecated::OldLabel, FIELD(text));
FIELDS(::deprecated::OldPoint, FIELD(x));
FIELDS(::deprecated::Sizes, FIELD(width), FIELD(old_width), FIELD(old_names));
PROTO_PACKET_ALLOW_DEPRECATED_END
FIELDS(::enums::fields::EnumCollections, FIELD(one), FIELD(two), FIELD(three), FIELD(four));
FIELDS(::enums::fields::EnumFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four));
FIELDS(::enums::fields::EnumMessage, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::generic_names::messages::A, FIELD(one));
FIELDS(::generic_names::structs::A, FIELD(one));
VARIANT(::generic_names::variants::A, VALUE_CASE(One, one));
VARIANT(::generic_names::variants::E, EMPTY_CASE(None, none), VALUE_CASE(One, one));
FIELDS(::imports::Aliases, FIELD(empty_struct), FIELD(empty_message), FIELD(point),
       FIELD(boxing_point));
FIELDS(::levels::messages::Vine, FIELD(length), FIELD(leaf), FIELD(bud), FIELD(buds),
       FIELD(next));
FIELDS(::levels::structs::Branch, FIELD(leaf), FIELD(twig), FIELD(bud), FIELD(pair), FIELD(buds),
       FIELD(labels), FIELD(next));
FIELDS(::levels::structs::Bud, FIELD(leaf));
FIELDS(::levels::structs::Leaf, FIELD(value));
FIELDS(::levels::structs::Pot, FIELD(bud), FIELD(buds));
FIELDS(::levels::structs::Twig, FIELD(leaf));
VARIANT(::levels::variants::Fruit, VALUE_CASE(Seed, seed), VALUE_CASE(Leaf, leaf),
        VALUE_CASE(Bud, bud), VALUE_CASE(Buds, buds), VALUE_CASE(Inner, inner));
FIELDS(::messages::collections::Collections, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight), FIELD(nine), FIELD(ten));
FIELDS(::messages::collections::Entry, FIELD(key), FIELD(value));
FIELDS(::messages::empty::Empty);
FIELDS(::messages::fields::FloatFields, FIELD(one), FIELD(two));
FIELDS(::messages::fields::GeneralFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four));
FIELDS(::messages::fields::IntegerFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight), FIELD(nine), FIELD(ten));
FIELDS(::messages::fields::ListFields, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::messages::fields::NamedFields, FIELD(one));
FIELDS(::messages::fields::TimeFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five));
FIELDS(::messages::names::ClearNames, FIELD(name), FIELD(clear_name));
FIELDS(::messages::names::FunctionNames, FIELD_AS(default_, default_, default),
       FIELD_AS(new_, new_, new), FIELD(validate), FIELD(as_bytes),
       FIELD_OF(unknown_fields_, unknown_fields_, set_unknown_fields, clear_unknown_fields_,
                unknown_fields),
       FIELD(encode_to_vec), FIELD(min), FIELD(into));
FIELDS(::messages::nested::Label, FIELD(text));
FIELDS(::messages::nested::MessageFields, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::messages::nested::NamedFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five));
FIELDS(::messages::optional_fields::FloatFields, FIELD(one), FIELD(two));
FIELDS(::messages::optional_fields::GeneralFields, FIELD(one), FIELD(two), FIELD(three),
       FIELD(four));
FIELDS(::messages::optional_fields::IntegerFields, FIELD(one), FIELD(two), FIELD(three),
       FIELD(four), FIELD(five), FIELD(six), FIELD(seven), FIELD(eight), FIELD(nine), FIELD(ten));
FIELDS(::messages::optional_fields::ListFields, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::messages::optional_fields::NamedFields, FIELD(one));
FIELDS(::messages::optional_fields::TimeFields, FIELD(one), FIELD(two), FIELD(three),
       FIELD(four), FIELD(five));
FIELDS(::messages::tags::EdgeTags, FIELD(min), FIELD(max));
FIELDS(::messages::tags::UnorderedTags, FIELD(three), FIELD(one), FIELD(two));
FIELDS(::messages::versions::VersionOne, FIELD(id), FIELD(name));
FIELDS(::messages::versions::VersionTwo, FIELD(is_new), FIELD(id), FIELD(score), FIELD(name),
       FIELD(notes));
VARIANT(::numbers::big_ints::BigIntCase, VALUE_CASE(Value, value), VALUE_CASE(List, list));
FIELDS(::numbers::big_ints::BigIntFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six));
FIELDS(::numbers::big_ints::BigIntMessage, FIELD(one), FIELD(two), FIELD(three));
VARIANT(::numbers::fixed::FixedCase, VALUE_CASE(Small, small), VALUE_CASE(Large, large));
FIELDS(::numbers::fixed::FixedFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight), FIELD(nine), FIELD(ten));
FIELDS(::numbers::fixed::FixedMessage, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::numbers::fixed::Prices, FIELD(low), FIELD(high));
VARIANT(::numbers::floats::FloatCase, VALUE_CASE(Half, half), VALUE_CASE(Quad, quad));
FIELDS(::numbers::floats::FloatFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight), FIELD(nine), FIELD(ten));
FIELDS(::numbers::floats::FloatMessage, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::numbers::floats::Halves, FIELD(a), FIELD(b));
FIELDS(::numbers::floats::Quads, FIELD(a), FIELD(b));
FIELDS(::numbers::probabilities::Odds, FIELD(win), FIELD(loss));
VARIANT(::numbers::probabilities::ProbabilityCase, VALUE_CASE(Eight, eight),
        VALUE_CASE(ThirtyTwo, thirty_two));
FIELDS(::numbers::probabilities::ProbabilityFields, FIELD(one), FIELD(two), FIELD(three),
       FIELD(four), FIELD(five), FIELD(six), FIELD(seven), FIELD(eight));
FIELDS(::numbers::probabilities::ProbabilityMessage, FIELD(one), FIELD(two));
FIELDS(::renames::Camel, FIELD_AS(fooBar, fooBar, foo_bar));
FIELDS(::renames::Coords, FIELD(x), FIELD(y), FIELD(set_y));
FIELDS(::renames::Labeled, FIELD(name), FIELD(link));
FIELDS(::renames::Node, FIELD(value));
FIELDS(::renames::NodeLink, FIELD(node));
VARIANT(::renames::Value, VALUE_CASE(Number, number), VALUE_CASE(Unrecognized, unrecognized));
FIELDS(::services::GreetRequest, FIELD(name));
FIELDS(::services::GreetResponse, FIELD(greeting));
FIELDS(::structs::arrays::ArrayFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight));
FIELDS(::structs::bitsets::BitsetFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four));
FIELDS(::structs::bitsets::BitsetMessage, FIELD(one));
VARIANT(::structs::bitsets::BitsetVariant, VALUE_CASE(Bits, bits));
FIELDS(::structs::empty::Empty);
FIELDS(::structs::fields::FloatFields, FIELD(one), FIELD(two));
FIELDS(::structs::fields::GeneralFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four));
FIELDS(::structs::fields::IntegerFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight), FIELD(nine), FIELD(ten));
FIELDS(::structs::fields::ListFields, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::structs::fields::NamedFields, FIELD(one));
FIELDS(::structs::fields::TimeFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five));
FIELDS(::structs::keys::KeyOrder, FIELD_AS(signed_, signed_, signed), FIELD(chars),
       FIELD(floats), FIELD(dates), FIELD(ids), FIELD(lists), FIELD(arrays), FIELD(maps),
       FIELD(pairs), FIELD(labeled));
FIELDS(::structs::keys::Labeled, FIELD(label), FIELD(number));
FIELDS(::structs::keys::Pair, FIELD(first), FIELD(second));
FIELDS(::structs::layout::FlagHolder, FIELD(first), FIELD(flags), FIELD(last));
FIELDS(::structs::layout::Flags, FIELD(set), FIELD(count));
FIELDS(::structs::layout::ManyBits, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight), FIELD(nine), FIELD(ten));
FIELDS(::structs::layout::OddArrays, FIELD(flags), FIELD(empties), FIELD(last));
FIELDS(::structs::layout::TextHolder, FIELD(id), FIELD(texts), FIELD(note));
FIELDS(::structs::layout::Texts, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::structs::lists::ListFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight));
FIELDS(::structs::lists::Tree, FIELD(value), FIELD(children));
FIELDS(::structs::maps::MapFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven));
FIELDS(::structs::names::ClearNames, FIELD(name), FIELD(clear_name));
FIELDS(::structs::names::FunctionNames, FIELD_AS(new_, new_, new),
       FIELD_AS(decode, decode_, decode), FIELD(as_bytes), FIELD(min), FIELD(into));
FIELDS(::structs::names::KeywordNames, FIELD(option));
FIELDS(::structs::nested::Point, FIELD(x), FIELD(y));
FIELDS(::structs::nested::StructFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four));
FIELDS(::structs::optional_fields::FloatFields, FIELD(one), FIELD(two));
FIELDS(::structs::optional_fields::GeneralFields, FIELD(one), FIELD(two), FIELD(three),
       FIELD(four));
FIELDS(::structs::optional_fields::IntegerFields, FIELD(one), FIELD(two), FIELD(three),
       FIELD(four), FIELD(five), FIELD(six), FIELD(seven), FIELD(eight), FIELD(nine), FIELD(ten));
FIELDS(::structs::optional_fields::ListFields, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::structs::optional_fields::NamedFields, FIELD(one));
FIELDS(::structs::optional_fields::TimeFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five));
FIELDS(::structs::optional_values::OptionalValues, FIELD(one), FIELD(two), FIELD(three),
       FIELD(four), FIELD(five), FIELD(six), FIELD(seven), FIELD(eight));
VARIANT(::structs::optional_values::Shape, VALUE_CASE(Circle, circle), VALUE_CASE(Name, name));
FIELDS(::structs::plain::Glyph, FIELD(character), FIELD(width), FIELD(id));
FIELDS(::structs::plain::Letters, FIELD(first), FIELD(second));
FIELDS(::structs::plain::Padded, FIELD(small), FIELD(large));
FIELDS(::structs::plain::PlainLists, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight));
FIELDS(::structs::plain::Triangle, FIELD(corners), FIELD(normal));
FIELDS(::structs::plain::Vector, FIELD(x), FIELD(y), FIELD(z));
FIELDS(::structs::plain::Weighted, FIELD(id), FIELD(weight));
FIELDS(::structs::plain::Wide, FIELD(x), FIELD(y));
FIELDS(::structs::sets::SetFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five), FIELD(six), FIELD(seven), FIELD(eight));
FIELDS(::structs::types::SpecialTypes, FIELD(one), FIELD(two));
FIELDS(::time_of_day::Hours, FIELD(opens), FIELD(closes));
VARIANT(::time_of_day::TimeOfDayCase, VALUE_CASE(One, one));
FIELDS(::time_of_day::TimeOfDayFields, FIELD(one), FIELD(two), FIELD(three), FIELD(four),
       FIELD(five));
FIELDS(::time_of_day::TimeOfDayMessage, FIELD(one));
VARIANT(::variants::cases::FloatCases, VALUE_CASE(One, one), VALUE_CASE(Two, two));
VARIANT(::variants::cases::GeneralCases, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three), VALUE_CASE(Four, four));
VARIANT(::variants::cases::IntegerCases, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three), VALUE_CASE(Four, four), VALUE_CASE(Five, five),
        VALUE_CASE(Six, six), VALUE_CASE(Seven, seven), VALUE_CASE(Eight, eight),
        VALUE_CASE(Nine, nine), VALUE_CASE(Ten, ten));
VARIANT(::variants::cases::ListCases, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three), VALUE_CASE(Four, four));
VARIANT(::variants::cases::NamedCases, VALUE_CASE(One, one));
VARIANT(::variants::cases::TimeCases, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three), VALUE_CASE(Four, four), VALUE_CASE(Five, five));
VARIANT(::variants::empty_cases::Signal, EMPTY_CASE(Start, start), EMPTY_CASE(Stop, stop));
VARIANT(::variants::empty_cases::Value, EMPTY_CASE(None, none), VALUE_CASE(Number, number),
        EMPTY_CASE(Unknown, unknown));
FIELDS(::variants::fields::VariantFields, FIELD(one), FIELD(two), FIELD(three));
FIELDS(::variants::fields::VariantMessage, FIELD(one), FIELD(two), FIELD(three));
VARIANT(::variants::names::EmptyFormNames, EMPTY_CASE(Ref, ref), EMPTY_CASE(View, view));
VARIANT(::variants::names::FunctionNames, VALUE_CASE(Bytes, bytes), VALUE_CASE(Ref, ref),
        VALUE_CASE(Variant, variant), VALUE_CASE(View, view));
VARIANT(::variants::optional_cases::FloatCases, VALUE_CASE(One, one), VALUE_CASE(Two, two));
VARIANT(::variants::optional_cases::GeneralCases, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three), VALUE_CASE(Four, four));
VARIANT(::variants::optional_cases::IntegerCases, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three), VALUE_CASE(Four, four), VALUE_CASE(Five, five),
        VALUE_CASE(Six, six), VALUE_CASE(Seven, seven), VALUE_CASE(Eight, eight),
        VALUE_CASE(Nine, nine), VALUE_CASE(Ten, ten));
VARIANT(::variants::optional_cases::ListCases, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three));
VARIANT(::variants::optional_cases::NamedCases, VALUE_CASE(One, one));
VARIANT(::variants::optional_cases::TimeCases, VALUE_CASE(One, one), VALUE_CASE(Two, two),
        VALUE_CASE(Three, three), VALUE_CASE(Four, four), VALUE_CASE(Five, five));
VARIANT(::variants::shapes::Empty);
VARIANT(::variants::shapes::Shape, VALUE_CASE(Circle, circle), VALUE_CASE(Square, square),
        VALUE_CASE(Text, text), VALUE_CASE(Flag, flag));
VARIANT(::variants::shapes::ShapeTwo, VALUE_CASE(Circle, circle), VALUE_CASE(Square, square),
        VALUE_CASE(Text, text), VALUE_CASE(Flag, flag), VALUE_CASE(Polygon, polygon));

} // namespace test
