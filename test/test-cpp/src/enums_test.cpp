#include <cstdint>
#include <string>
#include <string_view>

#include "enums/colors/color.hpp"
#include "enums/colors/color_two.hpp"
#include "enums/colors/level.hpp"
#include "enums/fields/enum_fields.hpp"
#include "test.hpp"

using enums::colors::Color;
using enums::colors::ColorTwo;
using enums::colors::Level;

/// An enum is its tag number, as a `u16`.
TEST(enum_encoding) {
    CHECK_EQ(static_cast<std::uint16_t>(Level::High), 300);
    CHECK_EQ(proto_packet::EnumCases<Color>::name(Color::Green), std::string_view("Green"));
    Color color = Color::Red;
    CHECK(proto_packet::EnumCases<Color>::from_name("Blue", color));
    CHECK(color == Color::Blue);
    CHECK(!proto_packet::EnumCases<Color>::from_name("Yellow", color));
}

/// An enum keeps the tag number it doesn't know, and writes it back.
TEST(enum_unknown_tag) {
    const auto alpha = static_cast<Color>(ColorTwo::Alpha);
    CHECK(proto_packet::EnumCases<Color>::name(alpha).empty());
    CHECK_EQ(proto_packet::EnumCases<ColorTwo>::name(static_cast<ColorTwo>(alpha)),
             std::string_view("Alpha"));
}

/// An enum field starts at the first case, and a tag number it doesn't know is a number in JSON.
TEST(enum_fields) {
    enums::fields::EnumFields fields;
    CHECK(fields.one == Color::Red);
    CHECK(!fields.two.has_value());
    fields.one = static_cast<Color>(4);
    fields.two = Color::Blue;
    fields.four = Level::Max;
    const std::string json = *proto_packet::to_json(fields);
    CHECK_EQ(json, std::string(R"({"one":4,"two":"Blue","three":0,"four":"Max"})"));
    CHECK(*proto_packet::from_json<enums::fields::EnumFields>(json) == fields);
    CHECK(*proto_packet::decode<enums::fields::EnumFields>(*proto_packet::encode(fields)) ==
          fields);

    // an enum has no tag number 0, and no name it doesn't know
    fields.one = static_cast<Color>(0);
    CHECK_ERROR(proto_packet::encode(fields), proto_packet::Error::InvalidEnum);
    CHECK_ERROR(proto_packet::from_json<enums::fields::EnumFields>(
                    R"({"one":"Yellow","three":0,"four":"Max"})"),
                proto_packet::Error::UnknownCase);
}
