#include <array>
#include <cstdint>
#include <optional>
#include <string>

#include "boxing/boxed_fields.hpp"
#include "boxing/chain.hpp"
#include "boxing/fork.hpp"
#include "boxing/node.hpp"
#include "test.hpp"

using boxing::BoxedFields;
using boxing::Chain;
using boxing::Fork;
using boxing::Link;
using boxing::Node;

/// A box holds a value of its own, which it copies with its owner.
TEST(box_values) {
    BoxedFields fields;
    CHECK_EQ(fields.one->x, 0);
    fields.one->x = 1;
    BoxedFields copy = fields;
    copy.one->x = 2;
    CHECK_EQ(fields.one->x, 1);
    CHECK(!fields.two.has_value());
    fields.two = boxing::Point{.x = 3, .y = 4};
    CHECK_EQ((*fields.two)->y, 4);
    CHECK(*proto_packet::decode<BoxedFields>(*proto_packet::encode(fields)) == fields);
    CHECK_EQ(copy.one->x, 2);
}

/// A type can hold itself through a box, and an absent optional field isn't in the JSON.
TEST(box_loops) {
    Node node{.value = 1, .next = Node{.value = 2, .next = std::nullopt}};
    CHECK_EQ((*node.next)->value, 2U);
    CHECK(*proto_packet::decode<Node>(*proto_packet::encode(node)) == node);
    CHECK_EQ(*proto_packet::to_json(node), std::string(R"({"value":1,"next":{"value":2}})"));

    Fork fork;
    fork.branches = std::array<Fork, 2>{Fork{.value = 1, .branches = std::nullopt}, Fork{}};
    CHECK(*proto_packet::decode<Fork>(*proto_packet::encode(fork)) == fork);

    const Chain chain{Chain::Next{Link{.value = 1, .rest = Chain{Chain::End{}}}}};
    CHECK_EQ(*proto_packet::to_json(chain), std::string(R"({"Next":{"value":1,"rest":"End"}})"));
    CHECK(*proto_packet::decode<Chain>(*proto_packet::encode(chain)) == chain);
}
