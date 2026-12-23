#include <array>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <numeric>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "forms.hpp"
#include "messages/collections/collections.hpp"
#include "structs/arrays/array_fields.hpp"
#include "structs/lists/list_fields.hpp"
#include "structs/lists/tree.hpp"
#include "structs/maps/map_fields.hpp"
#include "structs/nested/point.hpp"
#include "structs/sets/set_fields.hpp"
#include "test.hpp"

using proto_packet::Error;
using structs::arrays::ArrayFields;
using structs::arrays::ArrayFieldsBuf;
using structs::arrays::ArrayFieldsMut;
using structs::nested::Point;

namespace {

/// Gets a uuid whose bytes are 1 to 16.
proto_packet::Uuid uuid() {
    proto_packet::Uuid id;
    std::iota(id.bytes.begin(), id.bytes.end(), std::uint8_t{1});
    return id;
}

/// Gets the `ArrayFields` the tests set the elements of.
ArrayFields arrays() {
    return {
        .one = {1.0F, 2.0F, 3.0F},
        .two = {true, false},
        .three = {Point{.x = 1, .y = 2}, Point{.x = 3, .y = 4}},
        .four = {{{1, 2, 3}, {4, 5, 6}}},
        .five = std::nullopt,
        .six = {{1, 2}, {3, 4}},
        .seven = {"a", "bc"},
        .eight = std::nullopt,
    };
}

/// Gets the buf of the `native` value.
template <typename T>
test::BufOf<T> buf_of(const T& native) {
    proto_packet::Result<test::BufOf<T>> buf = test::BufOf<T>::from(native);
    CHECK_OK(buf);
    return std::move(*buf);
}

/// Gets a tree of the `depth`, where each tree but the last has one child.
structs::lists::Tree tree(int depth) {
    structs::lists::Tree tree;
    for (int i = 1; i < depth; ++i) {
        structs::lists::Tree parent;
        parent.children.push_back(std::move(tree));
        tree = std::move(parent);
    }
    return tree;
}

} // namespace

/// An element of an array in the header is set in place, and one in the tail is written again.
TEST(element_setters_arrays) {
    ArrayFields expected = arrays();
    expected.one[1] = 9.0F;
    expected.two[1] = true;
    expected.three[0] = Point{.x = 7, .y = 7};
    expected.four[1] = {0, 0, 0};

    // a mut and a buf set an element of an array in the header in place
    std::vector<std::uint8_t> bytes = test::encoded(arrays());
    proto_packet::Result<ArrayFieldsMut> mut = ArrayFieldsMut::from_bytes(bytes);
    CHECK_OK(mut);
    const std::array<std::uint8_t, 3> zeros{};
    CHECK_EQ(mut->set_one_at(1, 9.0F), Error::None);
    CHECK_EQ(mut->set_two_at(1, true), Error::None);
    CHECK_EQ(mut->set_three_at(0, Point{.x = 7, .y = 7}), Error::None);
    CHECK_EQ(mut->set_four_at(1, zeros), Error::None);
    CHECK_EQ(mut->set_one_at(3, 0.0F), Error::IndexOutOfRange);
    CHECK_EQ(mut->set_two_at(2, true), Error::IndexOutOfRange);
    CHECK_EQ(bytes, test::encoded(expected));

    ArrayFieldsBuf buf = buf_of(arrays());
    CHECK_EQ(buf.set_one_at(1, 9.0F), Error::None);
    CHECK_EQ(buf.set_two_at(1, true), Error::None);
    CHECK_EQ(buf.set_three_at(0, buf.as_ref().three()[1]), Error::None);
    CHECK_EQ(buf.set_three_at(0, Point{.x = 7, .y = 7}), Error::None);
    CHECK_EQ(buf.set_four_at(1, zeros), Error::None);
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(expected));

    // an element of a list or an array in the tail is written again, from any source
    buf = buf_of(arrays());
    const std::array<std::uint32_t, 2> nines{9, 9};
    CHECK_EQ(buf.set_six_at(1, nines), Error::None);
    CHECK_EQ(buf.set_seven_at(0, "long text"), Error::None);
    CHECK_EQ(buf.set_seven_at(1, buf.as_ref().seven()[0]), Error::None);
    CHECK_EQ(buf.set_six_at(2, nines), Error::IndexOutOfRange);
    CHECK_EQ(buf.set_seven_at(2, ""), Error::IndexOutOfRange);
    ArrayFields tail = arrays();
    tail.six[1] = {9, 9};
    tail.seven = {"long text", "long text"};
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(tail));
    CHECK_OK(ArrayFieldsBuf::from_bytes(std::move(buf).into_bytes()));
}

/// An absent array has no elements, and an element of a present one is set in every form.
TEST(element_setters_optional) {
    std::vector<std::uint8_t> bytes = test::encoded(arrays());
    proto_packet::Result<ArrayFieldsMut> mut = ArrayFieldsMut::from_bytes(bytes);
    CHECK_OK(mut);
    CHECK_EQ(mut->set_five_at(0, 1), Error::IndexOutOfRange);
    ArrayFieldsBuf buf = buf_of(arrays());
    const std::vector<std::uint8_t> one{1};
    CHECK_EQ(buf.set_five_at(0, 1), Error::IndexOutOfRange);
    CHECK_EQ(buf.set_eight_at(0, one), Error::IndexOutOfRange);
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(arrays()));

    ArrayFields present = arrays();
    present.five = {1, 2, 3, 4};
    present.eight = std::array<std::vector<std::uint8_t>, 2>{std::vector<std::uint8_t>{1}, {2}};
    ArrayFields expected = present;
    (*expected.five)[1] = 9;
    (*expected.eight)[0] = {7, 7};
    buf = buf_of(present);
    const std::vector<std::uint8_t> sevens{7, 7};
    CHECK_EQ(buf.set_five_at(1, 9), Error::None);
    CHECK_EQ(buf.set_five_at(4, 9), Error::IndexOutOfRange);
    CHECK_EQ(buf.set_eight_at(0, sevens), Error::None);
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(expected));
    CHECK_OK(ArrayFieldsBuf::from_bytes(std::move(buf).into_bytes()));
}

/// An element of each kind of list is set, and a value that can't be encoded changes nothing.
TEST(element_setters_lists) {
    using structs::lists::ListFields;
    using structs::lists::ListFieldsBuf;

    ListFields native{
        .one = {1, 2, 3},
        .two = {true, false, true, false, true, false, true, false, true},
        .three = {"a", "", "long text"},
        .four = {Point{.x = 1, .y = 2}},
        .five = {structs::types::SpecialTypes{.one = uuid(), .two = "x"}},
        .six = {{1, 2}, {}},
        .seven = std::nullopt,
        .eight = {structs::empty::Empty{}, structs::empty::Empty{}},
    };
    ListFieldsBuf buf = buf_of(native);
    const std::array<std::uint8_t, 3> bytes{4, 5, 6};
    CHECK_EQ(buf.set_one_at(2, 9), Error::None);
    CHECK_EQ(buf.set_two_at(8, false), Error::None);
    CHECK_EQ(buf.set_two_at(1, true), Error::None);
    CHECK_EQ(buf.set_three_at(1, "b"), Error::None);
    CHECK_EQ(buf.set_four_at(0, Point{.x = 5, .y = 6}), Error::None);
    CHECK_EQ(buf.set_five_at(0, structs::types::SpecialTypesBuilder{.one = {}, .two = ""}),
             Error::None);
    CHECK_EQ(buf.set_six_at(1, bytes), Error::None);
    CHECK_EQ(buf.set_eight_at(1, structs::empty::Empty{}), Error::None);
    native.one[2] = 9;
    native.two[8] = false;
    native.two[1] = true;
    native.three[1] = "b";
    native.four[0] = Point{.x = 5, .y = 6};
    native.five[0] = structs::types::SpecialTypes{};
    native.six[1] = {4, 5, 6};
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));

    // an absent list has no elements, and a failed setter changes nothing
    CHECK_EQ(buf.set_seven_at(0, 1), Error::IndexOutOfRange);
    CHECK_EQ(buf.set_one_at(3, 1), Error::IndexOutOfRange);
    CHECK_EQ(buf.set_three_at(0, "\xFF"), Error::InvalidUtf8);
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));
    CHECK_OK(ListFieldsBuf::from_bytes(std::move(buf).into_bytes()));
}

/// An element is added to a set in order, and a removed one is gone.
TEST(element_setters_sets) {
    using structs::sets::SetFields;
    using structs::sets::SetFieldsBuf;

    SetFields native;
    native.one = {1, 5};
    native.two = {"b"};
    SetFieldsBuf buf = buf_of(native);
    for (const std::uint32_t element : {3U, 0U, 9U}) {
        CHECK(*buf.add_one_element(element));
        native.one.insert(element);
    }
    CHECK(!*buf.add_one_element(5));
    for (const std::string_view element : {"c", "a", ""}) {
        CHECK(*buf.add_two_element(element));
        native.two.emplace(element);
    }
    CHECK(*buf.add_three_element(Point{.x = 2, .y = 1}));
    CHECK(*buf.add_three_element(Point{.x = 1, .y = 2}));
    native.three = {Point{.x = 2, .y = 1}, Point{.x = 1, .y = 2}};
    const proto_packet::Set<std::uint8_t> inner{3, 1};
    CHECK(*buf.add_five_element(inner));
    native.five.insert(inner);
    CHECK(*buf.add_six_element(uuid()));
    native.six = proto_packet::Set<proto_packet::Uuid>{uuid()};
    CHECK(*buf.add_seven_element(structs::empty::Empty{}));
    CHECK(!*buf.add_seven_element(structs::empty::Empty{}));
    native.seven.insert(structs::empty::Empty{});
    CHECK(*buf.add_eight_element(true));
    CHECK(*buf.add_eight_element(false));
    native.eight = {false, true};
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));

    // a removed element is gone, and the last one leaves an empty set
    CHECK(*buf.remove_one_element(5));
    CHECK(!*buf.remove_one_element(5));
    native.one.erase(5);
    CHECK(*buf.remove_six_element(uuid()));
    native.six->clear();
    CHECK(*buf.remove_eight_element(false));
    native.eight.erase(false);
    CHECK(!*buf.remove_two_element("\xFF"));
    CHECK_ERROR(buf.add_two_element("\xFF"), Error::InvalidUtf8);
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));
    CHECK_OK(SetFieldsBuf::from_bytes(std::move(buf).into_bytes()));
}

/// A key is added to a map in order, a key that is there gets the new value, and a removed one is
/// gone.
TEST(element_setters_maps) {
    using structs::maps::MapFields;
    using structs::maps::MapFieldsBuf;

    MapFields native;
    native.one = {{1, 10}, {3, 30}};
    native.two = {{"b", "x"}};
    native.seven = {{4, {}}};
    MapFieldsBuf buf = buf_of(native);
    const std::uint64_t max = std::numeric_limits<std::uint64_t>::max();
    for (const auto& [key, value] : std::array<std::pair<std::uint32_t, std::uint64_t>, 4>{
             {{2, 20}, {3, 33}, {0, 0}, {9, max}}}) {
        CHECK_EQ(buf.set_one_entry(key, value), Error::None);
        native.one[key] = value;
    }
    CHECK_EQ(buf.set_two_entry("a", "y"), Error::None);
    native.two["a"] = "y";
    const structs::types::SpecialTypes special{.one = uuid(), .two = "v"};
    CHECK_EQ(buf.set_three_entry(Point{.x = 1, .y = 2}, special), Error::None);
    native.three[Point{.x = 1, .y = 2}] = special;
    const proto_packet::Map<std::uint8_t, bool> flags{{1, true}};
    CHECK_EQ(buf.set_five_entry(7, flags), Error::None);
    native.five[7] = flags;
    CHECK_EQ(buf.set_seven_entry(2, structs::empty::Empty{}), Error::None);
    native.seven[2] = {};
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));

    // a removed key is gone, and a key that isn't there changes nothing
    CHECK(*buf.remove_one_entry(1));
    CHECK(!*buf.remove_one_entry(5));
    native.one.erase(1);
    for (const std::string_view key : {"a", "b"}) {
        CHECK(*buf.remove_two_entry(key));
        native.two.erase(std::string(key));
    }
    CHECK_EQ(buf.set_two_entry("k", "\xFF"), Error::InvalidUtf8);
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));

    // an absent map gets its first entry, and a key is never removed from it
    const std::array<float, 2> value{1.0F, 2.0F};
    CHECK(!*buf.remove_six_entry(uuid()));
    CHECK_EQ(buf.set_six_entry(uuid(), value), Error::None);
    native.six = proto_packet::Map<proto_packet::Uuid, std::array<float, 2>>{{uuid(), value}};
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(native));
    CHECK_OK(MapFieldsBuf::from_bytes(std::move(buf).into_bytes()));
}

/// A message sets the elements of its lists, arrays, sets and maps.
TEST(element_setters_messages) {
    using messages::collections::Collections;
    using messages::collections::CollectionsBuf;
    using messages::collections::Entry;

    CollectionsBuf buf = buf_of(Collections{});

    // an absent field has no elements, and an absent map gets its first entry
    CHECK_EQ(buf.set_one_at(0, 1), Error::IndexOutOfRange);
    CHECK_EQ(buf.set_four_at(0, 1), Error::IndexOutOfRange);
    CHECK_EQ(buf.set_seven_entry("k", 5), Error::None);

    const std::vector<std::uint32_t> one{1, 2, 3};
    const std::vector<std::string> two{"a", "b"};
    const std::vector<Entry> three{Entry{}};
    const std::array<std::uint16_t, 3> four{1, 2, 3};
    const std::array<bool, 10> five{};
    Entry entry;
    entry.key = "e";
    entry.value = 4;
    CHECK_EQ(buf.set_one(one), Error::None);
    CHECK_EQ(buf.set_one_at(2, 9), Error::None);
    CHECK_EQ(buf.set_two(two), Error::None);
    CHECK_EQ(buf.set_two_at(0, "long"), Error::None);
    CHECK_EQ(buf.set_three(three), Error::None);
    CHECK_EQ(buf.set_three_at(0, entry), Error::None);
    CHECK_EQ(buf.set_four(four), Error::None);
    CHECK_EQ(buf.set_four_at(1, 7), Error::None);
    CHECK_EQ(buf.set_five(five), Error::None);
    CHECK_EQ(buf.set_five_at(9, true), Error::None);
    CHECK_EQ(buf.set_nine(std::array<Entry, 2>{}), Error::None);
    CHECK_EQ(buf.set_nine_at(1, entry), Error::None);
    CHECK(*buf.add_ten_element(entry));
    CHECK(*buf.add_ten_element(Entry{}));
    CHECK_EQ(buf.set_eight_entry(entry, Entry{}), Error::None);
    Collections expected;
    expected.one = std::vector<std::uint32_t>{1, 2, 9};
    expected.two = std::vector<std::string>{"long", "b"};
    expected.three = std::vector<Entry>{entry};
    expected.four = std::array<std::uint16_t, 3>{1, 7, 3};
    expected.five = five;
    (*expected.five)[9] = true;
    expected.seven = proto_packet::Map<std::string, std::uint32_t>{{"k", 5}};
    expected.eight = proto_packet::Map<Entry, Entry>{{entry, Entry{}}};
    expected.nine = std::array<Entry, 2>{Entry{}, entry};
    expected.ten = proto_packet::Set<Entry>{entry, Entry{}};
    CHECK(buf.decode() == expected);
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(expected));

    // removing the last entry leaves an empty map
    CHECK(*buf.remove_seven_entry("k"));
    CHECK(*buf.remove_eight_entry(entry));
    CHECK(*buf.remove_ten_element(Entry{}));
    expected.seven->clear();
    expected.eight->clear();
    expected.ten->erase(Entry{});
    CHECK_EQ(test::copy(buf.bytes()), test::encoded(expected));
    CHECK_OK(CollectionsBuf::from_bytes(std::move(buf).into_bytes()));
}

/// An element is a level below its field, so a field has one level less than the value.
TEST(element_setters_levels) {
    using structs::lists::Tree;
    using structs::lists::TreeBuf;

    TreeBuf buf = buf_of(tree(2));
    CHECK_EQ(buf.set_children_at(0, tree(proto_packet::codec::max_levels - 1)), Error::None);
    CHECK_EQ(buf.set_children_at(0, tree(proto_packet::codec::max_levels)),
             Error::NestedTooDeep);
    CHECK(buf.decode() == tree(proto_packet::codec::max_levels));
}
