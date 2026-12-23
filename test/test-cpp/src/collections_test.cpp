#include <array>
#include <cstdint>
#include <string>
#include <vector>

#include "structs/arrays/array_fields.hpp"
#include "structs/bitsets/bitset_fields.hpp"
#include "structs/maps/map_fields.hpp"
#include "structs/sets/set_fields.hpp"
#include "test.hpp"

using structs::arrays::ArrayFields;
using structs::bitsets::BitsetFields;
using structs::maps::MapFields;
using structs::sets::SetFields;

/// A set is in the order of its elements, and its encoding has no element twice.
TEST(set_order) {
    SetFields fields;
    fields.two = {"b", "a", "ab"};
    CHECK_EQ(*fields.two.begin(), std::string("a"));
    fields.eight = {true, false};
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(fields);
    CHECK(*proto_packet::decode<SetFields>(bytes) == fields);
    CHECK_ERROR(
        proto_packet::from_json<SetFields>(
            R"({"one":[1,1],"two":[],"three":[],"four":[],"five":[],"seven":[],"eight":[]})"),
        proto_packet::Error::RepeatedKey);
}

/// A map is in the order of its keys, and a JSON map is an object only when its keys are text.
TEST(map_order) {
    MapFields fields;
    fields.one = {{2, 20}, {1, 10}};
    fields.five[7] = {{1, true}};
    fields.three[structs::nested::Point{.x = 1, .y = 2}] = {};
    const std::string json = *proto_packet::to_json(fields);
    CHECK(json.starts_with(R"({"one":{"1":"10","2":"20"},"two":{},"three":[[{"x":1,"y":2},)"));
    CHECK(*proto_packet::from_json<MapFields>(json) == fields);
    CHECK(*proto_packet::decode<MapFields>(*proto_packet::encode(fields)) == fields);
}

/// A bitset is its bits and an end bit, and its JSON is a list of `bool` values.
TEST(bitsets) {
    BitsetFields fields;
    fields.one = {true, false, true};
    fields.three = {{}, {false}};
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(fields);
    CHECK(*proto_packet::decode<BitsetFields>(bytes) == fields);
    CHECK(proto_packet::to_json(fields)->starts_with(
        R"({"one":[true,false,true],"three":[[],[false]])"));
}

/// An array has its length, and an array of `bool` values is bits.
TEST(arrays) {
    ArrayFields fields;
    fields.one = {1.5F, -0.0F, 2.0F};
    fields.two = {true, true};
    fields.seven = {"a", "bc"};
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(fields);
    const ArrayFields decoded = *proto_packet::decode<ArrayFields>(bytes);
    CHECK(decoded == fields);
    CHECK(!std::signbit(decoded.one[1]));
    CHECK(proto_packet::to_json(fields)->starts_with(R"({"one":[1.5,0.0,2.0],"two":[true,true],)"));
    CHECK_ERROR(proto_packet::from_json<ArrayFields>(R"({"one":[1,2]})"),
                proto_packet::Error::InvalidJson);
}
