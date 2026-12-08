#include <cstdint>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#include "boxing/expression.hpp"
#include "boxing/node.hpp"
#include "levels/messages/vine.hpp"
#include "test.hpp"

using boxing::Expression;
using boxing::Node;
using levels::messages::Vine;

namespace {

/// Creates a list of `count` nodes, each holding the next.
Node node(int count) {
    Node node;
    for (int i = 1; i < count; ++i) {
        node = Node{.value = 0, .next = std::move(node)};
    }
    return node;
}

/// Creates `count` vines, each holding the next.
Vine vine(int count) {
    Vine vine;
    for (int i = 1; i < count; ++i) {
        Vine next;
        next.next = std::move(vine);
        vine = std::move(next);
    }
    return vine;
}

/// Creates `count` expressions, each negating the next, & the last a number.
Expression expression(int count) {
    Expression expression;
    for (int i = 1; i < count; ++i) {
        expression = Expression{Expression::Negate{std::move(expression)}};
    }
    return expression;
}

/// Checks that a value of 64 levels is written & read, & one of 65 levels isn't.
template <typename T>
void check_levels(const T& most, const T& deeper) {
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(most);
    CHECK(*proto_packet::decode<T>(bytes) == most);
    CHECK(*proto_packet::from_json<T>(*proto_packet::to_json(most)) == most);
    CHECK_ERROR(proto_packet::encode(deeper), proto_packet::Error::NestedTooDeep);

    // the bytes of a value that is too deep
    std::vector<std::uint8_t> deeper_bytes;
    if constexpr (std::is_same_v<T, Node>) {
        for (int i = 0; i < 65; ++i) {
            const std::uint8_t has_next = i + 1 < 65 ? 1 : 0;
            deeper_bytes.insert(deeper_bytes.end(), {0, 0, 0, 0, has_next});
        }
    } else if constexpr (std::is_same_v<T, Vine>) {
        for (int i = 1; i < 65; ++i) {
            deeper_bytes.insert(deeper_bytes.begin(), {0, 0, 0x10, 0, 0, 0, 0, 0, 0, 0});
        }
    } else {
        deeper_bytes = {1, 0, 0, 0, 0, 0, 0, 0, 0, 0};
        for (int i = 1; i < 65; ++i) {
            deeper_bytes.insert(deeper_bytes.begin(), {2, 0});
        }
    }
    CHECK_ERROR(proto_packet::decode<T>(deeper_bytes), proto_packet::Error::NestedTooDeep);
}

} // namespace

/// A struct, a message & a variant are each a level, & a value has at most 64.
TEST(nested_levels) {
    check_levels(node(64), node(65));
    check_levels(vine(64), vine(65));
    check_levels(expression(64), expression(65));
}
