#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "boxing/boxed_fields.hpp"
#include "forms.hpp"
#include "messages/collections/collections.hpp"
#include "messages/versions/version_one.hpp"
#include "messages/versions/version_two.hpp"
#include "numbers/big_ints/big_int_fields.hpp"
#include "structs/arrays/array_fields.hpp"
#include "structs/lists/list_fields.hpp"
#include "structs/lists/tree.hpp"
#include "structs/maps/map_fields.hpp"
#include "structs/nested/struct_fields.hpp"
#include "structs/sets/set_fields.hpp"
#include "test.hpp"
#include "variants/empty_cases/signal.hpp"
#include "variants/shapes/shape.hpp"
#include "variants/shapes/shape_two.hpp"

using proto_packet::BigInt;
using proto_packet::BigIntRef;
using proto_packet::Error;
using structs::nested::Point;
using structs::types::SpecialTypes;
using structs::types::SpecialTypesBuilder;

namespace {

/// Creates an entry with the given `key` and `value`.
messages::collections::Entry make_entry(std::string key, std::uint32_t value) {
    messages::collections::Entry entry;
    entry.key = std::move(key);
    entry.value = value;
    return entry;
}

/// Checks a shared view of `StructFields` across native, ref, buf and mut forms.
void check_struct_fields_view(structs::nested::StructFieldsView view,
                              const structs::nested::StructFields& expected) {
    CHECK_EQ(view.one().x(), expected.one.x);
    CHECK_EQ(view.one().y(), expected.one.y);
    const auto two = view.two();
    CHECK_EQ(two.has_value(), expected.two.has_value());
    if (two && expected.two) {
        CHECK_EQ(two->x(), expected.two->x);
        CHECK_EQ(two->y(), expected.two->y);
    }
    CHECK_EQ(view.three().two(), expected.three.two);
    CHECK_EQ(view.four().has_value(), expected.four.has_value());
    CHECK(view.decode() == expected);

    const proto_packet::Result<structs::nested::StructFieldsBuf> buf =
        structs::nested::StructFieldsBuf::from(view);
    CHECK_OK(buf);
    CHECK(buf->decode() == expected);

    const proto_packet::Result<std::vector<std::uint8_t>> bytes =
        proto_packet::build::encode<structs::nested::StructFields>(view);
    CHECK_OK(bytes);
    CHECK_EQ(*bytes, test::encoded(expected));
}

/// Checks a shared view of `VersionOne`, including its unknown fields.
void check_version_one_view(messages::versions::VersionOneView view,
                            const messages::versions::VersionOne& expected) {
    CHECK(view.id() == expected.id);
    CHECK(view.name() == expected.name);
    const proto_packet::UnknownFieldsView unknown = view.unknown_fields();
    CHECK_EQ(unknown.size(), expected.unknown_fields.size());
    CHECK_EQ(unknown.empty(), expected.unknown_fields.empty());
    std::vector<std::uint16_t> tags;
    for (const proto_packet::FieldRef field : unknown) {
        tags.push_back(field.tag);
        const std::optional<proto_packet::Bytes> found = unknown.find(field.tag);
        CHECK(found.has_value());
        CHECK(test::copy(*found) == test::copy(field.value));
    }
    CHECK_EQ(tags.size(), expected.unknown_fields.size());
    CHECK(!unknown.find(1).has_value());
    CHECK(view.decode() == expected);

    const proto_packet::Result<messages::versions::VersionOneBuf> buf =
        messages::versions::VersionOneBuf::from(view);
    CHECK_OK(buf);
    CHECK(buf->decode() == expected);
}

/// Checks a shared view of `Shape`.
void check_shape_view(variants::shapes::ShapeView view, const variants::shapes::Shape& expected) {
    CHECK(view.decode() == expected);
    const proto_packet::Result<variants::shapes::ShapeBuf> buf =
        variants::shapes::ShapeBuf::from(view);
    CHECK_OK(buf);
    CHECK(buf->decode() == expected);
}

} // namespace

/// A struct view reads native, ref, buf and mut forms identically.
TEST(view_struct) {
    using structs::nested::StructFields;
    using structs::nested::StructFieldsBuf;
    using structs::nested::StructFieldsMut;
    using structs::nested::StructFieldsRef;

    const StructFields value{
        .one = Point{.x = 1, .y = 2},
        .two = Point{.x = 3, .y = 4},
        .three = SpecialTypes{.one = {}, .two = "hello"},
        .four = std::nullopt,
    };
    std::vector<std::uint8_t> bytes = test::encoded(value);
    const proto_packet::Result<StructFieldsRef> ref = StructFieldsRef::from_bytes(bytes);
    CHECK_OK(ref);
    const proto_packet::Result<StructFieldsBuf> buf = StructFieldsBuf::from(value);
    CHECK_OK(buf);
    const proto_packet::Result<StructFieldsMut> mut = StructFieldsMut::from_bytes(bytes);
    CHECK_OK(mut);

    check_struct_fields_view(value, value);
    check_struct_fields_view(*ref, value);
    check_struct_fields_view(*buf, value);
    check_struct_fields_view(*mut, value);
}

/// A view mut exposes a shared view via `as_view()` and reflects mutations immediately.
TEST(view_mut_as_view) {
    using structs::nested::StructFields;
    using structs::nested::StructFieldsBuf;
    using structs::nested::StructFieldsMut;
    using structs::nested::StructFieldsViewMut;

    StructFields native{
        .one = Point{.x = 1, .y = 2},
        .two = std::nullopt,
        .three = SpecialTypes{.one = {}, .two = "tail"},
        .four = std::nullopt,
    };
    StructFieldsViewMut native_mut = native;
    CHECK_EQ(native_mut.as_view().one().x(), 1U);
    CHECK(!native_mut.as_view().two().has_value());
    CHECK_EQ(native_mut.set_one(Point{.x = 9, .y = 10}), Error::None);
    CHECK_EQ(native_mut.set_two(Point{.x = 11, .y = 12}), Error::None);
    CHECK_EQ(native_mut.as_view().one().x(), 9U);
    const auto updated_two = native_mut.as_view().two();
    CHECK(updated_two.has_value());
    if (updated_two) {
        CHECK_EQ(updated_two->y(), 12U);
    }
    CHECK_EQ(native_mut.as_view().three().two(), "tail");

    std::vector<std::uint8_t> bytes = test::encoded(native);
    proto_packet::Result<StructFieldsMut> mut = StructFieldsMut::from_bytes(bytes);
    CHECK_OK(mut);
    StructFieldsViewMut encoded_mut = *mut;
    CHECK_EQ(encoded_mut.as_view().one().x(), 9U);
    CHECK_EQ(encoded_mut.set_one(Point{.x = 20, .y = 21}), Error::None);
    CHECK_EQ(encoded_mut.as_view().one().x(), 20U);
    CHECK_EQ(encoded_mut.as_view().one().y(), 21U);

    proto_packet::Result<StructFieldsBuf> buf = StructFieldsBuf::from(native);
    CHECK_OK(buf);
    StructFieldsViewMut buf_mut = *buf;
    CHECK_EQ(buf_mut.as_view().one().x(), 9U);
    CHECK_EQ(buf_mut.set_one(Point{.x = 30, .y = 31}), Error::None);
    CHECK_EQ(buf_mut.as_view().one().x(), 30U);
}

/// Collection views work identically over native containers and encoded refs.
TEST(view_collections) {
    using numbers::big_ints::BigIntFields;
    using numbers::big_ints::BigIntFieldsBuf;
    using numbers::big_ints::BigIntFieldsView;
    using structs::arrays::ArrayFields;
    using structs::arrays::ArrayFieldsBuf;
    using structs::arrays::ArrayFieldsView;
    using structs::lists::ListFields;
    using structs::lists::ListFieldsBuf;
    using structs::lists::ListFieldsView;
    using structs::maps::MapFields;
    using structs::maps::MapFieldsBuf;
    using structs::maps::MapFieldsView;
    using structs::sets::SetFields;
    using structs::sets::SetFieldsBuf;
    using structs::sets::SetFieldsView;

    const ListFields lists{
        .one = {10, 20, 30},
        .two = {true, false, true},
        .three = {"alpha", "beta"},
        .four = {Point{.x = 1, .y = 2}},
        .five = {SpecialTypes{.one = {}, .two = "nested"}},
        .six = {{1, 2}, {3}},
        .seven = std::vector<std::uint16_t>{7, 8},
        .eight = {},
    };
    const proto_packet::Result<ListFieldsBuf> lists_buf = ListFieldsBuf::from(lists);
    CHECK_OK(lists_buf);
    const auto check_lists = [](ListFieldsView view) {
        CHECK_EQ(view.one().size(), 3U);
        CHECK_EQ(view.one()[1], 20U);
        CHECK_EQ(view.two().size(), 3U);
        CHECK_EQ(view.two()[0], true);
        CHECK_EQ(view.two()[1], false);
        CHECK_EQ(view.three()[0], "alpha");
        CHECK_EQ(view.four()[0].y(), 2U);
        CHECK_EQ(view.five()[0].two(), "nested");
        CHECK_EQ(view.six().size(), 2U);
        CHECK_EQ(view.six()[0].size(), 2U);
        const auto seven = view.seven();
        CHECK(seven.has_value());
        if (seven) {
            CHECK_EQ((*seven)[1], 8U);
        }
        CHECK(view.eight().empty());
    };
    check_lists(lists);
    check_lists(*lists_buf);

    const ArrayFields arrays{
        .one = {1.0F, 2.0F, 3.0F},
        .two = {false, true},
        .three = {Point{.x = 4, .y = 5}, Point{.x = 6, .y = 7}},
        .four = {{{1, 2, 3}, {4, 5, 6}}},
        .five = std::nullopt,
        .six = {{9, 8}},
        .seven = {"x", "yz"},
        .eight = std::nullopt,
    };
    const proto_packet::Result<ArrayFieldsBuf> arrays_buf = ArrayFieldsBuf::from(arrays);
    CHECK_OK(arrays_buf);
    const auto check_arrays = [](ArrayFieldsView view) {
        CHECK_EQ(view.one()[2], 3.0F);
        CHECK_EQ(view.two()[0], false);
        CHECK_EQ(view.two()[1], true);
        CHECK_EQ(view.three()[1].x(), 6U);
        CHECK_EQ(view.six()[0][0], 9U);
        CHECK_EQ(view.seven()[1], "yz");
        CHECK(!view.five().has_value());
    };
    check_arrays(arrays);
    check_arrays(*arrays_buf);

    const SetFields sets{
        .one = {1, 3, 5},
        .two = {"a", "b"},
        .three = {Point{.x = 1, .y = 1}},
        .four = {},
        .five = {},
        .six = std::nullopt,
        .seven = {},
        .eight = {false, true},
    };
    const proto_packet::Result<SetFieldsBuf> sets_buf = SetFieldsBuf::from(sets);
    CHECK_OK(sets_buf);
    const auto check_sets = [](SetFieldsView view) {
        CHECK_EQ(view.one().size(), 3U);
        CHECK(view.one().contains(3U));
        CHECK(!view.one().contains(2U));
        CHECK(view.two().contains("b"));
        CHECK(!view.two().contains("c"));
        const auto found = view.two().find("a");
        CHECK(found != view.two().end());
        if (found != view.two().end()) {
            CHECK_EQ(*found, "a");
        }
        std::vector<std::uint32_t> reversed;
        for (auto it = view.one().end(); it != view.one().begin();) {
            --it;
            reversed.push_back(*it);
        }
        CHECK_EQ(reversed.size(), 3U);
        CHECK_EQ(reversed[0], 5U);
        CHECK_EQ(reversed[2], 1U);
    };
    check_sets(sets);
    check_sets(*sets_buf);

    const MapFields maps{
        .one = {{1, 10}, {2, 20}},
        .two = {{"k1", "v1"}, {"k2", "v2"}},
        .three = {{Point{.x = 1, .y = 2}, SpecialTypes{.one = {}, .two = "val"}}},
        .four = {},
        .five = {{1, {{2, true}}}},
        .six = std::nullopt,
        .seven = {},
    };
    const proto_packet::Result<MapFieldsBuf> maps_buf = MapFieldsBuf::from(maps);
    CHECK_OK(maps_buf);
    const auto check_maps = [](MapFieldsView view) {
        CHECK_EQ(view.one().size(), 2U);
        CHECK_EQ(view.one().get(2U).value_or(0U), 20U);
        CHECK(!view.one().contains(3U));
        CHECK_EQ(view.two().get("k1").value_or(""), "v1");
        CHECK(view.two().contains("k2"));
        CHECK(!view.two().get("missing").has_value());
        const auto nested = view.three().get(Point{.x = 1, .y = 2});
        CHECK(nested.has_value());
        if (nested) {
            CHECK_EQ(nested->two(), "val");
        }
        std::vector<std::string_view> keys;
        for (const auto& [key, val] : view.two()) {
            keys.push_back(key);
            CHECK(!val.empty());
        }
        CHECK_EQ(keys.size(), 2U);
        CHECK_EQ(keys[0], "k1");
        CHECK_EQ(keys[1], "k2");
    };
    check_maps(maps);
    check_maps(*maps_buf);

    const BigInt neg(-100);
    const BigInt pos(500);
    const BigInt missing(999);
    const BigIntFields bigs{
        .one = neg,
        .two = pos,
        .three = {neg, pos},
        .four = {neg, pos},
        .five = {neg, pos},
        .six = {{neg, pos}, {pos, neg}},
    };
    const proto_packet::Result<BigIntFieldsBuf> bigs_buf = BigIntFieldsBuf::from(bigs);
    CHECK_OK(bigs_buf);
    const auto check_bigs = [&](BigIntFieldsView view) {
        CHECK_EQ(view.one().to_text(), "-100");
        const auto two = view.two();
        CHECK(two.has_value());
        if (two) {
            CHECK_EQ(two->to_text(), "500");
        }
        CHECK_EQ(view.three().size(), 2U);
        CHECK_EQ(view.four()[1].to_text(), "500");
        CHECK(view.five().contains(BigIntRef(neg)));
        CHECK(!view.five().contains(BigIntRef(missing)));
        const auto mapped = view.six().get(BigIntRef(pos));
        CHECK(mapped.has_value());
        if (mapped) {
            CHECK_EQ(mapped->to_text(), "-100");
        }
        CHECK(!view.six().contains(BigIntRef(missing)));
    };
    check_bigs(bigs);
    check_bigs(*bigs_buf);
}

/// Message and variant views work across native values, refs and bufs.
TEST(view_message_and_variant) {
    using messages::versions::VersionOne;
    using messages::versions::VersionOneBuf;
    using messages::versions::VersionOneRef;
    using messages::versions::VersionTwo;
    using variants::empty_cases::Signal;
    using variants::empty_cases::SignalBuf;
    using variants::empty_cases::SignalView;
    using variants::shapes::Shape;
    using variants::shapes::ShapeBuf;
    using variants::shapes::ShapeRef;
    using variants::shapes::ShapeTwo;
    using variants::shapes::ShapeView;

    VersionTwo two;
    two.id = 42;
    two.name = "msg";
    two.score = 2.5F;
    const std::vector<std::uint8_t> v2_bytes = test::encoded(two);
    const proto_packet::Result<VersionOne> v1 = proto_packet::decode<VersionOne>(v2_bytes);
    CHECK_OK(v1);
    const proto_packet::Result<VersionOneRef> v1_ref = VersionOneRef::from_bytes(v2_bytes);
    CHECK_OK(v1_ref);
    const proto_packet::Result<VersionOneBuf> v1_buf = VersionOneBuf::from(*v1);
    CHECK_OK(v1_buf);
    check_version_one_view(*v1, *v1);
    check_version_one_view(*v1_ref, *v1);
    check_version_one_view(*v1_buf, *v1);

    const Shape shape{.value = Shape::Square{.value = Point{.x = 3, .y = 4}}};
    const std::vector<std::uint8_t> shape_bytes = test::encoded(shape);
    const proto_packet::Result<ShapeRef> shape_ref = ShapeRef::from_bytes(shape_bytes);
    CHECK_OK(shape_ref);
    const proto_packet::Result<ShapeBuf> shape_buf = ShapeBuf::from(shape);
    CHECK_OK(shape_buf);
    for (const ShapeView view : {ShapeView(shape), ShapeView(*shape_ref), ShapeView(*shape_buf)}) {
        CHECK_EQ(view.tag(), std::uint16_t{2});
        CHECK(!view.as_circle().has_value());
        const auto square = view.as_square();
        CHECK(square.has_value());
        if (square) {
            CHECK_EQ(square->x(), 3U);
            CHECK_EQ(square->y(), 4U);
        }
        check_shape_view(view, shape);
    }

    const ShapeTwo extra{.value = ShapeTwo::Polygon{.value = {1U, 2U, 3U}}};
    const std::vector<std::uint8_t> extra_bytes = test::encoded(extra);
    const proto_packet::Result<Shape> unknown_shape = proto_packet::decode<Shape>(extra_bytes);
    CHECK_OK(unknown_shape);
    const proto_packet::Result<ShapeRef> unknown_ref = ShapeRef::from_bytes(extra_bytes);
    CHECK_OK(unknown_ref);
    CHECK_EQ(ShapeView(*unknown_shape).tag(), std::uint16_t{5});
    CHECK_EQ(ShapeView(*unknown_ref).tag(), std::uint16_t{5});

    const Signal stop{.value = Signal::Stop{}};
    const proto_packet::Result<SignalBuf> stop_buf = SignalBuf::from(stop);
    CHECK_OK(stop_buf);
    for (const SignalView view : {SignalView(stop), SignalView(*stop_buf)}) {
        CHECK_EQ(view.tag(), std::uint16_t{2});
        CHECK(!view.is_start());
        CHECK(view.is_stop());
        CHECK(view.decode() == stop);
    }
}

/// Boxed and recursive fields are transparently viewed through shared views.
TEST(view_boxed_and_recursive) {
    using boxing::BoxedFields;
    using boxing::BoxedFieldsBuf;
    using boxing::BoxedFieldsView;
    using structs::lists::Tree;
    using structs::lists::TreeBuf;
    using structs::lists::TreeView;

    const BoxedFields boxed{
        .one = boxing::Point{.x = 7, .y = 8},
        .two = boxing::Point{.x = 9, .y = 10},
        .three = {},
        .four = std::nullopt,
        .five = boxing::Color::Red,
    };
    const proto_packet::Result<BoxedFieldsBuf> boxed_buf = BoxedFieldsBuf::from(boxed);
    CHECK_OK(boxed_buf);
    for (const BoxedFieldsView view : {BoxedFieldsView(boxed), BoxedFieldsView(*boxed_buf)}) {
        CHECK_EQ(view.one().x(), 7);
        const auto two = view.two();
        CHECK(two.has_value());
        if (two) {
            CHECK_EQ(two->y(), 10);
        }
    }

    const Tree tree{
        .value = 1,
        .children = {Tree{.value = 2, .children = {}}, Tree{.value = 3, .children = {}}},
    };
    const proto_packet::Result<TreeBuf> tree_buf = TreeBuf::from(tree);
    CHECK_OK(tree_buf);
    for (const TreeView view : {TreeView(tree), TreeView(*tree_buf)}) {
        CHECK_EQ(view.value(), 1U);
        CHECK_EQ(view.children().size(), 2U);
        CHECK_EQ(view.children()[0].value(), 2U);
        CHECK_EQ(view.children()[1].value(), 3U);
    }
}

/// Builder lists, sets and maps accept native values besides builders.
TEST(builder_native_collections) {
    using messages::collections::Collections;
    using messages::collections::CollectionsBuilder;
    using messages::collections::Entry;
    using messages::collections::EntryBuilder;
    using proto_packet::build::List;
    using proto_packet::build::Map;
    using proto_packet::build::Set;
    using structs::lists::ListFields;
    using structs::lists::ListFieldsBuilder;
    using structs::lists::Tree;
    using structs::lists::TreeBuilder;
    using structs::maps::MapFields;
    using structs::maps::MapFieldsBuilder;

    const std::vector<SpecialTypes> specials{
        SpecialTypes{.one = {}, .two = "first"},
        SpecialTypes{.one = {}, .two = "second"},
    };
    const std::vector<std::vector<std::uint8_t>> byte_lists{{1, 2}, {3}};
    const ListFields expected_lists{
        .one = {},
        .two = {},
        .three = {},
        .four = {},
        .five = specials,
        .six = byte_lists,
        .seven = std::nullopt,
        .eight = {},
    };
    const ListFieldsBuilder lists_builder{
        .one = {},
        .two = {},
        .three = {},
        .four = {},
        .five = specials,
        .six = byte_lists,
        .seven = std::nullopt,
        .eight = {},
    };
    test::check_encodes<ListFields>(lists_builder, test::encoded(expected_lists));

    const Tree expected_tree{
        .value = 10,
        .children = {Tree{.value = 20, .children = {}}, Tree{.value = 30, .children = {}}},
    };
    const TreeBuilder tree_builder{
        .value = expected_tree.value,
        .children = expected_tree.children,
    };
    test::check_encodes<Tree>(tree_builder, test::encoded(expected_tree));

    const Entry a = make_entry("a", 1);
    const Entry b = make_entry("b", 2);
    const Entry c = make_entry("c", 3);
    Collections expected_collections;
    expected_collections.three = std::vector<Entry>{a, b};
    expected_collections.eight = proto_packet::Map<Entry, Entry>{{a, b}, {b, c}};
    expected_collections.nine = std::array<Entry, 2>{a, c};
    expected_collections.ten = proto_packet::Set<Entry>{a, b, c};
    const CollectionsBuilder collections_builder{
        .one = std::nullopt,
        .two = std::nullopt,
        .three = *expected_collections.three,
        .four = std::nullopt,
        .five = std::nullopt,
        .six = std::nullopt,
        .seven = std::nullopt,
        .eight = *expected_collections.eight,
        .nine = **expected_collections.nine,
        .ten = *expected_collections.ten,
    };
    test::check_encodes<Collections>(collections_builder, test::encoded(expected_collections));

    // Mixed key and value pairs in build::Map (native key + builder value, and vice versa).
    const std::vector<std::pair<Entry, EntryBuilder>> native_key_pairs{
        {a, EntryBuilder{.key = "b", .value = 2U}},
        {b, EntryBuilder{.key = "c", .value = 3U}},
    };
    const std::vector<std::pair<EntryBuilder, Entry>> native_value_pairs{
        {EntryBuilder{.key = "a", .value = 1U}, b},
        {EntryBuilder{.key = "b", .value = 2U}, c},
    };
    Collections expected_map_only;
    expected_map_only.eight = *expected_collections.eight;
    CollectionsBuilder mixed_one;
    mixed_one.eight = native_key_pairs;
    test::check_encodes<Collections>(mixed_one, test::encoded(expected_map_only));

    CollectionsBuilder mixed_two;
    mixed_two.eight = native_value_pairs;
    test::check_encodes<Collections>(mixed_two, test::encoded(expected_map_only));

    // Mapped returning native values.
    const std::vector<std::pair<int, Entry>> wrapped{{1, a}, {2, b}, {3, c}};
    Collections expected_mapped;
    expected_mapped.three = std::vector<Entry>{a, b, c};
    expected_mapped.ten = proto_packet::Set<Entry>{a, b, c};
    CollectionsBuilder mapped_builder;
    mapped_builder.three =
        List<EntryBuilder>::mapped(wrapped, [](const auto& pair) -> const Entry& {
            return pair.second;
        });
    mapped_builder.ten = Set<EntryBuilder>::mapped(wrapped, [](const auto& pair) -> const Entry& {
        return pair.second;
    });
    test::check_encodes<Collections>(mapped_builder, test::encoded(expected_mapped));

    // Nested native map inside MapFieldsBuilder.
    const MapFields expected_map_fields{
        .one = {},
        .two = {},
        .three = {{Point{.x = 1, .y = 2}, SpecialTypes{.one = {}, .two = "ok"}}},
        .four = {},
        .five = {{1, {{2, true}}}},
        .six = std::nullopt,
        .seven = {},
    };
    const MapFieldsBuilder map_fields_builder{
        .one = {},
        .two = {},
        .three = expected_map_fields.three,
        .four = {},
        .five = expected_map_fields.five,
        .six = std::nullopt,
        .seven = {},
    };
    test::check_encodes<MapFields>(map_fields_builder, test::encoded(expected_map_fields));

    // Mapped map returning native values.
    const std::vector<std::pair<Point, SpecialTypes>> pair_vec{
        {Point{.x = 1, .y = 2}, SpecialTypes{.one = {}, .two = "ok"}},
    };
    MapFields expected_pair_map;
    expected_pair_map.three = expected_map_fields.three;
    MapFieldsBuilder pair_map_builder;
    pair_map_builder.three =
        Map<Point, SpecialTypesBuilder>::mapped(pair_vec, [](const auto& item) -> const auto& {
            return item;
        });
    test::check_encodes<MapFields>(pair_map_builder, test::encoded(expected_pair_map));
}
