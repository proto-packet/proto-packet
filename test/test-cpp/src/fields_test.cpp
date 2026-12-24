#include <array>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <type_traits>
#include <vector>

#include "messages/empty/empty.hpp"
#include "messages/nested/named_fields.hpp"
#include "messages/optional_fields/general_fields.hpp"
#include "messages/tags/edge_tags.hpp"
#include "messages/versions/version_one.hpp"
#include "structs/nested/point.hpp"

#include "fields.hpp"
#include "forms.hpp"
#include "test.hpp"

using messages::empty::Empty;
using messages::nested::NamedFields;
using messages::nested::NamedFieldsBuf;
using messages::optional_fields::GeneralFields;
using messages::optional_fields::GeneralFieldsBuf;
using messages::tags::EdgeTags;
using messages::versions::VersionOne;
using proto_packet::FieldInfo;
using proto_packet::FieldRef;
using structs::nested::Point;

namespace {

/// Checks if a field of a `T` can be erased by its tag number.
template <typename T>
concept CanErase = requires(T& value) { proto_packet::erase_field(value, std::uint16_t{1}); };

// only a message has fields to erase, since a field of a struct has no tag number
static_assert(CanErase<VersionOne>);
static_assert(!CanErase<Point>);

/// Checks every form of a message `T` with each set of five fields, by their tag numbers.
///
/// # Note
/// - The tag numbers are on both sides of 64, which is the last one that is a bit.
/// - The type has some of the fields, and the value of any other can be any bytes.
template <typename T>
void check_messages() {
    const std::vector<std::uint8_t> one = test::bytes("01000000");
    const std::vector<std::uint8_t> two = test::bytes("02000000");
    const std::vector<std::uint8_t> three = test::bytes("010203");
    const std::vector<std::uint8_t> four = test::bytes("04000000");
    const std::array<FieldRef, 5> fields = {{
        {.tag = 1, .value = one},
        {.tag = 2, .value = two},
        {.tag = 64, .value = {}},
        {.tag = 65, .value = three},
        {.tag = 65535, .value = four},
    }};
    for (unsigned present = 0; present < (1U << fields.size()); ++present) {
        std::vector<FieldRef> some;
        for (std::size_t i = 0; i < fields.size(); ++i) {
            if ((present & (1U << i)) != 0) {
                some.push_back(fields.at(i));
            }
        }
        test::check_forms<T>(test::message(some));
    }
}

} // namespace

/// Any field is removed from a message whose type knows some of them.
TEST(fields_some_known) {
    check_messages<VersionOne>();
}

/// Any field is removed from a message whose type knows the smallest and the largest tag number.
TEST(fields_high_known) {
    check_messages<EdgeTags>();
}

/// Any field is removed from a message whose type knows none of them.
TEST(fields_none_known) {
    check_messages<Empty>();
}

/// A message in a field keeps the fields its own type doesn't know.
TEST(fields_nested_messages) {
    const std::vector<std::uint8_t> text = test::bytes("74657874");
    const std::vector<std::uint8_t> unknown = test::bytes("0102");
    const std::vector<std::uint8_t> label =
        test::message({{.tag = 1, .value = text}, {.tag = 2, .value = unknown}});
    const std::vector<std::uint8_t> bytes =
        test::message({{.tag = 3, .value = label}, {.tag = 6, .value = unknown}});
    const std::vector<std::uint8_t> expected = test::message({{.tag = 3, .value = label}});

    auto native = test::decoded<NamedFields>(bytes);
    native.unknown_fields.clear();
    CHECK_EQ(test::encoded(native), expected);
    CHECK(native.three.has_value());
    CHECK_EQ(native.three->unknown_fields.size(), std::size_t{1});

    proto_packet::Result<NamedFieldsBuf> buf = NamedFieldsBuf::from_bytes(bytes);
    CHECK_OK(buf);
    buf->clear_unknown_fields();
    CHECK_EQ(test::copy(buf->bytes()), expected);
}

/// An optional field of a message that is present without a value is a field of the message.
TEST(fields_empty_options) {
    GeneralFields native;
    native.four.emplace();
    GeneralFieldsBuf buf = *GeneralFieldsBuf::from(native);
    proto_packet::for_each_field(native, [](const FieldInfo& info, const auto& field) {
        CHECK_EQ(field.has_value(), info.tag == 4);
    });

    CHECK(proto_packet::erase_field(native, 4));
    CHECK(!native.four.has_value());
    CHECK(!proto_packet::erase_field(native, 4));
    CHECK(buf.erase_field(4));
    CHECK(buf.bytes().empty());
    CHECK(!buf.erase_field(4));
}

/// A visit gets the fields to read or to set, which are constant in a constant value.
TEST(fields_visits) {
    Point point{.x = 1, .y = 2};
    std::string names;
    proto_packet::for_each_field(point, [&](const FieldInfo& info, auto& field) {
        names += info.name;
        ++field;
    });
    CHECK_EQ(names, std::string("xy"));
    CHECK(point == Point{.x = 2, .y = 3});

    const Point& constant = point;
    std::uint32_t total = 0;
    proto_packet::for_each_field(constant, [&](const FieldInfo&, auto& field) {
        static_assert(std::is_const_v<std::remove_reference_t<decltype(field)>>);
        total += field;
    });
    CHECK_EQ(total, 5U);

    // a visitor with a state is the one that is given
    struct Counter {
        int count = 0;

        void operator()(const FieldInfo&, std::uint32_t) {
            ++count;
        }
    };
    Counter counter;
    proto_packet::for_each_field(point, counter);
    CHECK_EQ(counter.count, 2);
}

/// Erasing a known field erases an unknown field with its tag number too.
TEST(fields_repeated_tag) {
    VersionOne one;
    one.id = 7;
    CHECK(one.unknown_fields.insert(2, test::bytes("08000000")));
    CHECK(proto_packet::erase_field(one, 2));
    CHECK(one == VersionOne{});
}
