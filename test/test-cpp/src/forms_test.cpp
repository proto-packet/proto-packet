#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <limits>
#include <numeric>
#include <optional>
#include <ranges>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "boxing/boxed_fields.hpp"
#include "boxing/boxed_points.hpp"
#include "boxing/expression.hpp"
#include "boxing/fork.hpp"
#include "boxing/node.hpp"
#include "enums/colors/color.hpp"
#include "enums/colors/level.hpp"
#include "enums/fields/enum_collections.hpp"
#include "enums/fields/enum_message.hpp"
#include "forms.hpp"
#include "messages/collections/collections.hpp"
#include "messages/fields/integer_fields.hpp"
#include "messages/nested/message_fields.hpp"
#include "messages/nested/named_fields.hpp"
#include "messages/optional_fields/list_fields.hpp"
#include "messages/tags/edge_tags.hpp"
#include "messages/tags/unordered_tags.hpp"
#include "messages/versions/version_one.hpp"
#include "messages/versions/version_two.hpp"
#include "structs/arrays/array_fields.hpp"
#include "structs/fields/general_fields.hpp"
#include "structs/fields/integer_fields.hpp"
#include "structs/lists/list_fields.hpp"
#include "structs/lists/tree.hpp"
#include "structs/maps/map_fields.hpp"
#include "structs/nested/struct_fields.hpp"
#include "structs/optional_fields/general_fields.hpp"
#include "structs/optional_fields/integer_fields.hpp"
#include "structs/sets/set_fields.hpp"
#include "test.hpp"
#include "variants/cases/list_cases.hpp"
#include "variants/shapes/shape.hpp"
#include "variants/shapes/shape_two.hpp"

using enums::colors::Color;
using enums::colors::Level;
using proto_packet::Error;
using proto_packet::build::List;
using proto_packet::build::Map;
using structs::nested::Point;
using structs::types::SpecialTypes;
using structs::types::SpecialTypesBuilder;

namespace {

constexpr std::uint32_t u32_max = std::numeric_limits<std::uint32_t>::max();

/// Checks that the `builder` of a `T` and a buf of it encode to the bytes of the `native` value.
template <typename T, typename B>
void check_builder(const B& builder, const T& native) {
    const std::vector<std::uint8_t> bytes = test::encoded(native);
    test::check_encodes<T>(builder, bytes);
    const proto_packet::Result<test::BufOf<T>> buf = test::BufOf<T>::from(builder);
    CHECK_OK(buf);
    CHECK_EQ(test::copy(buf->bytes()), bytes);
}

/// Gets a uuid whose bytes are 1 to 16.
proto_packet::Uuid uuid() {
    proto_packet::Uuid id;
    std::iota(id.bytes.begin(), id.bytes.end(), std::uint8_t{1});
    return id;
}

/// Gets an entry with the `key` and the `value`.
messages::collections::Entry new_entry(std::string key, std::uint32_t value) {
    messages::collections::Entry result;
    result.key = std::move(key);
    result.value = value;
    return result;
}

/// Gets a label with the `text`.
messages::nested::Label new_label(std::string text) {
    messages::nested::Label result;
    result.text = std::move(text);
    return result;
}

/// Gets the builder of the `tree`, which maps the children with itself.
structs::lists::TreeBuilder tree_builder(const structs::lists::Tree& tree) {
    return {
        .value = tree.value,
        .children = List<structs::lists::TreeBuilder>::mapped(tree.children, &tree_builder),
    };
}

/// Gets a struct of lists with each kind of element.
structs::lists::ListFields list_fields() {
    return {
        .one = {1, 2, u32_max},
        .two = {true, false},
        .three = {"a", "", "long text"},
        .four = {Point{.x = 1, .y = 2}, Point{.x = 3, .y = 4}},
        .five = {SpecialTypes{.one = uuid(), .two = "x"}, SpecialTypes{}},
        .six = {{1, 2}, {}, {9, 9, 9, 9, 9}},
        .seven = std::vector<std::uint16_t>{5},
        .eight = {structs::empty::Empty{}, structs::empty::Empty{}},
    };
}

/// Gets a message of the second version, with every field.
messages::versions::VersionTwo version_two() {
    messages::versions::VersionTwo two;
    two.is_new = true;
    two.id = 7;
    two.score = 1.5F;
    two.name = "seven";
    two.notes = std::vector<std::string>{"a", "b"};
    return two;
}

/// A generator of pseudo-random numbers, so a test goes through many orders of changes.
///
/// # Note
/// - The numbers are the same each time.
class Steps {
public:
    /// Creates the generator with the `state`.
    explicit Steps(std::uint64_t state)
        : state_(state) {}

    /// Gets the next number below the `limit`.
    std::uint64_t next(std::uint64_t limit) {
        state_ = state_ * 6364136223846793005U + 1442695040888963407U;
        return (state_ >> 33U) % limit;
    }

    /// Gets the next number of 64 bits, from three steps.
    std::uint64_t next_bits() {
        const std::uint64_t high = next(std::uint64_t{1} << 31U);
        const std::uint64_t middle = next(std::uint64_t{1} << 31U);
        const std::uint64_t low = next(4);
        return (high << 33U) | (middle << 2U) | low;
    }

private:
    std::uint64_t state_;
};

/// Gets a number of 128 bits with the `value` as its high half.
proto_packet::u128 wide(std::uint64_t value) {
    return (proto_packet::u128{value} << 64U) | proto_packet::u128{~value};
}

/// Gets the `value` as a `T`, which is absent if the `value` is.
template <typename T, typename F = std::identity>
std::optional<T> narrow(std::optional<std::uint64_t> value, F map = {}) {
    if (!value) {
        return std::nullopt;
    }
    return static_cast<T>(map(*value));
}

/// Sets a field of the `buf` and the `member` of its native value to the `value`.
///
/// # Note
/// - The `set` and the `clear` functions are the buf's.
template <typename B, typename S, typename V>
void set_both(B& buf, S set, void (B::*clear)(), std::optional<V>& member,
              const std::optional<V>& value) {
    member = value;
    if (value) {
        CHECK_EQ((buf.*set)(*value), Error::None);
    } else {
        (buf.*clear)();
    }
}

/// Checks if a mut `M` has a setter of the `three` field.
template <typename M, typename V>
concept SetsThree = requires(M& form, const V& value) { form.set_three(value); };

} // namespace

/// A builder of a message writes its fields in the order of their tag numbers.
TEST(builder_message_tags) {
    using messages::tags::EdgeTags;
    using messages::tags::EdgeTagsBuilder;
    using messages::tags::UnorderedTags;
    using messages::tags::UnorderedTagsBuilder;

    UnorderedTagsBuilder builder{.three = "c", .one = "a", .two = "bb"};
    UnorderedTags native;
    native.three = "c";
    native.one = "a";
    native.two = "bb";
    check_builder(builder, native);
    builder.one.reset();
    builder.two = "";
    native.one.reset();
    native.two = "";
    check_builder(builder, native);

    EdgeTags edges;
    edges.min = 1;
    edges.max = u32_max;
    check_builder(EdgeTagsBuilder{.min = 1, .max = u32_max}, edges);
    edges.min.reset();
    edges.max = 0;
    check_builder(EdgeTagsBuilder{.min = std::nullopt, .max = 0}, edges);
}

/// A builder holds the builders of its nested types, and a boxed one by reference.
TEST(builder_message_nested) {
    using messages::nested::LabelBuilder;
    using messages::nested::MessageFields;
    using messages::nested::MessageFieldsBuilder;
    using messages::nested::NamedFields;
    using messages::nested::NamedFieldsBuilder;

    const NamedFieldsBuilder inner{
        .one = {}, .two = {}, .three = LabelBuilder{}, .four = {}, .five = {}};
    const NamedFieldsBuilder builder{
        .one = Point{.x = 1, .y = 2},
        .two = SpecialTypesBuilder{.one = uuid(), .two = "ab"},
        .three = LabelBuilder{.text = "a"},
        .four = structs::empty::Empty{},
        .five = std::cref(inner),
    };
    NamedFields inner_native;
    inner_native.three = messages::nested::Label{};
    NamedFields native;
    native.one = Point{.x = 1, .y = 2};
    native.two = SpecialTypes{.one = uuid(), .two = "ab"};
    native.three = new_label("a");
    native.four = structs::empty::Empty{};
    native.five = inner_native;
    check_builder(builder, native);

    NamedFields outer;
    outer.five = native;
    check_builder(
        NamedFieldsBuilder{
            .one = {}, .two = {}, .three = {}, .four = {}, .five = std::cref(builder)},
        outer);

    check_builder(MessageFieldsBuilder{.one = {}, .two = std::nullopt, .three = u32_max},
                  MessageFields{.one = {}, .two = std::nullopt, .three = u32_max});
    check_builder(
        MessageFieldsBuilder{
            .one = LabelBuilder{.text = "longer text"},
            .two = LabelBuilder{.text = ""},
            .three = 0,
        },
        MessageFields{.one = new_label("longer text"), .two = new_label(""), .three = 0});
}

/// A builder holds the ranges of its collections, which are present when they are empty.
TEST(builder_message_collections) {
    using messages::collections::Collections;
    using messages::collections::CollectionsBuilder;
    using messages::collections::Entry;
    using messages::collections::EntryBuilder;

    check_builder(CollectionsBuilder{}, Collections{});

    const std::array<std::uint32_t, 2> one{1, 2};
    const std::array<std::string_view, 2> two{"a", ""};
    const std::array<EntryBuilder, 2> three{EntryBuilder{.key = "k", .value = 1}, EntryBuilder{}};
    const std::array<std::uint16_t, 3> four{1, 2, 3};
    const std::array<bool, 10> five{true, false, true, false, true, false, true, false, true, true};
    const std::array<std::string_view, 2> six{"x", "yz"};
    const std::array<std::pair<std::string_view, std::uint32_t>, 2> seven{{{"a", 1}, {"b", 2}}};
    const std::array<std::pair<EntryBuilder, EntryBuilder>, 2> eight{{
        {EntryBuilder{}, EntryBuilder{}},
        {EntryBuilder{.key = "k", .value = 1}, EntryBuilder{.key = "v", .value = 2}},
    }};
    const std::array<EntryBuilder, 2> nine{EntryBuilder{.key = "a", .value = 1}, EntryBuilder{}};
    const std::array<EntryBuilder, 2> ten{EntryBuilder{}, EntryBuilder{.key = "k", .value = 1}};
    CollectionsBuilder builder;
    builder.one = one;
    builder.two = two;
    builder.three = three;
    builder.four = four;
    builder.five = five;
    builder.six = six;
    builder.seven = seven;
    builder.eight = eight;
    builder.nine = nine;
    builder.ten = ten;
    Collections native;
    native.one = std::vector<std::uint32_t>{1, 2};
    native.two = std::vector<std::string>{"a", ""};
    native.three = std::vector<Entry>{new_entry("k", 1), Entry{}};
    native.four = four;
    native.five = five;
    native.six = std::array<std::string, 2>{"x", "yz"};
    native.seven = proto_packet::Map<std::string, std::uint32_t>{{"a", 1}, {"b", 2}};
    native.eight = proto_packet::Map<Entry, Entry>{
        {Entry{}, Entry{}},
        {new_entry("k", 1), new_entry("v", 2)},
    };
    native.nine = std::array<Entry, 2>{new_entry("a", 1), Entry{}};
    native.ten = proto_packet::Set<Entry>{new_entry("k", 1), Entry{}};
    check_builder(builder, native);

    CollectionsBuilder empty;
    empty.one.emplace();
    empty.two.emplace();
    empty.three.emplace();
    empty.seven.emplace();
    empty.eight.emplace();
    empty.ten.emplace();
    Collections empty_native;
    empty_native.one.emplace();
    empty_native.two.emplace();
    empty_native.three.emplace();
    empty_native.seven.emplace();
    empty_native.eight.emplace();
    empty_native.ten.emplace();
    check_builder(empty, empty_native);

    const std::array<Color, 2> colors{Color::Red, Color::Blue};
    const proto_packet::Map<Color, Level> levels{{Color::Green, Level::High}};
    enums::fields::EnumMessage enum_native;
    enum_native.one = Color::Blue;
    enum_native.two = std::vector<Color>{Color::Red, Color::Blue};
    enum_native.three = levels;
    const enums::fields::EnumMessageBuilder enum_builder{
        .one = Color::Blue,
        .two = colors,
        .three = levels,
    };
    check_builder(enum_builder, enum_native);
}

/// A builder of a struct holds its fields, and a plain struct is its own builder.
TEST(builder_structs) {
    using structs::nested::StructFields;
    using structs::nested::StructFieldsBuilder;
    using OptionalGeneral = structs::optional_fields::GeneralFields;
    using OptionalGeneralBuilder = structs::optional_fields::GeneralFieldsBuilder;

    static_assert(!test::HasBuilder<Point>);
    static_assert(test::HasBuilder<StructFields>);

    for (const std::string_view two : std::array<std::string_view, 3>{"", "a", "long text"}) {
        check_builder(SpecialTypesBuilder{.one = uuid(), .two = two},
                      SpecialTypes{.one = uuid(), .two = std::string(two)});
    }

    const proto_packet::Uuid nil{};
    check_builder(OptionalGeneralBuilder{}, OptionalGeneral{});
    check_builder(OptionalGeneralBuilder{.one = false, .two = nil, .three = U'\0', .four = ""},
                  OptionalGeneral{.one = false, .two = nil, .three = U'\0', .four = ""});
    check_builder(
        OptionalGeneralBuilder{.one = true, .two = uuid(), .three = std::nullopt, .four = "text"},
        OptionalGeneral{.one = true, .two = uuid(), .three = std::nullopt, .four = "text"});

    check_builder(
        StructFieldsBuilder{
            .one = Point{.x = 1, .y = 2},
            .two = std::nullopt,
            .three = SpecialTypesBuilder{.one = uuid(), .two = "a"},
            .four = std::nullopt,
        },
        StructFields{
            .one = Point{.x = 1, .y = 2},
            .two = std::nullopt,
            .three = SpecialTypes{.one = uuid(), .two = "a"},
            .four = std::nullopt,
        });
    check_builder(
        StructFieldsBuilder{
            .one = Point{},
            .two = Point{.x = 3, .y = 4},
            .three = SpecialTypesBuilder{.one = {}, .two = ""},
            .four = SpecialTypesBuilder{.one = uuid(), .two = "bc"},
        },
        StructFields{
            .one = Point{},
            .two = Point{.x = 3, .y = 4},
            .three = SpecialTypes{},
            .four = SpecialTypes{.one = uuid(), .two = "bc"},
        });
}

/// A builder of a struct holds ranges of the sources of its lists, and can hold a list of itself.
TEST(builder_struct_lists) {
    using structs::lists::ListFields;
    using structs::lists::ListFieldsBuilder;
    using structs::lists::Tree;
    using structs::lists::TreeBuilder;

    check_builder(ListFieldsBuilder{}, ListFields{});

    const std::array<std::uint32_t, 3> one{1, 2, u32_max};
    const std::array<bool, 2> two{true, false};
    const std::array<std::string_view, 3> three{"a", "", "long text"};
    const std::array<Point, 2> four{Point{.x = 1, .y = 2}, Point{.x = 3, .y = 4}};
    const std::array<SpecialTypesBuilder, 2> five{
        SpecialTypesBuilder{.one = uuid(), .two = "x"},
        SpecialTypesBuilder{.one = {}, .two = ""},
    };
    const std::array<std::uint8_t, 2> six_first{1, 2};
    const std::array<std::uint8_t, 5> six_last{9, 9, 9, 9, 9};
    const std::array<proto_packet::Bytes, 3> six{six_first, proto_packet::Bytes(), six_last};
    const std::array<std::uint16_t, 1> seven{5};
    const std::array<structs::empty::Empty, 2> eight{};
    check_builder(
        ListFieldsBuilder{
            .one = one,
            .two = two,
            .three = three,
            .four = four,
            .five = five,
            .six = six,
            .seven = seven,
            .eight = eight,
        },
        list_fields());

    const std::array<TreeBuilder, 2> leaves{
        TreeBuilder{.value = 3, .children = {}},
        TreeBuilder{.value = 4, .children = {}},
    };
    const std::array<TreeBuilder, 2> children{
        TreeBuilder{.value = 2, .children = leaves},
        TreeBuilder{.value = 5, .children = {}},
    };
    const Tree tree{
        .value = 1,
        .children = {
            Tree{
                .value = 2,
                .children = {Tree{.value = 3, .children = {}}, Tree{.value = 4, .children = {}}},
            },
            Tree{.value = 5, .children = {}},
        },
    };
    check_builder(TreeBuilder{.value = 1, .children = children}, tree);
}

/// An array of a builder is checked for its number of elements when it is encoded.
TEST(builder_struct_arrays_and_maps) {
    using structs::arrays::ArrayFields;
    using structs::arrays::ArrayFieldsBuilder;
    using structs::maps::MapFields;
    using structs::maps::MapFieldsBuilder;

    const std::array<float, 3> one{1.0F, 2.0F, std::numeric_limits<float>::quiet_NaN()};
    const std::array<bool, 2> two{true, false};
    const std::array<Point, 2> three{Point{.x = 1, .y = 2}, Point{.x = 3, .y = 4}};
    const std::array<std::array<std::uint8_t, 3>, 2> four{{{1, 2, 3}, {4, 5, 6}}};
    const std::array<std::uint16_t, 4> five{7, 8, 9, 10};
    const std::array<std::array<std::uint32_t, 2>, 2> six{{{1, 2}, {u32_max, 0}}};
    const std::array<std::string_view, 2> seven{"a", "bc"};
    const std::array<std::uint8_t, 1> eight_first{1};
    const std::array<proto_packet::Bytes, 2> eight{eight_first, proto_packet::Bytes()};
    ArrayFieldsBuilder builder{
        .one = one,
        .two = two,
        .three = three,
        .four = four,
        .five = five,
        .six = six,
        .seven = seven,
        .eight = eight,
    };
    ArrayFields native{
        .one = one,
        .two = two,
        .three = three,
        .four = four,
        .five = five,
        .six = {six.begin(), six.end()},
        .seven = {"a", "bc"},
        .eight = std::array<std::vector<std::uint8_t>, 2>{std::vector<std::uint8_t>{1}, {}},
    };
    check_builder(builder, native);

    builder.five = std::nullopt;
    builder.six = {};
    builder.eight = std::nullopt;
    native.five = std::nullopt;
    native.six.clear();
    native.eight = std::nullopt;
    check_builder(builder, native);

    const std::array<float, 2> fewer{};
    const std::array<float, 4> more{};
    builder.one = fewer;
    CHECK_ERROR(proto_packet::build::encoded_len<ArrayFields>(builder), Error::TooShort);
    builder.one = more;
    CHECK_ERROR(proto_packet::build::encode<ArrayFields>(builder), Error::TooLong);

    const proto_packet::Map<std::uint32_t, std::uint64_t> map_one{
        {3, 0},
        {1, std::numeric_limits<std::uint64_t>::max()},
    };
    const std::array<std::pair<std::string_view, std::string_view>, 2> map_two{{
        {"a", "x"},
        {"bc", ""},
    }};
    const std::array<std::pair<Point, SpecialTypesBuilder>, 1> map_three{{
        {Point{.x = 1, .y = 2}, SpecialTypesBuilder{.one = uuid(), .two = "y"}},
    }};
    const std::array<std::uint8_t, 1> key_four{1};
    const std::array<std::string_view, 1> value_four{"q"};
    const std::array<std::pair<proto_packet::Bytes, List<std::string_view>>, 1> map_four{{
        {key_four, value_four},
    }};
    const proto_packet::Map<std::uint8_t, proto_packet::Map<std::uint8_t, bool>> map_five{
        {7, {{1, true}, {2, false}}},
    };
    const proto_packet::Map<proto_packet::Uuid, std::array<float, 2>> map_six{
        {uuid(), {1.0F, 2.0F}},
    };
    const proto_packet::Map<std::uint32_t, structs::empty::Empty> map_seven{{5, {}}, {9, {}}};
    for (const bool has_six : {false, true}) {
        MapFieldsBuilder maps{
            .one = map_one,
            .two = map_two,
            .three = map_three,
            .four = map_four,
            .five = map_five,
            .six = std::nullopt,
            .seven = map_seven,
        };
        MapFields map_native{
            .one = map_one,
            .two = {{"a", "x"}, {"bc", ""}},
            .three = {{Point{.x = 1, .y = 2}, SpecialTypes{.one = uuid(), .two = "y"}}},
            .four = {{std::vector<std::uint8_t>{1}, std::vector<std::string>{"q"}}},
            .five = map_five,
            .six = std::nullopt,
            .seven = map_seven,
        };
        if (has_six) {
            maps.six = map_six;
            map_native.six = map_six;
        }
        check_builder(maps, map_native);
    }

    const std::array<Color, 3> colors{Color::Red, Color::Green, Color::Blue};
    const proto_packet::Map<Level, Color> levels{
        {Level::High, Color::Green},
        {Level::Low, Color::Red},
    };
    const std::array<Level, 2> sizes{Level::Max, Level::Low};
    check_builder(
        enums::fields::EnumCollectionsBuilder{
            .one = std::span(colors).first(2),
            .two = colors,
            .three = levels,
            .four = sizes,
        },
        enums::fields::EnumCollections{
            .one = {Color::Red, Color::Green},
            .two = colors,
            .three = levels,
            .four = sizes,
        });
}

/// A builder of a variant is one of the builders of its cases.
TEST(builder_variants) {
    using boxing::Expression;
    using boxing::ExpressionBuilder;
    using variants::cases::ListCases;
    using variants::cases::ListCasesBuilder;
    using variants::shapes::Shape;
    using variants::shapes::ShapeBuilder;
    using variants::shapes::ShapeTwo;
    using variants::shapes::ShapeTwoBuilder;

    check_builder(ShapeBuilder{ShapeBuilder::Circle{0}}, Shape{Shape::Circle{0}});
    check_builder(ShapeBuilder{ShapeBuilder::Circle{u32_max}}, Shape{Shape::Circle{u32_max}});
    check_builder(ShapeBuilder{ShapeBuilder::Square{Point{.x = 1, .y = 2}}},
                  Shape{Shape::Square{Point{.x = 1, .y = 2}}});
    check_builder(ShapeBuilder{ShapeBuilder::Text{""}}, Shape{Shape::Text{""}});
    check_builder(ShapeBuilder{ShapeBuilder::Text{"hi"}}, Shape{Shape::Text{"hi"}});
    check_builder(ShapeBuilder{ShapeBuilder::Flag{true}}, Shape{Shape::Flag{true}});
    const std::array<std::uint32_t, 3> sides{1, 2, 3};
    check_builder(ShapeTwoBuilder{ShapeTwoBuilder::Polygon{sides}},
                  ShapeTwo{ShapeTwo::Polygon{{1, 2, 3}}});
    check_builder(ShapeTwoBuilder{ShapeTwoBuilder::Polygon{}}, ShapeTwo{ShapeTwo::Polygon{}});

    const std::array<std::uint8_t, 3> bytes{1, 2, 3};
    check_builder(ListCasesBuilder{ListCasesBuilder::One{bytes}}, ListCases{ListCases::One{bytes}});
    const std::array<std::uint8_t, 2> more{4, 5};
    check_builder(ListCasesBuilder{ListCasesBuilder::Two{more}}, ListCases{ListCases::Two{{4, 5}}});
    const std::array<std::pair<std::string_view, std::uint8_t>, 2> entries{{{"a", 1}, {"b", 2}}};
    check_builder(ListCasesBuilder{ListCasesBuilder::Three{entries}},
                  ListCases{ListCases::Three{{{"a", 1}, {"b", 2}}}});
    const std::array<std::string_view, 2> names{"a", "b"};
    check_builder(ListCasesBuilder{ListCasesBuilder::Four{names}},
                  ListCases{ListCases::Four{{"a", "b"}}});
    check_builder(ListCasesBuilder{ListCasesBuilder::Four{}}, ListCases{ListCases::Four{}});

    // a boxed case holds a reference to a builder
    const ExpressionBuilder number{ExpressionBuilder::Number{-7}};
    const ExpressionBuilder negate{ExpressionBuilder::Negate{std::cref(number)}};
    const ExpressionBuilder two{ExpressionBuilder::Number{2}};
    const std::array<ExpressionBuilder, 2> pair{
        ExpressionBuilder{ExpressionBuilder::Number{1}},
        ExpressionBuilder{ExpressionBuilder::Negate{std::cref(two)}},
    };
    const std::array<ExpressionBuilder, 3> all{
        number,
        negate,
        ExpressionBuilder{ExpressionBuilder::All{}},
    };
    const Expression seven{Expression::Number{-7}};
    const Expression negated{Expression::Negate{seven}};
    check_builder(number, seven);
    check_builder(negate, negated);
    check_builder(ExpressionBuilder{ExpressionBuilder::Pair{pair}},
                  Expression{Expression::Pair{std::array<Expression, 2>{
                      Expression{Expression::Number{1}},
                      Expression{Expression::Negate{Expression{Expression::Number{2}}}},
                  }}});
    check_builder(ExpressionBuilder{ExpressionBuilder::All{all}},
                  Expression{Expression::All{{seven, negated, Expression{Expression::All{}}}}});
    CHECK_ERROR(proto_packet::build::encoded_len<Expression>(
                    ExpressionBuilder{ExpressionBuilder::Pair{all}}),
                Error::TooLong);
}

/// A boxed field of a builder holds a reference to its builder, or the source of a collection.
TEST(builder_boxed) {
    using boxing::BoxedFields;
    using boxing::BoxedFieldsBuilder;
    using boxing::BoxedPoint;
    using boxing::BoxedPointBuilder;
    using boxing::BoxedPoints;
    using boxing::BoxedPointsBuilder;
    using boxing::Fork;
    using boxing::ForkBuilder;
    using boxing::Node;
    using boxing::NodeBuilder;

    const boxing::Point point{.x = -1, .y = 2};
    const boxing::Point other{.x = 3, .y = 4};
    const std::array<std::uint16_t, 3> three{7, 8, 9};
    const std::array<std::string_view, 2> four{"a", "bc"};
    check_builder(
        BoxedFieldsBuilder{
            .one = std::cref(point),
            .two = std::nullopt,
            .three = three,
            .four = std::nullopt,
            .five = boxing::Color::Red,
        },
        BoxedFields{
            .one = point,
            .two = std::nullopt,
            .three = three,
            .four = std::nullopt,
            .five = boxing::Color::Red,
        });
    check_builder(
        BoxedFieldsBuilder{
            .one = std::cref(point),
            .two = std::cref(other),
            .three = three,
            .four = four,
            .five = boxing::Color::Red,
        },
        BoxedFields{
            .one = point,
            .two = other,
            .three = three,
            .four = std::array<std::string, 2>{"a", "bc"},
            .five = boxing::Color::Red,
        });

    const NodeBuilder third{.value = 3, .next = std::nullopt};
    const NodeBuilder second{.value = 2, .next = std::cref(third)};
    const NodeBuilder first{.value = 1, .next = std::cref(second)};
    const Node node_three{.value = 3, .next = std::nullopt};
    const Node node_two{.value = 2, .next = node_three};
    check_builder(third, node_three);
    check_builder(first, Node{.value = 1, .next = node_two});

    check_builder(ForkBuilder{.value = 1, .branches = std::nullopt},
                  Fork{.value = 1, .branches = std::nullopt});
    const std::array<ForkBuilder, 2> inner{
        ForkBuilder{.value = 4, .branches = std::nullopt},
        ForkBuilder{.value = 5, .branches = std::nullopt},
    };
    const std::array<ForkBuilder, 2> branches{
        ForkBuilder{.value = 2, .branches = std::nullopt},
        ForkBuilder{.value = 3, .branches = inner},
    };
    const Fork fork{
        .value = 1,
        .branches = std::array<Fork, 2>{
            Fork{.value = 2, .branches = std::nullopt},
            Fork{
                .value = 3,
                .branches = std::array<Fork, 2>{
                    Fork{.value = 4, .branches = std::nullopt},
                    Fork{.value = 5, .branches = std::nullopt},
                },
            },
        },
    };
    check_builder(ForkBuilder{.value = 1, .branches = branches}, fork);
    CHECK_ERROR(proto_packet::build::encoded_len<Fork>(
                    ForkBuilder{.value = 1, .branches = std::span(branches).first(1)}),
                Error::TooShort);

    // a list of builders of a fixed size, which are written back to back
    const boxing::Point last{
        .x = std::numeric_limits<std::int32_t>::max(),
        .y = std::numeric_limits<std::int32_t>::min(),
    };
    const std::array<BoxedPointBuilder, 3> points{
        BoxedPointBuilder{.point = std::cref(point)},
        BoxedPointBuilder{.point = std::cref(other)},
        BoxedPointBuilder{.point = std::cref(last)},
    };
    check_builder(BoxedPointsBuilder{.points = {}}, BoxedPoints{.points = {}});
    check_builder(BoxedPointsBuilder{.points = points},
                  BoxedPoints{.points = {
                                  BoxedPoint{.point = point},
                                  BoxedPoint{.point = other},
                                  BoxedPoint{.point = last},
                              }});
}

/// A builder maps the elements of a range of the program to their sources as they are written.
TEST(builder_mapped) {
    using messages::collections::Collections;
    using messages::collections::CollectionsBuilder;
    using messages::collections::Entry;
    using messages::collections::EntryBuilder;
    using variants::cases::ListCases;
    using variants::cases::ListCasesBuilder;

    const std::array<std::uint8_t, 3> numbers{1, 2, 255};
    const std::vector<std::string> keys{"a", "", "long text"};
    const std::vector<std::pair<std::string, std::uint32_t>> items{{"k", 1}, {"", u32_max}};
    CollectionsBuilder builder;
    builder.one = List<std::uint32_t>::mapped(numbers, [](std::uint8_t number) {
        return std::uint32_t{number};
    });
    builder.two = List<std::string_view>::mapped(keys, [](const std::string& key) {
        return std::string_view(key);
    });
    builder.three = List<EntryBuilder>::mapped(items, [](const auto& item) {
        return EntryBuilder{.key = item.first, .value = item.second};
    });
    Collections native;
    native.one = std::vector<std::uint32_t>{1, 2, 255};
    native.two = keys;
    native.three = std::vector<Entry>{new_entry("k", 1), new_entry("", u32_max)};
    check_builder(builder, native);

    // a mapped list without elements is still present
    const std::array<std::uint8_t, 0> none{};
    builder.one = List<std::uint32_t>::mapped(none, [](std::uint8_t number) {
        return std::uint32_t{number};
    });
    builder.two = List<std::string_view>::mapped(none, [](std::uint8_t) {
        return std::string_view();
    });
    builder.three = List<EntryBuilder>::mapped(none, [](std::uint8_t) {
        return EntryBuilder{};
    });
    native.one.emplace();
    native.two.emplace();
    native.three.emplace();
    check_builder(builder, native);

    // the native fields are the sources of the lists, except a list of a builder
    const structs::lists::ListFields lists = list_fields();
    const auto five = List<SpecialTypesBuilder>::mapped(lists.five, [](const auto& special) {
        return SpecialTypesBuilder{.one = special.one, .two = special.two};
    });
    check_builder(
        structs::lists::ListFieldsBuilder{
            .one = lists.one,
            .two = lists.two,
            .three = lists.three,
            .four = lists.four,
            .five = five,
            .six = lists.six,
            .seven = lists.seven,
            .eight = lists.eight,
        },
        lists);

    // a list of a builder of itself, mapped by a function that calls itself
    const structs::lists::Tree tree{
        .value = 1,
        .children = {
            structs::lists::Tree{
                .value = 2,
                .children = {structs::lists::Tree{.value = 3, .children = {}}},
            },
            structs::lists::Tree{.value = 5, .children = {}},
        },
    };
    check_builder(tree_builder(tree), tree);

    const std::array<boxing::Point, 2> points{
        boxing::Point{.x = 1, .y = 2},
        boxing::Point{.x = std::numeric_limits<std::int32_t>::max(), .y = 0},
    };
    const auto boxed = List<boxing::BoxedPointBuilder>::mapped(points, [](const auto& point) {
        return boxing::BoxedPointBuilder{.point = std::cref(point)};
    });
    boxing::BoxedPoints boxed_native;
    boxed_native.points = {
        boxing::BoxedPoint{.point = points[0]},
        boxing::BoxedPoint{.point = points[1]},
    };
    check_builder(boxing::BoxedPointsBuilder{.points = boxed}, boxed_native);

    const std::array<std::uint8_t, 2> sides{3, 4};
    check_builder(
        variants::shapes::ShapeTwoBuilder{variants::shapes::ShapeTwoBuilder::Polygon{
            List<std::uint32_t>::mapped(sides, [](std::uint8_t side) {
                return std::uint32_t{side};
            }),
        }},
        variants::shapes::ShapeTwo{variants::shapes::ShapeTwo::Polygon{{3, 4}}});

    // a map is mapped to the sources of its entries, which must stay in order
    const proto_packet::Map<std::string, std::uint8_t> names{{"a", 1}, {"b", 2}};
    check_builder(
        ListCasesBuilder{ListCasesBuilder::Three{
            Map<std::string_view, std::uint8_t>::mapped(names, [](const auto& entry) {
                return std::pair<std::string_view, std::uint8_t>(entry.first, entry.second);
            }),
        }},
        ListCases{ListCases::Three{names}});
    const ListCasesBuilder reversed{ListCasesBuilder::Three{
        Map<std::string_view, std::uint8_t>::mapped(names, [](const auto& entry) {
            return std::pair<std::string_view, std::uint8_t>(entry.first == "a" ? "z" : "y",
                                                             entry.second);
        }),
    }};
    CHECK_ERROR(proto_packet::build::encoded_len<ListCases>(reversed), Error::InvalidMap);
}

/// The keys of a map and the elements of a set of a builder must each be before the next.
TEST(builder_order) {
    using variants::cases::ListCases;
    using variants::cases::ListCasesBuilder;

    using Entries = std::array<std::pair<std::string_view, std::uint8_t>, 2>;
    for (const Entries& entries : {Entries{{{"b", 1}, {"a", 2}}}, Entries{{{"a", 1}, {"a", 2}}}}) {
        CHECK_ERROR(proto_packet::build::encoded_len<ListCases>(
                        ListCasesBuilder{ListCasesBuilder::Three{entries}}),
                    Error::InvalidMap);
    }
    using Names = std::array<std::string_view, 2>;
    for (const Names& names : {Names{"b", "a"}, Names{"a", "a"}}) {
        CHECK_ERROR(proto_packet::build::encoded_len<ListCases>(
                        ListCasesBuilder{ListCasesBuilder::Four{names}}),
                    Error::InvalidSet);
    }
}

/// An option of a builder holds an optional source of its value.
TEST(builder_options) {
    using messages::optional_fields::ListFields;
    using messages::optional_fields::ListFieldsBuilder;

    const std::array<std::uint8_t, 3> one{1, 2, 3};
    const std::array<std::uint8_t, 2> two{4, 5};
    const std::array<std::pair<std::string_view, std::uint8_t>, 2> three{{{"a", 1}, {"b", 2}}};
    ListFieldsBuilder builder;
    builder.one.emplace(one);
    builder.two.emplace(two);
    builder.three.emplace(three);
    ListFields native;
    native.one.emplace(one);
    native.two.emplace(std::vector<std::uint8_t>{4, 5});
    native.three.emplace(proto_packet::Map<std::string, std::uint8_t>{{"a", 1}, {"b", 2}});
    check_builder(builder, native);

    builder.one.emplace();
    builder.two.emplace();
    builder.three.emplace();
    native.one.emplace();
    native.two.emplace();
    native.three.emplace();
    check_builder(builder, native);
}

/// A field that is set or cleared moves the others in place, and the buf stays the encoding.
TEST(buf_integer_fields) {
    using messages::fields::IntegerFields;
    using messages::fields::IntegerFieldsBuf;

    Steps steps(7);
    for (int run = 0; run < 20; ++run) {
        IntegerFields native;
        proto_packet::Result<IntegerFieldsBuf> made = IntegerFieldsBuf::from(native);
        CHECK_OK(made);
        IntegerFieldsBuf& buf = *made;
        for (int step = 0; step < 100; ++step) {
            const std::uint64_t field = steps.next(10);
            std::optional<std::uint64_t> value;
            if (steps.next(3) != 0) {
                value = steps.next_bits();
            }
            switch (field) {
                case 0:
                    set_both(buf, &IntegerFieldsBuf::set_one, &IntegerFieldsBuf::clear_one,
                             native.one, narrow<std::uint8_t>(value));
                    break;
                case 1:
                    set_both(buf, &IntegerFieldsBuf::set_two, &IntegerFieldsBuf::clear_two,
                             native.two, narrow<std::uint16_t>(value));
                    break;
                case 2:
                    set_both(buf, &IntegerFieldsBuf::set_three, &IntegerFieldsBuf::clear_three,
                             native.three, narrow<std::uint32_t>(value));
                    break;
                case 3:
                    set_both(buf, &IntegerFieldsBuf::set_four, &IntegerFieldsBuf::clear_four,
                             native.four, value);
                    break;
                case 4:
                    set_both(buf, &IntegerFieldsBuf::set_five, &IntegerFieldsBuf::clear_five,
                             native.five, narrow<proto_packet::u128>(value, wide));
                    break;
                case 5:
                    set_both(buf, &IntegerFieldsBuf::set_six, &IntegerFieldsBuf::clear_six,
                             native.six, narrow<std::int8_t>(value));
                    break;
                case 6:
                    set_both(buf, &IntegerFieldsBuf::set_seven, &IntegerFieldsBuf::clear_seven,
                             native.seven, narrow<std::int16_t>(value));
                    break;
                case 7:
                    set_both(buf, &IntegerFieldsBuf::set_eight, &IntegerFieldsBuf::clear_eight,
                             native.eight, narrow<std::int32_t>(value));
                    break;
                case 8:
                    set_both(buf, &IntegerFieldsBuf::set_nine, &IntegerFieldsBuf::clear_nine,
                             native.nine, narrow<std::int64_t>(value));
                    break;
                default:
                    set_both(buf, &IntegerFieldsBuf::set_ten, &IntegerFieldsBuf::clear_ten,
                             native.ten, narrow<proto_packet::i128>(value, wide));
                    break;
            }
            CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));
            CHECK(buf.decode() == native);
        }
        CHECK_OK(IntegerFieldsBuf::from_bytes(std::move(buf).into_bytes()));
    }
}

/// The values of a field of a variable size move in place too.
TEST(buf_collection_fields) {
    using messages::collections::Collections;
    using messages::collections::CollectionsBuf;
    using Numbers = std::vector<std::uint32_t>;
    using Texts = std::vector<std::string>;
    using Sizes = std::array<std::uint16_t, 3>;

    Steps steps(11);
    for (int run = 0; run < 20; ++run) {
        Collections native;
        proto_packet::Result<CollectionsBuf> made = CollectionsBuf::from(native);
        CHECK_OK(made);
        CollectionsBuf& buf = *made;
        for (int step = 0; step < 100; ++step) {
            const bool is_present = steps.next(3) != 0;
            const auto len = static_cast<std::uint32_t>(steps.next(4));
            switch (steps.next(3)) {
                case 0: {
                    Numbers numbers(len);
                    std::iota(numbers.begin(), numbers.end(), 0U);
                    set_both(buf, &CollectionsBuf::set_one<Numbers>, &CollectionsBuf::clear_one,
                             native.one, is_present ? std::optional(numbers) : std::nullopt);
                    break;
                }
                case 1: {
                    Texts texts;
                    for (std::uint32_t index = 0; index < len; ++index) {
                        texts.emplace_back(index, 'x');
                    }
                    set_both(buf, &CollectionsBuf::set_two<Texts>, &CollectionsBuf::clear_two,
                             native.two, is_present ? std::optional(texts) : std::nullopt);
                    break;
                }
                default: {
                    const auto size = static_cast<std::uint16_t>(len);
                    const Sizes sizes{size, size, size};
                    set_both(buf, &CollectionsBuf::set_four<Sizes>, &CollectionsBuf::clear_four,
                             native.four, is_present ? std::optional(sizes) : std::nullopt);
                    break;
                }
            }
            CHECK(buf.decode() == native);
            CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));
        }
        CHECK_OK(CollectionsBuf::from_bytes(std::move(buf).into_bytes()));
    }
}

/// A setter can set a field from views of the bytes of its own buf.
TEST(buf_views_of_itself) {
    using messages::collections::Collections;
    using messages::collections::CollectionsBuf;
    using structs::lists::ListFields;
    using structs::lists::ListFieldsBuf;
    using structs::nested::StructFields;
    using structs::nested::StructFieldsBuf;

    // the elements are swapped, so each is written over the other
    const std::array<std::size_t, 2> order{1, 0};
    ListFields lists;
    lists.three = {"ab", "cd"};
    proto_packet::Result<ListFieldsBuf> lists_buf = ListFieldsBuf::from(lists);
    CHECK_OK(lists_buf);
    const auto three = lists_buf->as_ref().three();
    const auto swapped_three = List<std::string_view>::mapped(order, [three](std::size_t index) {
        return three[index];
    });
    CHECK_EQ(lists_buf->set_three(swapped_three), Error::None);
    lists.three = {"cd", "ab"};
    CHECK(lists_buf->decode() == lists);

    Collections collections;
    collections.two = std::vector<std::string>{"ab", "cd"};
    proto_packet::Result<CollectionsBuf> collections_buf = CollectionsBuf::from(collections);
    CHECK_OK(collections_buf);
    const auto two = collections_buf->as_ref().two();
    CHECK(two.has_value());
    const proto_packet::ListRef<proto_packet::codec::String> texts = *two;
    const auto swapped_two = List<std::string_view>::mapped(order, [texts](std::size_t index) {
        return texts[index];
    });
    CHECK_EQ(collections_buf->set_two(swapped_two), Error::None);
    collections.two = std::vector<std::string>{"cd", "ab"};
    CHECK(collections_buf->decode() == collections);

    // a fixed-size field is written in place from a view of itself
    StructFields fields{
        .one = Point{.x = 1, .y = 2},
        .two = std::nullopt,
        .three = SpecialTypes{},
        .four = std::nullopt,
    };
    proto_packet::Result<StructFieldsBuf> fields_buf = StructFieldsBuf::from(fields);
    CHECK_OK(fields_buf);
    CHECK_EQ(fields_buf->set_one(fields_buf->as_ref().one()), Error::None);
    CHECK_EQ(fields_buf->set_two(fields_buf->as_ref().one()), Error::None);
    fields.two = fields.one;
    CHECK(fields_buf->decode() == fields);
}

/// A setter that fails changes nothing.
TEST(buf_setter_errors) {
    using messages::collections::Collections;
    using messages::collections::CollectionsBuf;
    using structs::lists::ListFields;
    using structs::lists::ListFieldsBuf;
    using variants::shapes::Shape;
    using variants::shapes::ShapeBuf;

    const std::array<std::string_view, 1> invalid{"\xFF"};
    const std::array<std::uint16_t, 2> fewer{1, 2};

    Collections collections;
    collections.two = std::vector<std::string>{"a"};
    proto_packet::Result<CollectionsBuf> collections_buf = CollectionsBuf::from(collections);
    CHECK_OK(collections_buf);
    CHECK_EQ(collections_buf->set_two(invalid), Error::InvalidUtf8);
    CHECK_EQ(collections_buf->set_four(fewer), Error::TooShort);
    CHECK_EQ(test::copy(collections_buf->bytes()), test::encoded(collections));

    ListFields lists;
    lists.three = {"a"};
    proto_packet::Result<ListFieldsBuf> lists_buf = ListFieldsBuf::from(lists);
    CHECK_OK(lists_buf);
    CHECK_EQ(lists_buf->set_three(invalid), Error::InvalidUtf8);
    CHECK_EQ(test::copy(lists_buf->bytes()), test::encoded(lists));

    const Shape shape{Shape::Circle{1}};
    proto_packet::Result<ShapeBuf> shape_buf = ShapeBuf::from(shape);
    CHECK_OK(shape_buf);
    CHECK_EQ(shape_buf->set_text(invalid[0]), Error::InvalidUtf8);
    CHECK_EQ(test::copy(shape_buf->bytes()), test::encoded(shape));
}

/// A mut sets the fixed-size fields of a struct in the bytes of the program, in place.
TEST(mut_fixed_fields) {
    using structs::fields::GeneralFields;
    using structs::fields::GeneralFieldsMut;
    using structs::fields::IntegerFields;
    using structs::fields::IntegerFieldsMut;
    using structs::nested::StructFields;
    using structs::nested::StructFieldsBuf;
    using structs::nested::StructFieldsMut;
    using OptionalIntegers = structs::optional_fields::IntegerFields;
    using OptionalIntegersMut = structs::optional_fields::IntegerFieldsMut;

    IntegerFields integers;
    std::vector<std::uint8_t> bytes = test::encoded(integers);
    proto_packet::Result<IntegerFieldsMut> mut = IntegerFieldsMut::from_bytes(bytes);
    CHECK_OK(mut);
    CHECK_EQ(mut->set_one(1), Error::None);
    CHECK_EQ(mut->set_five(wide(7)), Error::None);
    CHECK_EQ(mut->set_ten(-3), Error::None);
    integers.one = 1;
    integers.five = wide(7);
    integers.ten = -3;
    CHECK_EQ(bytes, test::encoded(integers));
    CHECK(mut->decode() == integers);
    CHECK(mut->bytes().data() == bytes.data());
    CHECK_EQ(mut->as_ref().one(), std::uint8_t{1});

    OptionalIntegers optional;
    std::vector<std::uint8_t> optional_bytes = test::encoded(optional);
    proto_packet::Result<OptionalIntegersMut> optional_mut =
        OptionalIntegersMut::from_bytes(optional_bytes);
    CHECK_OK(optional_mut);
    CHECK_EQ(optional_mut->set_two(9), Error::None);
    optional.two = 9;
    CHECK_EQ(optional_bytes, test::encoded(optional));
    optional_mut->clear_two();
    optional.two.reset();
    CHECK_EQ(optional_bytes, test::encoded(optional));

    // a buf has a mut of its bytes, which has no setter of a field of a variable size
    static_assert(!SetsThree<StructFieldsMut, SpecialTypes>);
    static_assert(SetsThree<StructFieldsBuf, SpecialTypes>);
    StructFields fields;
    proto_packet::Result<StructFieldsBuf> buf = StructFieldsBuf::from(fields);
    CHECK_OK(buf);
    StructFieldsMut fields_mut = buf->as_mut();
    CHECK_EQ(fields_mut.set_one(Point{.x = 5, .y = 6}), Error::None);
    CHECK_EQ(fields_mut.set_two(Point{.x = 7, .y = 8}), Error::None);
    fields.one = Point{.x = 5, .y = 6};
    fields.two = Point{.x = 7, .y = 8};
    CHECK(buf->decode() == fields);
    fields_mut.clear_two();
    fields.two.reset();
    CHECK(buf->decode() == fields);

    // a value that can't be encoded changes nothing
    const GeneralFields general;
    std::vector<std::uint8_t> general_bytes = test::encoded(general);
    proto_packet::Result<GeneralFieldsMut> general_mut =
        GeneralFieldsMut::from_bytes(general_bytes);
    CHECK_OK(general_mut);
    CHECK_EQ(general_mut->set_three(char32_t{0xD800}), Error::InvalidChar);
    CHECK_EQ(general_bytes, test::encoded(general));

    // the bytes are checked like decoding
    std::vector<std::uint8_t> fewer(bytes.begin(), bytes.end() - 1);
    CHECK_ERROR(IntegerFieldsMut::from_bytes(fewer), Error::TooShort);
}

/// A ref reads the fields of the bytes when they are got, and finds the keys of its maps and sets.
TEST(ref_lookups) {
    using messages::versions::VersionOne;
    using messages::versions::VersionOneRef;
    using structs::maps::MapFields;
    using structs::maps::MapFieldsRef;
    using structs::sets::SetFields;
    using structs::sets::SetFieldsRef;

    MapFields maps;
    maps.one = {{1, 2}, {3, 4}};
    maps.two = {{"a", "x"}, {"c", ""}};
    const std::vector<std::uint8_t> map_bytes = test::encoded(maps);
    const proto_packet::Result<MapFieldsRef> map_ref = MapFieldsRef::from_bytes(map_bytes);
    CHECK_OK(map_ref);
    const auto one = map_ref->one();
    CHECK(one.get(3) == std::uint64_t{4});
    CHECK(!one.contains(2));
    CHECK(!one.get(5).has_value());
    const auto missing = one.find(2);
    CHECK(missing == one.end());
    const auto two = map_ref->two();
    CHECK(two.get("a") == std::string_view("x"));
    CHECK(two.get("c") == std::string_view());
    CHECK(!two.contains("b"));
    CHECK(!two.contains(""));
    const auto found = two.find("c");
    CHECK(found == two.begin() + 1);

    SetFields sets;
    sets.two = {"a", "c"};
    sets.three = {Point{.x = 1, .y = 2}};
    const std::vector<std::uint8_t> set_bytes = test::encoded(sets);
    const proto_packet::Result<SetFieldsRef> set_ref = SetFieldsRef::from_bytes(set_bytes);
    CHECK_OK(set_ref);
    CHECK(set_ref->two().contains("c"));
    CHECK(!set_ref->two().contains("b"));
    CHECK(set_ref->three().contains(Point{.x = 1, .y = 2}));
    CHECK(!set_ref->three().contains(Point{.x = 2, .y = 1}));

    // the views are ranges, which outlive the refs they are from
    const auto texts = set_ref->two();
    CHECK(std::ranges::find(texts, std::string_view("c")) == texts.begin() + 1);
    const auto sizes = texts | std::views::transform([](std::string_view text) {
                           return text.size();
                       });
    CHECK(std::ranges::equal(sizes, std::array<std::size_t, 2>{1, 1}));
    static_assert(std::ranges::borrowed_range<decltype(texts)>);
    static_assert(std::ranges::random_access_range<decltype(texts)>);

    // a message ref lists the fields it doesn't know
    const std::vector<std::uint8_t> two_bytes = test::encoded(version_two());
    const proto_packet::Result<VersionOneRef> version = VersionOneRef::from_bytes(two_bytes);
    CHECK_OK(version);
    CHECK(version->id() == 7U);
    CHECK(version->name() == std::string_view("seven"));
    const proto_packet::UnknownFieldsRef unknown = version->unknown_fields();
    CHECK_EQ(unknown.size(), std::size_t{3});
    CHECK(unknown.find(1).has_value());
    CHECK(!unknown.find(2).has_value());
    CHECK(version->decode() == *proto_packet::decode<VersionOne>(two_bytes));
    const proto_packet::Result<VersionOneRef> empty = VersionOneRef::from_bytes({});
    CHECK_OK(empty);
    CHECK(!empty->id().has_value());
    CHECK(empty->unknown_fields().empty());

    // a ref fails like decoding
    for (const std::string_view hex : {"00", "0100", "0000ffffffffffffffff"}) {
        const std::vector<std::uint8_t> bad = test::bytes(hex);
        CHECK_ERROR(VersionOneRef::from_bytes(bad), proto_packet::decode<VersionOne>(bad).error());
        CHECK_ERROR(messages::versions::VersionOneBuf::from_bytes(bad),
                    proto_packet::decode<VersionOne>(bad).error());
    }
}
