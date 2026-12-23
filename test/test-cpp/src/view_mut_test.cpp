#include <array>
#include <cstdint>
#include <optional>
#include <utility>
#include <vector>

#include "boxing/large_struct.hpp"
#include "enums/colors/color.hpp"
#include "enums/fields/enum_collections.hpp"
#include "enums/fields/enum_fields.hpp"
#include "forms.hpp"
#include "structs/arrays/array_fields.hpp"
#include "structs/fields/general_fields.hpp"
#include "structs/nested/struct_fields.hpp"
#include "test.hpp"

using enums::colors::Color;
using enums::colors::Level;
using proto_packet::Error;
using structs::nested::Point;
using structs::types::SpecialTypes;

namespace {

/// Gets the buf of the `native` value.
template <typename T>
test::BufOf<T> buf_of(const T& native) {
    proto_packet::Result<test::BufOf<T>> buf = test::BufOf<T>::from(native);
    CHECK_OK(buf);
    return std::move(*buf);
}

/// Sets the fields of a `StructFields` through the `view`, which is of any of its forms.
void set_struct_fields(structs::nested::StructFieldsViewMut view) {
    CHECK_EQ(view.set_one(Point{.x = 5, .y = 6}), Error::None);
    CHECK_EQ(view.set_two(Point{.x = 7, .y = 8}), Error::None);
    view.clear_two();
    CHECK_EQ(view.set_two(Point{.x = 9, .y = 9}), Error::None);
}

/// Sets the fields of an `EnumFields` through the `view`.
void set_enum_fields(enums::fields::EnumFieldsViewMut view) {
    CHECK_EQ(view.set_one(Color::Blue), Error::None);
    CHECK_EQ(view.set_two(Color::Green), Error::None);
    CHECK_EQ(view.set_three(9), Error::None);
    CHECK_EQ(view.set_four(Level::Low), Error::None);
}

/// Sets the elements of the arrays of an `ArrayFields` through the `view`.
void set_array_fields(structs::arrays::ArrayFieldsViewMut view) {
    const std::array<std::uint8_t, 3> zeros{};
    CHECK_EQ(view.set_one_at(1, 9.0F), Error::None);
    CHECK_EQ(view.set_two_at(1, true), Error::None);
    CHECK_EQ(view.set_three_at(0, Point{.x = 7, .y = 7}), Error::None);
    CHECK_EQ(view.set_four_at(1, zeros), Error::None);
    CHECK_EQ(view.set_two_at(2, true), Error::IndexOutOfRange);
    CHECK_EQ(view.set_five_at(0, 1), Error::IndexOutOfRange);
    const std::array<std::uint16_t, 4> five{1, 2, 3, 4};
    CHECK_EQ(view.set_five(five), Error::None);
    CHECK_EQ(view.set_five_at(1, 9), Error::None);
    CHECK_EQ(view.set_five_at(4, 9), Error::IndexOutOfRange);
}

/// Checks that the `set` function sets the native `value`, its mut and its buf the same way.
///
/// # Note
/// - The `expected` value is the `value` with the fields set.
template <typename T, typename F>
void check_view_mut(const T& value, const T& expected, const F& set) {
    T native = value;
    set(native);
    CHECK(native == expected);

    std::vector<std::uint8_t> bytes = test::encoded(value);
    proto_packet::Result<test::MutOf<T>> mut = test::MutOf<T>::from_bytes(bytes);
    CHECK_OK(mut);
    set(*mut);
    CHECK_EQ(bytes, test::encoded(expected));

    test::BufOf<T> buf = buf_of(value);
    set(buf);
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(expected));
}

} // namespace

/// A view mut sets the fixed-size fields of a native struct, of a mut and of a buf.
TEST(view_mut_fields) {
    using structs::nested::StructFields;

    const StructFields fields{
        .one = Point{.x = 1, .y = 2},
        .two = std::nullopt,
        .three = SpecialTypes{.one = {}, .two = "text"},
        .four = std::nullopt,
    };
    StructFields expected = fields;
    expected.one = Point{.x = 5, .y = 6};
    expected.two = Point{.x = 9, .y = 9};
    check_view_mut(fields, expected, &set_struct_fields);

    const enums::fields::EnumFields enums;
    enums::fields::EnumFields enums_expected;
    enums_expected.one = Color::Blue;
    enums_expected.two = Color::Green;
    enums_expected.three = 9;
    enums_expected.four = Level::Low;
    check_view_mut(enums, enums_expected, &set_enum_fields);
}

/// A view mut sets the elements of the arrays in the header, and an absent array has none.
TEST(view_mut_elements) {
    using structs::arrays::ArrayFields;

    const ArrayFields arrays{
        .one = {1.0F, 2.0F, 3.0F},
        .two = {true, false},
        .three = {Point{.x = 1, .y = 2}, Point{.x = 3, .y = 4}},
        .four = {{{1, 2, 3}, {4, 5, 6}}},
        .five = std::nullopt,
        .six = {{1, 2}},
        .seven = {"a", "bc"},
        .eight = std::nullopt,
    };
    ArrayFields expected = arrays;
    expected.one[1] = 9.0F;
    expected.two[1] = true;
    expected.three[0] = Point{.x = 7, .y = 7};
    expected.four[1] = {0, 0, 0};
    expected.five = {1, 9, 3, 4};
    check_view_mut(arrays, expected, &set_array_fields);

    // an enum element, and an absent optional array
    const enums::fields::EnumCollections collections{
        .one = {},
        .two = {Color::Red, Color::Red, Color::Red},
        .three = {},
        .four = std::nullopt,
    };
    enums::fields::EnumCollections collections_expected = collections;
    collections_expected.two[2] = Color::Blue;
    check_view_mut(collections, collections_expected, [](enums::fields::EnumCollectionsViewMut view) {
        CHECK_EQ(view.set_two_at(2, Color::Blue), Error::None);
        CHECK_EQ(view.set_four_at(0, Level::Low), Error::IndexOutOfRange);
    });
}

/// A view mut of a native struct checks a value like encoding, and a failed setter changes nothing.
TEST(view_mut_errors) {
    using structs::fields::GeneralFields;
    using structs::fields::GeneralFieldsViewMut;
    using structs::nested::StructFields;
    using structs::nested::StructFieldsViewMut;

    GeneralFields general;
    GeneralFieldsViewMut general_view = general;
    CHECK_EQ(general_view.set_three(char32_t{0xD800}), Error::InvalidChar);
    CHECK(general == GeneralFields{});

    // a source of a native field that isn't the value is encoded and decoded
    StructFields native;
    StructFieldsViewMut view = native;
    const Point point{.x = 3, .y = 4};
    const std::vector<std::uint8_t> point_bytes = test::encoded(point);
    const proto_packet::Result<structs::nested::PointRef> ref =
        structs::nested::PointRef::from_bytes(point_bytes);
    CHECK_OK(ref);
    CHECK_EQ(view.set_one(*ref), Error::None);
    CHECK_EQ(view.set_two(*ref), Error::None);
    CHECK(native.one == point);
    CHECK(native.two == point);
}

/// A view mut of a boxed array sets its elements without copying it.
TEST(view_mut_boxed) {
    using boxing::LargeStruct;
    using boxing::LargeStructViewMut;

    LargeStruct native;
    LargeStructViewMut view = native;
    CHECK_EQ(view.set_large_at(4194303, 7), Error::None);
    CHECK_EQ(view.set_large_at(4194304, 7), Error::IndexOutOfRange);
    CHECK_EQ((*native.large)[4194303], std::uint8_t{7});

    std::vector<std::uint8_t> bytes = test::encoded(native);
    proto_packet::Result<boxing::LargeStructMut> mut = boxing::LargeStructMut::from_bytes(bytes);
    CHECK_OK(mut);
    LargeStructViewMut encoded = *mut;
    CHECK_EQ(encoded.set_large_at(0, 1), Error::None);
    (*native.large)[0] = 1;
    CHECK(bytes == test::encoded(native));
}
