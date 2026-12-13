#include <cstdint>
#include <string>
#include <vector>

#include "messages/versions/version_one.hpp"
#include "messages/versions/version_two.hpp"
#include "test.hpp"

using messages::versions::VersionOne;
using messages::versions::VersionTwo;

namespace {

/// Gets a message of the second version, with every field.
VersionTwo version_two() {
    VersionTwo two;
    two.is_new = true;
    two.id = 7;
    two.score = 1.5F;
    two.name = "seven";
    two.notes = std::vector<std::string>{"a", "b"};
    return two;
}

} // namespace

/// A message with no fields is no bytes.
TEST(message_empty) {
    CHECK(proto_packet::encode(VersionOne{})->empty());
    CHECK(*proto_packet::decode<VersionOne>({}) == VersionOne{});
    CHECK_EQ(*proto_packet::to_json(VersionOne{}), std::string("{}"));
}

/// A message keeps the fields it doesn't know, & writes them back.
TEST(message_unknown_fields) {
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(version_two());
    const VersionOne one = *proto_packet::decode<VersionOne>(bytes);
    CHECK(one.id == 7U);
    CHECK(one.name == "seven");
    CHECK_EQ(one.unknown_fields.size(), std::size_t{3});
    CHECK(one.unknown_fields.find(1) != nullptr);
    CHECK(one.unknown_fields.find(2) == nullptr);
    CHECK_EQ(*proto_packet::encode(one), bytes);
    CHECK(*proto_packet::decode<VersionTwo>(*proto_packet::encode(one)) == version_two());

    // the JSON has them by tag number, as their encoded bytes in base 64
    const std::string json = *proto_packet::to_json(one);
    CHECK_EQ(
        json,
        std::string(R"({"id":7,"name":"seven","1":"AQ==","3":"AADAPw==","5":"AgAAAAUAAABhYg=="})"));
    CHECK(*proto_packet::from_json<VersionOne>(json) == one);
}

/// A field it doesn't know can't have a tag number it knows.
TEST(message_known_tag) {
    VersionOne one;
    CHECK(one.unknown_fields.insert(2, test::bytes("07000000")));
    CHECK_ERROR(proto_packet::encode(one), proto_packet::Error::InvalidMessage);
    CHECK(!one.unknown_fields.insert(0, {}));
    CHECK(one.unknown_fields.erase(2));
    CHECK(one.unknown_fields.empty());
}

/// Decoding a message replaces each of its fields.
TEST(message_decode_resets) {
    VersionOne one;
    one.name = "old";
    CHECK(one.unknown_fields.insert(9, {}));
    CHECK_EQ(proto_packet::decode(test::bytes(""), one), proto_packet::Error::None);
    CHECK(one == VersionOne{});
}

/// Messages are ordered by their encoded bytes.
TEST(message_order) {
    VersionOne a;
    a.id = 1;
    VersionOne b;
    b.id = 2;
    CHECK(a < b);
    CHECK(VersionOne{} < a);

    // a value is compared by its bytes, so 256 is before 2 in little-endian
    a.id = 256;
    CHECK(a < b);

    // the header is compared first, & a field it doesn't know has a tag bit too
    CHECK(a.unknown_fields.insert(9, test::bytes("01")));
    CHECK(b < a);

    // a message that can't be encoded is after one that can
    VersionOne invalid;
    invalid.name = std::string("\xFF");
    CHECK(a < invalid);
    CHECK(invalid == invalid);
    CHECK((invalid <=> invalid) == 0);
}
