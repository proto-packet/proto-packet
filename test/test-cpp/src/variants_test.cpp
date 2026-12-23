#include <cstdint>
#include <string>
#include <variant>
#include <vector>

#include "boxing/expression.hpp"
#include "test.hpp"
#include "variants/cases/general_cases.hpp"
#include "variants/cases/integer_cases.hpp"

using boxing::Expression;
using variants::cases::GeneralCases;
using variants::cases::IntegerCases;

/// A variant is the tag number of its case and its value.
TEST(variant_encoding) {
    const GeneralCases value{GeneralCases::Four{"text"}};
    CHECK_EQ(*proto_packet::encode(value), test::bytes("040074657874"));
    CHECK(*proto_packet::decode<GeneralCases>(test::bytes("040074657874")) == value);
    CHECK_EQ(*proto_packet::to_json(value), std::string(R"({"Four":"text"})"));
    CHECK(std::get<GeneralCases::Four>(value.value).value == "text");
}

/// A variant is created with its first case, and a variant without a case can't be encoded.
TEST(variant_default) {
    const GeneralCases value;
    CHECK_EQ(value.value.index(), std::size_t{0});
    CHECK(!std::get<GeneralCases::One>(value.value).value);
    CHECK_ERROR(proto_packet::decode<GeneralCases>({}), proto_packet::Error::TooShort);
    CHECK_ERROR(proto_packet::decode<GeneralCases>(test::bytes("0000")),
                proto_packet::Error::InvalidVariant);
}

/// A variant keeps the case it doesn't know, and writes it back.
TEST(variant_unknown_case) {
    const std::vector<std::uint8_t> bytes = test::bytes("09000102");
    const GeneralCases value = *proto_packet::decode<GeneralCases>(bytes);
    const auto& unknown = std::get<proto_packet::UnknownCase>(value.value);
    CHECK_EQ(unknown.tag, 9);
    CHECK_EQ(unknown.value, test::bytes("0102"));
    CHECK_EQ(*proto_packet::encode(value), bytes);
    CHECK_EQ(*proto_packet::to_json(value), std::string(R"({"9":"AQI="})"));
    CHECK(*proto_packet::from_json<GeneralCases>(R"({"9":"AQI="})") == value);

    // a case it doesn't know can't have a tag number it knows
    const GeneralCases known{proto_packet::UnknownCase{.tag = 1, .value = {1}}};
    CHECK_ERROR(proto_packet::encode(known), proto_packet::Error::InvalidVariant);
}

/// A JSON variant is one case, by its name or by its tag number with its encoded bytes.
TEST(variant_json) {
    CHECK(*proto_packet::from_json<IntegerCases>(R"({"One":255})") ==
          IntegerCases{IntegerCases::One{255}});
    CHECK(*proto_packet::from_json<IntegerCases>(R"({"1":"/w=="})") ==
          IntegerCases{IntegerCases::One{255}});
    CHECK_ERROR(proto_packet::from_json<IntegerCases>(R"({"Eleven":1})"),
                proto_packet::Error::UnknownCase);
    CHECK_ERROR(proto_packet::from_json<IntegerCases>(R"({})"), proto_packet::Error::UnknownCase);
    CHECK_ERROR(proto_packet::from_json<IntegerCases>(R"({"One":1,"Two":2})"),
                proto_packet::Error::UnknownCase);
}

/// Variants are ordered by their encoded bytes, so by their tag numbers first.
TEST(variant_order) {
    CHECK(IntegerCases{IntegerCases::One{255}} < IntegerCases{IntegerCases::Two{0}});
    CHECK(IntegerCases{IntegerCases::One{1}} < IntegerCases{IntegerCases::One{2}});

    // a tag number is compared by its bytes, so 256 is before 1 in little-endian
    const IntegerCases unknown{proto_packet::UnknownCase{.tag = 256, .value = {2}}};
    CHECK(unknown < IntegerCases{IntegerCases::One{1}});
    CHECK(unknown < IntegerCases{proto_packet::UnknownCase{.tag = 256, .value = {3}}});
}

/// A boxed case holds its value, and copies it with the variant.
TEST(variant_boxed_cases) {
    Expression value{Expression::Negate{Expression{Expression::Number{5}}}};
    const Expression copy = value;
    std::get<Expression::Number>(std::get<Expression::Negate>(value.value).value->value).value = 6;
    CHECK(!(copy == value));
    CHECK(*proto_packet::decode<Expression>(*proto_packet::encode(copy)) == copy);
    CHECK_EQ(*proto_packet::to_json(copy), std::string(R"({"Negate":{"Number":"5"}})"));
}
